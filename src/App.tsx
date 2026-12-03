import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  BadgeTurkishLira,
  BarChart3,
  ChevronLeft,
  ChevronRight,
  FolderOpen,
  Plus,
  RefreshCw,
  RotateCcw,
  Settings,
  Smartphone,
} from "lucide-react";
import { Toaster, toast } from "sonner";
import { DeleteConfirmDialog } from "@/components/DeleteConfirmDialog";
import { MonthlyReportView } from "@/components/MonthlyReportView";
import { PhoneDetailDialog } from "@/components/PhoneDetailDialog";
import { PhoneFormDialog } from "@/components/PhoneFormDialog";
import { SaleContractPrint } from "@/components/SaleContractPrint";
import { SellerSettingsDialog } from "@/components/SellerSettingsDialog";
import { SellPhoneDialog } from "@/components/SellPhoneDialog";
import { SoldPhonesTable } from "@/components/SoldPhonesTable";
import { StockPhonesTable } from "@/components/StockPhonesTable";
import { SummaryCards } from "@/components/SummaryCards";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { formatAppErrorForToast } from "@/lib/errors";
import {
  formatMonthLabel,
  getCurrentMonth,
  shiftMonth,
} from "@/lib/format";
import { logWarn } from "@/lib/logger";
import {
  listBackups,
  openBackupDir,
  openLogDir,
  restoreBackup,
} from "@/lib/tauri";
import { usePhoneStore, type ActiveTab } from "@/store/usePhoneStore";
import type { BackupInfo } from "@/types/phone";

