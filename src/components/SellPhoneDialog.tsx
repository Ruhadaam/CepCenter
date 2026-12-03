import { useEffect } from "react";
import { Controller, useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { Loader2, TrendingDown, TrendingUp } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { DatePicker } from "@/components/ui/date-picker";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { formatCurrency, getTodayIso } from "@/lib/format";
import { sellPhoneSchema, type SellPhoneFormValues } from "@/schemas/phone";
import { usePhoneStore } from "@/store/usePhoneStore";

export function SellPhoneDialog() {
  const phone = usePhoneStore((s) => s.sellingPhone);
  const isSubmitting = usePhoneStore((s) => s.isSubmitting);
  const closeSellDialog = usePhoneStore((s) => s.closeSellDialog);
  const sellPhone = usePhoneStore((s) => s.sellPhone);

  const isEditingSale = phone?.status === "SOLD";

  const {
    register,
    control,
    handleSubmit,
    reset,
    watch,
    formState: { errors },
  } = useForm<SellPhoneFormValues>({
    resolver: zodResolver(sellPhoneSchema),
    defaultValues: {
      salePrice: 0,
      soldAt: getTodayIso(),
      soldToFirstName: "",
      soldToLastName: "",
      soldToTc: "",
      saleNote: "",
    },
  });

  useEffect(() => {
    if (!phone) return;
    reset({
      salePrice: phone.salePrice ?? phone.purchasePrice,
      soldAt: phone.soldAt ?? getTodayIso(),
      soldToFirstName: phone.soldToFirstName ?? "",
      soldToLastName: phone.soldToLastName ?? "",
      soldToTc: phone.soldToTc ?? "",
      saleNote: phone.saleNote ?? "",
    });
  }, [phone, reset]);

  const salePriceValue = watch("salePrice");
  const tcValue = watch("soldToTc") ?? "";
  const tcDigitsCount = tcValue.replace(/\D/g, "").length;
  const validSalePrice = Number.isFinite(salePriceValue) ? salePriceValue : 0;
  const purchasePrice = phone?.purchasePrice ?? 0;
  const profit = validSalePrice - purchasePrice;
  const marginPct = validSalePrice > 0 ? (profit / validSalePrice) * 100 : 0;

  const onSubmit = async (values: SellPhoneFormValues) => {
    if (!phone) return;
    await sellPhone(phone.id, values);
  };

  return (
    <Dialog
      open={Boolean(phone)}
      onOpenChange={(open) => {
        if (!open && !isSubmitting) closeSellDialog();
      }}
    >
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {isEditingSale ? "Satışı Düzenle" : "Satış Yap"}
          </DialogTitle>
        </DialogHeader>

        {phone && (
          <div className="flex items-center justify-between rounded-lg border bg-muted/40 px-3 py-2.5 text-xs">
            <div>
              <div className="text-sm font-semibold text-foreground">
                {phone.brand} {phone.model}
              </div>
              <div className="text-muted-foreground">
                {phone.storageGb} · {phone.color}
              </div>
            </div>
            <strong className="text-foreground tabular-nums">
              {formatCurrency(phone.purchasePrice)}
            </strong>
          </div>
        )}

        <form onSubmit={handleSubmit(onSubmit)} className="grid gap-4">
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div className="grid gap-1.5">
              <Label htmlFor="sell-price">Satış (₺) *</Label>
              <Input
                id="sell-price"
                type="number"
                min={0}
                step={1}
                {...register("salePrice", { valueAsNumber: true })}
              />
              {errors.salePrice && (
                <p className="text-xs text-destructive">
                  {errors.salePrice.message}
                </p>
              )}
            </div>

            <div className="grid gap-1.5">
              <Label htmlFor="sell-date">Tarih *</Label>
              <Controller
                control={control}
                name="soldAt"
                render={({ field }) => (
                  <DatePicker
                    id="sell-date"
                    value={field.value}
                    onChange={field.onChange}
                  />
                )}
              />
              {errors.soldAt && (
                <p className="text-xs text-destructive">
                  {errors.soldAt.message}
                </p>
              )}
            </div>
          </div>

          <div
            className={`flex items-center justify-between rounded-lg border px-3 py-2 text-xs ${
              profit >= 0
                ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-800 dark:text-emerald-300"
                : "border-destructive/40 bg-destructive/10 text-destructive"
            }`}
          >
            <div className="flex items-center gap-1.5 font-medium">
              {profit >= 0 ? (
                <TrendingUp className="size-4" />
              ) : (
                <TrendingDown className="size-4" />
              )}
              <span>{profit >= 0 ? "Kâr" : "Zarar"}</span>
            </div>
            <div className="flex items-center gap-2 tabular-nums">
              <span className="text-sm font-bold">
                {profit > 0 ? "+" : ""}
                {formatCurrency(profit)}
              </span>
              <span className="text-[11px] opacity-80">
                %{marginPct.toFixed(1)}
              </span>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <div className="grid gap-1.5">
              <Label htmlFor="sell-to-first">Müşteri Adı</Label>
              <Input
                id="sell-to-first"
                placeholder="Ad"
                {...register("soldToFirstName")}
              />
              {errors.soldToFirstName && (
                <p className="text-xs text-destructive">
                  {errors.soldToFirstName.message}
                </p>
              )}
            </div>

            <div className="grid gap-1.5">
              <Label htmlFor="sell-to-last">Müşteri Soyadı</Label>
              <Input
                id="sell-to-last"
                placeholder="Soyad"
                {...register("soldToLastName")}
              />
              {errors.soldToLastName && (
                <p className="text-xs text-destructive">
                  {errors.soldToLastName.message}
                </p>
              )}
            </div>

            <div className="grid gap-1.5">
              <div className="flex items-center justify-between">
                <Label htmlFor="sell-to-tc">TC</Label>
                {tcDigitsCount > 0 && (
                  <Badge
                    variant={tcDigitsCount === 11 ? "secondary" : "outline"}
                    className="h-4 px-1.5 text-[10px]"
                  >
                    {tcDigitsCount}/11
                  </Badge>
                )}
              </div>
              <Input
                id="sell-to-tc"
                className="font-mono"
                inputMode="numeric"
                maxLength={11}
                placeholder="11 haneli TC"
                {...register("soldToTc")}
              />
              {errors.soldToTc && (
                <p className="text-xs text-destructive">
                  {errors.soldToTc.message}
                </p>
              )}
            </div>
          </div>

          <div className="grid gap-1.5">
            <Label htmlFor="sell-note">Not</Label>
            <Textarea
              id="sell-note"
              rows={2}
              placeholder="Not..."
              {...register("saleNote")}
            />
            {errors.saleNote && (
              <p className="text-xs text-destructive">
                {errors.saleNote.message}
              </p>
            )}
          </div>

          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={closeSellDialog}
              disabled={isSubmitting}
            >
              İptal
            </Button>
            <Button type="submit" disabled={isSubmitting}>
              {isSubmitting && <Loader2 className="size-4 animate-spin" />}
              {isEditingSale ? "Kaydet" : "Onayla"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
