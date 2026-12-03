import { useCallback, useEffect, useState } from "react";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import {
  DatabaseBackup,
  FileSpreadsheet,
  FileText,
  FlaskConical,
  FolderOpen,
  HardDriveDownload,
  RotateCcw,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { toast } from "sonner";
import { z } from "zod";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { formatAppErrorForToast } from "@/lib/errors";
import {
  checkDbIntegrity,
  clearStressPhones,
  createBackupNow,
  exportPhonesCsv,
  exportPhonesXlsx,
  listBackups,
  openBackupDir,
  openExportDir,
  openLogDir,
  restoreBackup,
  seedStressPhones,
} from "@/lib/tauri";
import { usePhoneStore } from "@/store/usePhoneStore";
import type { BackupInfo } from "@/types/phone";

const sellerProfileSchema = z.object({
  firstName: z.string().trim().max(60, "En fazla 60 karakter"),
  lastName: z.string().trim().max(60, "En fazla 60 karakter"),
  tc: z
    .string()
    .trim()
    .refine(
      (val) => val === "" || /^[1-9]\d{10}$/.test(val),
      "TC kimlik no 11 haneli rakam olmalıdır",
    ),
});

type SellerProfileValues = z.infer<typeof sellerProfileSchema>;

const BACKUP_KIND_LABELS: Record<string, string> = {
  auto: "Otomatik",
  manual: "Manuel",
  pre_migration: "Migrasyon",
  pre_restore: "Ön Yedek",
  shutdown: "Kapanış",
};

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function showCommandError(err: unknown) {
  const formatted = formatAppErrorForToast(err);
  toast.error(
    formatted.title,
    formatted.description ? { description: formatted.description } : undefined,
  );
}

export function SellerSettingsDialog() {
  const open = usePhoneStore((s) => s.sellerSettingsOpen);
  const sellerProfile = usePhoneStore((s) => s.sellerProfile);
  const systemStatus = usePhoneStore((s) => s.systemStatus);
  const closeSellerSettings = usePhoneStore((s) => s.closeSellerSettings);
  const saveSellerProfile = usePhoneStore((s) => s.saveSellerProfile);
  const loadAll = usePhoneStore((s) => s.loadAll);
  const loadSystemStatus = usePhoneStore((s) => s.loadSystemStatus);

  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [confirmRestoreFile, setConfirmRestoreFile] = useState<string | null>(
    null,
  );
  const [isCheckingDb, setIsCheckingDb] = useState(false);
  const [isBackingUp, setIsBackingUp] = useState(false);
  const [isRestoring, setIsRestoring] = useState(false);
  const [isExporting, setIsExporting] = useState<"csv" | "xlsx" | null>(null);
  const [isStressRunning, setIsStressRunning] = useState(false);

  const {
    register,
    handleSubmit,
    reset,
    watch,
    formState: { errors },
  } = useForm<SellerProfileValues>({
    resolver: zodResolver(sellerProfileSchema),
    defaultValues: sellerProfile,
  });

  const refreshBackups = useCallback(async () => {
    try {
      const list = await listBackups();
      setBackups(list);
    } catch {
      setBackups([]);
    }
  }, []);

  useEffect(() => {
    if (!open) {
      setConfirmRestoreFile(null);
      return;
    }
    reset(sellerProfile);
    void loadSystemStatus();
    void refreshBackups();
  }, [open, sellerProfile, reset, loadSystemStatus, refreshBackups]);

  const tcValue = watch("tc") ?? "";
  const tcDigits = tcValue.replace(/\D/g, "").length;
  const isHealthy = systemStatus?.dbStatus === "HEALTHY";

  const handleCheckDb = async () => {
    setIsCheckingDb(true);
    try {
      const report = await checkDbIntegrity();
      if (report.ok) {
        toast.success(
          `Veritabanı sağlam (v${report.schemaVersion} · ${report.phoneCount} cihaz · ${report.eventCount} işlem)`,
        );
      } else {
        toast.error(`Bütünlük hatası: ${report.integrityMessage}`);
      }
    } catch (err) {
      showCommandError(err);
    } finally {
      setIsCheckingDb(false);
    }
  };

  const handleBackupNow = async () => {
    setIsBackingUp(true);
    try {
      const created = await createBackupNow();
      await Promise.all([refreshBackups(), loadSystemStatus()]);
      toast.success(`Yedek alındı: ${created.fileName}`);
    } catch (err) {
      showCommandError(err);
    } finally {
      setIsBackingUp(false);
    }
  };

  const handleRestore = async (fileName: string) => {
    setIsRestoring(true);
    try {
      const report = await restoreBackup(fileName);
      setConfirmRestoreFile(null);
      await Promise.all([loadAll(), refreshBackups()]);
      toast.success(
        `Yedek geri yüklendi (${report.phoneCount} cihaz)`,
      );
    } catch (err) {
      showCommandError(err);
    } finally {
      setIsRestoring(false);
    }
  };

  const handleExport = async (format: "csv" | "xlsx") => {
    setIsExporting(format);
    try {
      const res =
        format === "csv" ? await exportPhonesCsv() : await exportPhonesXlsx();
      toast.success(`${res.rowCount} cihaz aktarıldı: ${res.fileName}`);
    } catch (err) {
      showCommandError(err);
    } finally {
      setIsExporting(null);
    }
  };

  const handleSeedStress = async (count: number) => {
    setIsStressRunning(true);
    try {
      const res = await seedStressPhones(count);
      await loadAll();
      toast.success(
        `${res.insertedCount} test cihazı eklendi (${res.stockCount} stok · ${res.soldCount} satıldı · ${res.elapsedMs} ms)`,
      );
    } catch (err) {
      showCommandError(err);
    } finally {
      setIsStressRunning(false);
    }
  };

  const handleClearStress = async () => {
    setIsStressRunning(true);
    try {
      const deleted = await clearStressPhones();
      await loadAll();
      toast.success(
        deleted > 0
          ? `${deleted} test cihazı temizlendi`
          : "Temizlenecek test cihazı yok",
      );
    } catch (err) {
      showCommandError(err);
    } finally {
      setIsStressRunning(false);
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        if (!nextOpen) closeSellerSettings();
      }}
    >
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Ayarlar</DialogTitle>
        </DialogHeader>

        <Tabs defaultValue="seller" className="gap-3">
          <TabsList className="w-full">
            <TabsTrigger value="seller" className="flex-1">
              Satıcı
            </TabsTrigger>
            <TabsTrigger value="data" className="flex-1">
              Veri &amp; Yedek
            </TabsTrigger>
          </TabsList>

          <TabsContent value="seller">
            <form
              onSubmit={handleSubmit((values) => saveSellerProfile(values))}
              className="grid gap-4 pt-1"
            >
              <div className="grid grid-cols-2 gap-3">
                <div className="grid gap-1.5">
                  <Label htmlFor="seller-first-name">Ad</Label>
                  <Input
                    id="seller-first-name"
                    placeholder="Ad"
                    {...register("firstName")}
                  />
                  {errors.firstName && (
                    <p className="text-xs text-destructive">
                      {errors.firstName.message}
                    </p>
                  )}
                </div>

                <div className="grid gap-1.5">
                  <Label htmlFor="seller-last-name">Soyad</Label>
                  <Input
                    id="seller-last-name"
                    placeholder="Soyad"
                    {...register("lastName")}
                  />
                  {errors.lastName && (
                    <p className="text-xs text-destructive">
                      {errors.lastName.message}
                    </p>
                  )}
                </div>
              </div>

              <div className="grid gap-1.5">
                <div className="flex items-center justify-between">
                  <Label htmlFor="seller-tc">TC Kimlik No</Label>
                  {tcDigits > 0 && (
                    <Badge
                      variant={tcDigits === 11 ? "secondary" : "outline"}
                      className="h-4 px-1.5 text-[10px]"
                    >
                      {tcDigits}/11
                    </Badge>
                  )}
                </div>
                <Input
                  id="seller-tc"
                  className="font-mono"
                  inputMode="numeric"
                  maxLength={11}
                  placeholder="11 haneli TC"
                  {...register("tc")}
                />
                {errors.tc && (
                  <p className="text-xs text-destructive">
                    {errors.tc.message}
                  </p>
                )}
              </div>

              <DialogFooter>
                <Button
                  type="button"
                  variant="outline"
                  onClick={closeSellerSettings}
                >
                  İptal
                </Button>
                <Button type="submit">Kaydet</Button>
              </DialogFooter>
            </form>
          </TabsContent>

          <TabsContent value="data" className="space-y-4 pt-1">
            <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border bg-secondary/40 px-3 py-2">
              <div className="flex items-center gap-2">
                <Badge variant={isHealthy ? "secondary" : "destructive"}>
                  {isHealthy ? "Sağlam" : "Kurtarma Modu"}
                </Badge>
                {systemStatus && (
                  <Badge variant="outline" className="font-mono text-[11px]">
                    Şema v{systemStatus.schemaVersion}
                  </Badge>
                )}
              </div>
              <div className="flex items-center gap-1.5">
                <Button
                  type="button"
                  variant="outline"
                  size="xs"
                  onClick={() => void handleCheckDb()}
                  disabled={isCheckingDb || !isHealthy}
                >
                  <ShieldCheck className="size-3.5" />
                  Kontrol Et
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  size="xs"
                  onClick={() =>
                    void openLogDir().catch((err) => showCommandError(err))
                  }
                >
                  <FolderOpen className="size-3.5" />
                  Loglar
                </Button>
              </div>
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-xs font-medium text-muted-foreground">
                  Dışa Aktar
                </span>
                <Button
                  type="button"
                  variant="ghost"
                  size="xs"
                  onClick={() =>
                    void openExportDir().catch((err) => showCommandError(err))
                  }
                >
                  <FolderOpen className="size-3.5" />
                  Klasör
                </Button>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  disabled={!isHealthy || isExporting !== null}
                  onClick={() => void handleExport("csv")}
                >
                  <FileText className="size-4" />
                  CSV (.csv)
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  disabled={!isHealthy || isExporting !== null}
                  onClick={() => void handleExport("xlsx")}
                >
                  <FileSpreadsheet className="size-4" />
                  Excel (.xlsx)
                </Button>
              </div>
            </div>

            <div className="space-y-2 border-t pt-3">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-medium text-muted-foreground">
                  Yedekler ({backups.length})
                </span>
                <div className="flex items-center gap-1.5">
                  <Button
                    type="button"
                    variant="outline"
                    size="xs"
                    onClick={() =>
                      void openBackupDir().catch((err) => showCommandError(err))
                    }
                  >
                    <FolderOpen className="size-3.5" />
                    Klasör
                  </Button>
                  <Button
                    type="button"
                    size="xs"
                    disabled={!isHealthy || isBackingUp}
                    onClick={() => void handleBackupNow()}
                  >
                    <HardDriveDownload className="size-3.5" />
                    Şimdi Yedekle
                  </Button>
                </div>
              </div>

              {backups.length === 0 ? (
                <div className="flex items-center justify-center gap-2 rounded-xl border border-dashed py-5 text-xs text-muted-foreground">
                  <DatabaseBackup className="size-4" />
                  Henüz yedek yok
                </div>
              ) : (
                <div className="max-h-48 space-y-1.5 overflow-y-auto pr-1">
                  {backups.map((b) => {
                    const isConfirming = confirmRestoreFile === b.fileName;
                    return (
                      <div
                        key={b.fileName}
                        className="flex items-center justify-between gap-2 rounded-lg border bg-card px-2.5 py-1.5 text-xs"
                      >
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-1.5">
                            <Badge
                              variant="secondary"
                              className="h-4 px-1.5 text-[10px]"
                            >
                              {BACKUP_KIND_LABELS[b.kind] ?? b.kind}
                            </Badge>
                            <span className="font-mono text-[11px] text-foreground">
                              {b.createdAt}
                            </span>
                            <span className="text-[10px] text-muted-foreground">
                              {formatBytes(b.sizeBytes)}
                            </span>
                          </div>
                          <div
                            className="truncate font-mono text-[10px] text-muted-foreground"
                            title={b.fileName}
                          >
                            {b.fileName}
                          </div>
                        </div>

                        {isConfirming ? (
                          <div className="flex items-center gap-1">
                            <Button
                              type="button"
                              variant="destructive"
                              size="xs"
                              disabled={isRestoring}
                              onClick={() => void handleRestore(b.fileName)}
                            >
                              Onayla
                            </Button>
                            <Button
                              type="button"
                              variant="ghost"
                              size="xs"
                              disabled={isRestoring}
                              onClick={() => setConfirmRestoreFile(null)}
                            >
                              İptal
                            </Button>
                          </div>
                        ) : (
                          <Button
                            type="button"
                            variant="outline"
                            size="xs"
                            disabled={isRestoring}
                            onClick={() => setConfirmRestoreFile(b.fileName)}
                          >
                            <RotateCcw className="size-3" />
                            Geri Yükle
                          </Button>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            <div className="space-y-2 border-t pt-3">
              <div className="flex items-center justify-between gap-2">
                <span className="inline-flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
                  <FlaskConical className="size-3.5" />
                  Test Verisi
                </span>
                <div className="flex items-center gap-1.5">
                  {[100, 500, 2000].map((count) => (
                    <Button
                      key={count}
                      type="button"
                      variant="outline"
                      size="xs"
                      disabled={!isHealthy || isStressRunning}
                      onClick={() => void handleSeedStress(count)}
                    >
                      +{count.toLocaleString("tr-TR")}
                    </Button>
                  ))}
                  <Button
                    type="button"
                    variant="outline"
                    size="xs"
                    className="text-destructive hover:text-destructive"
                    disabled={!isHealthy || isStressRunning}
                    onClick={() => void handleClearStress()}
                  >
                    <Trash2 className="size-3" />
                    Temizle
                  </Button>
                </div>
              </div>
            </div>
          </TabsContent>
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
