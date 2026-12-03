import { useEffect, useState } from "react";
import {
  BadgeTurkishLira,
  Check,
  Copy,
  Pencil,
  Printer,
  Smartphone,
  Trash2,
  TrendingDown,
  TrendingUp,
  Undo2,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { getColorSwatchStyle } from "@/lib/colors";
import { formatCurrency, formatDate } from "@/lib/format";
import { usePhoneStore } from "@/store/usePhoneStore";

export function PhoneDetailDialog() {
  const phone = usePhoneStore((s) => s.detailPhone);
  const isSubmitting = usePhoneStore((s) => s.isSubmitting);
  const closeDetailDialog = usePhoneStore((s) => s.closeDetailDialog);
  const openEditDialog = usePhoneStore((s) => s.openEditDialog);
  const openSellDialog = usePhoneStore((s) => s.openSellDialog);
  const openDeleteDialog = usePhoneStore((s) => s.openDeleteDialog);
  const cancelSale = usePhoneStore((s) => s.cancelSale);
  const triggerPrintContract = usePhoneStore((s) => s.triggerPrintContract);

  const [copied, setCopied] = useState(false);

  useEffect(() => {
    setCopied(false);
  }, [phone?.id]);

  const handleCopyImei = async () => {
    if (!phone) return;
    try {
      await navigator.clipboard.writeText(phone.imei);
      setCopied(true);
      toast.success("IMEI kopyalandı");
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      toast.error("Kopyalanamadı");
    }
  };

  const isSold = phone?.status === "SOLD";
  const salePrice = phone?.salePrice ?? 0;
  const profit = phone ? salePrice - phone.purchasePrice : 0;
  const marginPct = salePrice > 0 ? (profit / salePrice) * 100 : 0;

  return (
    <Dialog
      open={Boolean(phone)}
      onOpenChange={(open) => {
        if (!open) closeDetailDialog();
      }}
    >
      <DialogContent className="sm:max-w-lg">
        {phone && (
          <>
            <DialogHeader>
              <div className="flex flex-wrap items-start justify-between gap-2 pr-8">
                <div className="flex items-center gap-2.5">
                  <div className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-indigo-50 text-indigo-600 ring-1 ring-indigo-200/70 dark:bg-indigo-950/60 dark:text-indigo-300 dark:ring-indigo-800/60">
                    <Smartphone className="size-4" />
                  </div>
                  <div>
                    <DialogTitle className="text-base font-semibold">
                      {phone.brand} {phone.model}
                    </DialogTitle>
                    <DialogDescription className="text-xs">
                      {phone.storageGb} · {phone.color}
                    </DialogDescription>
                  </div>
                </div>

                <div className="flex items-center gap-1.5">
                  <Badge variant="outline" className="text-[11px]">
                    {phone.condition}
                  </Badge>
                  {isSold ? (
                    <Badge
                      variant="secondary"
                      className="border-emerald-500/30 bg-emerald-500/12 text-emerald-700 dark:text-emerald-400"
                    >
                      Satıldı
                    </Badge>
                  ) : (
                    <Badge
                      variant="secondary"
                      className="border-indigo-500/30 bg-indigo-500/12 text-indigo-700 dark:text-indigo-300"
                    >
                      Stokta
                    </Badge>
                  )}
                </div>
              </div>
            </DialogHeader>

            <div className="space-y-3.5">
              <div className="flex items-center justify-between gap-3 rounded-xl border border-indigo-200/80 bg-indigo-50/70 px-3.5 py-2.5 dark:border-indigo-800/50 dark:bg-indigo-950/30">
                <div>
                  <div className="text-[11px] font-medium uppercase tracking-wider text-indigo-700/80 dark:text-indigo-300/80">
                    IMEI
                  </div>
                  <div className="mt-0.5 font-mono text-sm font-semibold tracking-wide text-foreground">
                    {phone.imei}
                  </div>
                </div>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => void handleCopyImei()}
                  className="bg-card"
                >
                  {copied ? (
                    <>
                      <Check className="size-3.5 text-emerald-600" />
                      Kopyalandı
                    </>
                  ) : (
                    <>
                      <Copy className="size-3.5" />
                      Kopyala
                    </>
                  )}
                </Button>
              </div>

              <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                <div className="rounded-lg border bg-muted/35 px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">Marka</div>
                  <div className="mt-0.5 text-xs font-semibold">
                    {phone.brand}
                  </div>
                </div>
                <div className="rounded-lg border bg-muted/35 px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">
                    Kapasite
                  </div>
                  <div className="mt-0.5 text-xs font-semibold">
                    {phone.storageGb}
                  </div>
                </div>
                <div className="rounded-lg border bg-muted/35 px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">Renk</div>
                  <div className="mt-0.5 flex items-center gap-1.5 text-xs font-semibold">
                    <span
                      className="inline-block size-2.5 shrink-0 rounded-full ring-1 ring-slate-900/15"
                      style={{
                        backgroundColor: getColorSwatchStyle(phone.color),
                      }}
                    />
                    <span className="truncate">{phone.color}</span>
                  </div>
                </div>
                <div className="rounded-lg border bg-muted/35 px-3 py-2">
                  <div className="text-[11px] text-muted-foreground">Durum</div>
                  <div className="mt-0.5 text-xs font-semibold">
                    {phone.condition}
                  </div>
                </div>
              </div>

              <div className="space-y-2 rounded-xl border bg-card p-3.5">
                <div className="text-xs font-semibold text-foreground">Alım</div>
                <div className="grid grid-cols-2 gap-y-2 text-xs sm:grid-cols-4">
                  <div>
                    <div className="text-muted-foreground">Fiyat</div>
                    <div className="mt-0.5 font-semibold text-foreground tabular-nums">
                      {formatCurrency(phone.purchasePrice)}
                    </div>
                  </div>
                  <div>
                    <div className="text-muted-foreground">Tarih</div>
                    <div className="mt-0.5 font-medium tabular-nums">
                      {formatDate(phone.purchasedAt)}
                    </div>
                  </div>
                  <div>
                    <div className="text-muted-foreground">Satıcı</div>
                    <div className="mt-0.5 font-medium">
                      {[phone.purchasedFromFirstName, phone.purchasedFromLastName]
                        .filter(Boolean)
                        .join(" ") ||
                        phone.purchasedFrom ||
                        "-"}
                    </div>
                  </div>
                  <div>
                    <div className="text-muted-foreground">TC</div>
                    <div className="mt-0.5 font-mono font-medium tabular-nums">
                      {phone.purchasedFromTc || "-"}
                    </div>
                  </div>
                </div>
                {phone.notes && (
                  <div className="border-t pt-2 text-xs">
                    <span className="text-muted-foreground">Not: </span>
                    <span className="text-foreground">{phone.notes}</span>
                  </div>
                )}
              </div>

              {isSold && (
                <div className="space-y-2.5 rounded-xl border border-emerald-200/80 bg-emerald-50/45 p-3.5 dark:border-emerald-800/40 dark:bg-emerald-950/20">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-semibold text-foreground">
                      Satış
                    </span>
                    <div
                      className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-semibold tabular-nums ${
                        profit >= 0
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                          : "bg-destructive/15 text-destructive"
                      }`}
                    >
                      {profit >= 0 ? (
                        <TrendingUp className="size-3.5" />
                      ) : (
                        <TrendingDown className="size-3.5" />
                      )}
                      {profit > 0 ? "+" : ""}
                      {formatCurrency(profit)} (%{marginPct.toFixed(1)})
                    </div>
                  </div>
                  <div className="grid grid-cols-2 gap-y-2 text-xs sm:grid-cols-4">
                    <div>
                      <div className="text-muted-foreground">Fiyat</div>
                      <div className="mt-0.5 font-semibold text-foreground tabular-nums">
                        {formatCurrency(salePrice)}
                      </div>
                    </div>
                    <div>
                      <div className="text-muted-foreground">Tarih</div>
                      <div className="mt-0.5 font-medium tabular-nums">
                        {formatDate(phone.soldAt)}
                      </div>
                    </div>
                    <div>
                      <div className="text-muted-foreground">Müşteri</div>
                      <div className="mt-0.5 font-medium">
                        {[phone.soldToFirstName, phone.soldToLastName]
                          .filter(Boolean)
                          .join(" ") ||
                          phone.soldTo ||
                          "-"}
                      </div>
                    </div>
                    <div>
                      <div className="text-muted-foreground">TC</div>
                      <div className="mt-0.5 font-mono font-medium tabular-nums">
                        {phone.soldToTc || "-"}
                      </div>
                    </div>
                  </div>
                  {phone.saleNote && (
                    <div className="border-t border-emerald-200/60 pt-2 text-xs dark:border-emerald-800/40">
                      <span className="text-muted-foreground">Not: </span>
                      <span className="text-foreground">{phone.saleNote}</span>
                    </div>
                  )}
                </div>
              )}
            </div>

            <DialogFooter className="sm:justify-between">
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                disabled={isSubmitting}
                onClick={() => {
                  const target = phone;
                  closeDetailDialog();
                  openDeleteDialog(target);
                }}
              >
                <Trash2 className="size-3.5" />
                Sil
              </Button>

              <div className="flex flex-wrap items-center gap-2">
                {!isSold ? (
                  <>
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={() => {
                        const target = phone;
                        closeDetailDialog();
                        openEditDialog(target);
                      }}
                    >
                      <Pencil className="size-3.5" />
                      Düzenle
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      className="bg-emerald-600 text-white hover:bg-emerald-700"
                      onClick={() => {
                        const target = phone;
                        closeDetailDialog();
                        openSellDialog(target);
                      }}
                    >
                      <BadgeTurkishLira className="size-3.5" />
                      Sat
                    </Button>
                  </>
                ) : (
                  <>
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={() => triggerPrintContract(phone)}
                    >
                      <Printer className="size-3.5" />
                      Yazdır
                    </Button>
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      disabled={isSubmitting}
                      onClick={async () => {
                        const ok = await cancelSale(phone.id);
                        if (ok) closeDetailDialog();
                      }}
                    >
                      <Undo2 className="size-3.5" />
                      İade Al
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      onClick={() => {
                        const target = phone;
                        closeDetailDialog();
                        openSellDialog(target);
                      }}
                    >
                      <Pencil className="size-3.5" />
                      Düzenle
                    </Button>
                  </>
                )}
              </div>
            </DialogFooter>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}
