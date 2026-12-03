import { useEffect } from "react";
import { Controller, useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { Loader2 } from "lucide-react";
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { getTodayIso } from "@/lib/format";
import { phoneFormSchema, type PhoneFormValues } from "@/schemas/phone";
import { usePhoneStore } from "@/store/usePhoneStore";
import {
  COLOR_SUGGESTIONS,
  CONDITION_OPTIONS,
  PHONE_BRANDS,
  STORAGE_OPTIONS,
} from "@/types/phone";

function createDefaultValues(): PhoneFormValues {
  return {
    imei: "",
    brand: PHONE_BRANDS[0],
    model: "",
    storageGb: "128 GB",
    color: "",
    condition: "İkinci El",
    purchasePrice: 0,
    purchasedAt: getTodayIso(),
    purchasedFromFirstName: "",
    purchasedFromLastName: "",
    purchasedFromTc: "",
    notes: "",
  };
}

export function PhoneFormDialog() {
  const open = usePhoneStore((s) => s.phoneDialogOpen);
  const editingPhone = usePhoneStore((s) => s.editingPhone);
  const isSubmitting = usePhoneStore((s) => s.isSubmitting);
  const closePhoneDialog = usePhoneStore((s) => s.closePhoneDialog);
  const createPhone = usePhoneStore((s) => s.createPhone);
  const updatePhone = usePhoneStore((s) => s.updatePhone);

  const isEditing = Boolean(editingPhone);

  const {
    register,
    control,
    handleSubmit,
    reset,
    watch,
    formState: { errors },
  } = useForm<PhoneFormValues>({
    resolver: zodResolver(phoneFormSchema),
    defaultValues: createDefaultValues(),
  });

  const imeiValue = watch("imei") ?? "";
  const imeiDigitsCount = imeiValue.replace(/\D/g, "").length;
  const tcValue = watch("purchasedFromTc") ?? "";
  const tcDigitsCount = tcValue.replace(/\D/g, "").length;

  useEffect(() => {
    if (!open) return;
    if (editingPhone) {
      reset({
        imei: editingPhone.imei,
        brand: editingPhone.brand,
        model: editingPhone.model,
        storageGb: editingPhone.storageGb,
        color: editingPhone.color,
        condition: editingPhone.condition,
        purchasePrice: editingPhone.purchasePrice,
        purchasedAt: editingPhone.purchasedAt,
        purchasedFromFirstName: editingPhone.purchasedFromFirstName,
        purchasedFromLastName: editingPhone.purchasedFromLastName,
        purchasedFromTc: editingPhone.purchasedFromTc,
        notes: editingPhone.notes,
      });
    } else {
      reset(createDefaultValues());
    }
  }, [open, editingPhone, reset]);

  const onSubmit = async (values: PhoneFormValues) => {
    if (editingPhone) {
      await updatePhone(editingPhone.id, values);
    } else {
      await createPhone(values);
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        if (!nextOpen && !isSubmitting) closePhoneDialog();
      }}
    >
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>
            {isEditing ? "Telefonu Düzenle" : "Telefon Ekle"}
          </DialogTitle>
        </DialogHeader>

        <form onSubmit={handleSubmit(onSubmit)} className="grid gap-4">
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div className="grid gap-1.5">
              <div className="flex items-center justify-between">
                <Label htmlFor="phone-imei">IMEI *</Label>
                <Badge
                  variant={imeiDigitsCount === 15 ? "secondary" : "outline"}
                  className="h-4 px-1.5 text-[10px]"
                >
                  {imeiDigitsCount} hane
                </Badge>
              </div>
              <Input
                id="phone-imei"
                className="font-mono"
                placeholder="354829104728191"
                {...register("imei")}
              />
              {errors.imei && (
                <p className="text-xs text-destructive">
                  {errors.imei.message}
                </p>
              )}
            </div>

            <div className="grid gap-1.5">
              <Label htmlFor="phone-condition">Durum *</Label>
              <Controller
                control={control}
                name="condition"
                render={({ field }) => (
                  <Select
                    value={field.value}
                    onValueChange={(value) => field.onChange(value ?? "")}
                  >
                    <SelectTrigger id="phone-condition" className="w-full">
                      <SelectValue placeholder="Seçin" />
                    </SelectTrigger>
                    <SelectContent>
                      {CONDITION_OPTIONS.map((item) => (
                        <SelectItem key={item} value={item}>
                          {item}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                )}
              />
              {errors.condition && (
                <p className="text-xs text-destructive">
                  {errors.condition.message}
                </p>
              )}
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div className="grid gap-1.5">
              <Label htmlFor="phone-brand">Marka *</Label>
              <Controller
                control={control}
                name="brand"
                render={({ field }) => (
                  <Select
                    value={field.value}
                    onValueChange={(value) => field.onChange(value ?? "")}
                  >
                    <SelectTrigger id="phone-brand" className="w-full">
                      <SelectValue placeholder="Seçin" />
                    </SelectTrigger>
                    <SelectContent>
                      {PHONE_BRANDS.map((brand) => (
                        <SelectItem key={brand} value={brand}>
                          {brand}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                )}
              />
              {errors.brand && (
                <p className="text-xs text-destructive">
                  {errors.brand.message}
                </p>
              )}
            </div>

            <div className="grid gap-1.5">
              <Label htmlFor="phone-model">Model *</Label>
              <Input
                id="phone-model"
                placeholder="iPhone 15 Pro"
                {...register("model")}
              />
              {errors.model && (
                <p className="text-xs text-destructive">
                  {errors.model.message}
                </p>
              )}
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div className="grid gap-1.5">
              <Label htmlFor="phone-storage">Depolama *</Label>
              <Controller
                control={control}
                name="storageGb"
                render={({ field }) => (
                  <Select
                    value={field.value}
                    onValueChange={(value) => field.onChange(value ?? "")}
                  >
                    <SelectTrigger id="phone-storage" className="w-full">
                      <SelectValue placeholder="Seçin" />
                    </SelectTrigger>
                    <SelectContent>
                      {STORAGE_OPTIONS.map((gb) => (
                        <SelectItem key={gb} value={gb}>
                          {gb}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                )}
              />
              {errors.storageGb && (
                <p className="text-xs text-destructive">
                  {errors.storageGb.message}
                </p>
              )}
            </div>

            <div className="grid gap-1.5">
              <Label htmlFor="phone-color">Renk *</Label>
              <Input
                id="phone-color"
                list="phone-color-suggestions"
                placeholder="Doğal Titanyum"
                {...register("color")}
              />
              <datalist id="phone-color-suggestions">
                {COLOR_SUGGESTIONS.map((c) => (
                  <option key={c} value={c} />
                ))}
              </datalist>
              {errors.color && (
                <p className="text-xs text-destructive">
                  {errors.color.message}
                </p>
              )}
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div className="grid gap-1.5">
              <Label htmlFor="phone-purchase-price">Alış (₺) *</Label>
              <Input
                id="phone-purchase-price"
                type="number"
                min={0}
                step={1}
                {...register("purchasePrice", { valueAsNumber: true })}
              />
              {errors.purchasePrice && (
                <p className="text-xs text-destructive">
                  {errors.purchasePrice.message}
                </p>
              )}
            </div>

            <div className="grid gap-1.5">
              <Label htmlFor="phone-purchased-at">Tarih *</Label>
              <Controller
                control={control}
                name="purchasedAt"
                render={({ field }) => (
                  <DatePicker
                    id="phone-purchased-at"
                    value={field.value}
                    onChange={field.onChange}
                  />
                )}
              />
              {errors.purchasedAt && (
                <p className="text-xs text-destructive">
                  {errors.purchasedAt.message}
                </p>
              )}
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <div className="grid gap-1.5">
              <Label htmlFor="phone-purchased-from-first">Satıcı Adı</Label>
              <Input
                id="phone-purchased-from-first"
                placeholder="Ad"
                {...register("purchasedFromFirstName")}
              />
              {errors.purchasedFromFirstName && (
                <p className="text-xs text-destructive">
                  {errors.purchasedFromFirstName.message}
                </p>
              )}
            </div>

            <div className="grid gap-1.5">
              <Label htmlFor="phone-purchased-from-last">Satıcı Soyadı</Label>
              <Input
                id="phone-purchased-from-last"
                placeholder="Soyad"
                {...register("purchasedFromLastName")}
              />
              {errors.purchasedFromLastName && (
                <p className="text-xs text-destructive">
                  {errors.purchasedFromLastName.message}
                </p>
              )}
            </div>

            <div className="grid gap-1.5">
              <div className="flex items-center justify-between">
                <Label htmlFor="phone-purchased-from-tc">TC</Label>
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
                id="phone-purchased-from-tc"
                className="font-mono"
                inputMode="numeric"
                maxLength={11}
                placeholder="11 haneli TC"
                {...register("purchasedFromTc")}
              />
              {errors.purchasedFromTc && (
                <p className="text-xs text-destructive">
                  {errors.purchasedFromTc.message}
                </p>
              )}
            </div>
          </div>

          <div className="grid gap-1.5">
            <Label htmlFor="phone-notes">Not</Label>
            <Textarea
              id="phone-notes"
              rows={2}
              placeholder="Not..."
              {...register("notes")}
            />
            {errors.notes && (
              <p className="text-xs text-destructive">{errors.notes.message}</p>
            )}
          </div>

          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={closePhoneDialog}
              disabled={isSubmitting}
            >
              İptal
            </Button>
            <Button type="submit" disabled={isSubmitting}>
              {isSubmitting && <Loader2 className="size-4 animate-spin" />}
              {isEditing ? "Kaydet" : "Ekle"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