export function App() {
  const loadAll = usePhoneStore((s) => s.loadAll);
  const phones = usePhoneStore((s) => s.phones);
  const systemStatus = usePhoneStore((s) => s.systemStatus);
  const selectedMonth = usePhoneStore((s) => s.selectedMonth);
  const setSelectedMonth = usePhoneStore((s) => s.setSelectedMonth);
  const isLoading = usePhoneStore((s) => s.isLoading);
  const activeTab = usePhoneStore((s) => s.activeTab);
  const setActiveTab = usePhoneStore((s) => s.setActiveTab);
  const openCreateDialog = usePhoneStore((s) => s.openCreateDialog);
  const openSellerSettings = usePhoneStore((s) => s.openSellerSettings);

  const [recoveryBackups, setRecoveryBackups] = useState<BackupInfo[]>([]);
  const [confirmFile, setConfirmFile] = useState<string | null>(null);
  const [restoring, setRestoring] = useState(false);
  const notifiedInterruptedRef = useRef(false);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const dbBlocked = systemStatus !== null && systemStatus.dbStatus !== "HEALTHY";

  useEffect(() => {
    if (
      systemStatus?.recoveredFromInterruptedUpdate &&
      !notifiedInterruptedRef.current
    ) {
      notifiedInterruptedRef.current = true;
      void logWarn(
        "Yarım kalan güncelleme işaretçisi tespit edildi ve veritabanı güvenle doğrulandı.",
      );
      toast.info("Yarım kalan güncelleme sonrası veritabanı doğrulandı");
    }
  }, [systemStatus]);

  useEffect(() => {
    if (!dbBlocked) {
      setRecoveryBackups([]);
      return;
    }
    void listBackups()
      .then(setRecoveryBackups)
      .catch(() => setRecoveryBackups([]));
  }, [dbBlocked]);

  const currentMonth = getCurrentMonth();
  const isCurrentMonth = selectedMonth === currentMonth;

  const stockCount = useMemo(
    () => phones.filter((p) => p.status === "IN_STOCK").length,
    [phones],
  );
  const soldMonthCount = useMemo(
    () =>
      phones.filter(
        (p) =>
          p.status === "SOLD" && (p.soldAt ?? "").slice(0, 7) === selectedMonth,
      ).length,
    [phones, selectedMonth],
  );

  const handleRecoveryRestore = async (fileName: string) => {
    setRestoring(true);
    try {
      const report = await restoreBackup(fileName);
      setConfirmFile(null);
      await loadAll();
      toast.success(`Yedek geri yüklendi (${report.phoneCount} cihaz)`);
    } catch (err) {
      const formatted = formatAppErrorForToast(err);
      toast.error(
        formatted.title,
        formatted.description
          ? { description: formatted.description }
          : undefined,
      );
    } finally {
      setRestoring(false);
    }
  };

  return (
    <>
      <div className="min-h-screen bg-background text-foreground print:hidden">
        <header className="sticky top-0 z-30 border-b border-border/80 bg-card/85 backdrop-blur-md">
          <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3 px-6 py-3">
            <div className="flex items-center gap-2.5">
              <div className="flex size-8 items-center justify-center rounded-xl bg-gradient-to-br from-indigo-500 to-blue-600 text-white shadow-sm shadow-indigo-500/25">
                <Smartphone className="size-4" />
              </div>
              <h1 className="text-base font-semibold tracking-tight text-foreground">
                CepCenter
              </h1>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <div className="flex items-center gap-1 rounded-xl border border-border/80 bg-secondary/60 px-1 py-0.5">
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  onClick={() =>
                    void setSelectedMonth(shiftMonth(selectedMonth, -1))
                  }
                  disabled={dbBlocked}
                  title="Önceki Ay"
                >
                  <ChevronLeft className="size-4" />
                </Button>
                <span className="min-w-[116px] text-center text-xs font-semibold text-foreground">
                  {formatMonthLabel(selectedMonth)}
                </span>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  onClick={() =>
                    void setSelectedMonth(shiftMonth(selectedMonth, 1))
                  }
                  disabled={dbBlocked}
                  title="Sonraki Ay"
                >
                  <ChevronRight className="size-4" />
                </Button>
                {!isCurrentMonth && (
                  <Button
                    type="button"
                    variant="secondary"
                    size="xs"
                    disabled={dbBlocked}
                    onClick={() => void setSelectedMonth(currentMonth)}
                  >
                    Bu Ay
                  </Button>
                )}
              </div>

              <Button
                type="button"
                variant="outline"
                size="icon-sm"
                onClick={openSellerSettings}
                title="Ayarlar"
              >
                <Settings className="size-4" />
              </Button>
              <Button
                type="button"
                variant="outline"
                size="icon-sm"
                onClick={() => void loadAll()}
                disabled={isLoading}
                title="Yenile"
              >
                <RefreshCw
                  className={`size-4 ${isLoading ? "animate-spin" : ""}`}
                />
              </Button>
              <Button
                type="button"
                size="sm"
                onClick={openCreateDialog}
                disabled={dbBlocked}
              >
                <Plus className="size-4" />
                Telefon Ekle
              </Button>
            </div>
          </div>
        </header>

        <main className="mx-auto max-w-7xl space-y-5 px-6 py-5">
          {dbBlocked && systemStatus ? (
            <div className="rounded-2xl border border-destructive/30 bg-card p-6 shadow-sm">
              <div className="flex flex-wrap items-start justify-between gap-4">
                <div className="flex items-start gap-3">
                  <div className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-destructive/10 text-destructive">
                    <AlertTriangle className="size-5" />
                  </div>
                  <div className="space-y-1">
                    <div className="flex items-center gap-2">
                      <h2 className="text-base font-semibold text-foreground">
                        {systemStatus.dbStatus === "MIGRATION_BLOCKED"
                          ? "Uygulama Sürüm Uyumsuzluğu"
                          : "Veritabanı Güvenli Kurtarma Modu"}
                      </h2>
                      <Badge variant="destructive">
                        {systemStatus.dbStatus}
                      </Badge>
                    </div>
                    <p className="text-sm text-muted-foreground">
                      {systemStatus.startupError?.message ??
                        "Veritabanı doğrulaması başarısız oldu. Mevcut dosya üzerine yazılmadı."}
                    </p>
                  </div>
                </div>

                <div className="flex items-center gap-2">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={() => void openBackupDir()}
                  >
                    <FolderOpen className="size-4" />
                    Yedekler
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={() => void openLogDir()}
                  >
                    <FolderOpen className="size-4" />
                    Loglar
                  </Button>
                </div>
              </div>

              {systemStatus.dbStatus === "CORRUPTED" && (
                <div className="mt-5 space-y-2 border-t pt-4">
                  <div className="text-xs font-medium text-muted-foreground">
                    Kullanılabilir Yedekler ({recoveryBackups.length})
                  </div>
                  {recoveryBackups.length === 0 ? (
                    <p className="text-xs text-muted-foreground">
                      Otomatik yedek bulunamadı. Yedek veya log klasörünü kontrol edebilirsiniz.
                    </p>
                  ) : (
                    <div className="max-h-60 space-y-1.5 overflow-y-auto">
                      {recoveryBackups.map((b) => {
                        const isConfirming = confirmFile === b.fileName;
                        return (
                          <div
                            key={b.fileName}
                            className="flex items-center justify-between gap-2 rounded-lg border bg-background px-3 py-2 text-xs"
                          >
                            <div className="min-w-0 flex-1">
                              <div className="font-mono font-medium text-foreground">
                                {b.fileName}
                              </div>
                              <div className="text-[11px] text-muted-foreground">
                                {b.createdAt}
                              </div>
                            </div>
                            {isConfirming ? (
                              <div className="flex items-center gap-1.5">
                                <Button
                                  type="button"
                                  variant="destructive"
                                  size="xs"
                                  disabled={restoring}
                                  onClick={() =>
                                    void handleRecoveryRestore(b.fileName)
                                  }
                                >
                                  Onayla
                                </Button>
                                <Button
                                  type="button"
                                  variant="ghost"
                                  size="xs"
                                  disabled={restoring}
                                  onClick={() => setConfirmFile(null)}
                                >
                                  İptal
                                </Button>
                              </div>
                            ) : (
                              <Button
                                type="button"
                                variant="outline"
                                size="xs"
                                disabled={restoring}
                                onClick={() => setConfirmFile(b.fileName)}
                              >
                                <RotateCcw className="size-3.5" />
                                Geri Yükle
                              </Button>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              )}
            </div>
          ) : (
            <>
              <SummaryCards />

              <Tabs
                value={activeTab}
                onValueChange={(value) => setActiveTab(value as ActiveTab)}
                className="space-y-4"
              >
                <TabsList>
                  <TabsTrigger value="stock" className="gap-2 px-3">
                    <Smartphone className="size-4" />
                    Stok
                    <Badge
                      variant="secondary"
                      className="h-5 px-1.5 text-[11px]"
                    >
                      {stockCount}
                    </Badge>
                  </TabsTrigger>
                  <TabsTrigger value="sold" className="gap-2 px-3">
                    <BadgeTurkishLira className="size-4" />
                    Satılan
                    <Badge
                      variant="secondary"
                      className="h-5 px-1.5 text-[11px]"
                    >
                      {soldMonthCount}
                    </Badge>
                  </TabsTrigger>
                  <TabsTrigger value="report" className="gap-2 px-3">
                    <BarChart3 className="size-4" />
                    Rapor
                  </TabsTrigger>
                </TabsList>

                <TabsContent value="stock" className="tab-panel-enter">
                  <StockPhonesTable />
                </TabsContent>

                <TabsContent value="sold" className="tab-panel-enter">
                  <SoldPhonesTable />
                </TabsContent>

                <TabsContent value="report" className="tab-panel-enter">
                  <MonthlyReportView />
                </TabsContent>
              </Tabs>
            </>
          )}
        </main>

        <PhoneDetailDialog />
        <PhoneFormDialog />
        <SellPhoneDialog />
        <DeleteConfirmDialog />
        <SellerSettingsDialog />
        <Toaster richColors position="bottom-right" />
      </div>

      <SaleContractPrint />
    </>
  );
}

export default App;
