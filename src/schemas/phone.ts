import { z } from "zod";

const dateOrDateTimeRegex = /^\d{4}-\d{2}-\d{2}( \d{2}:\d{2})?$/;

const optionalTcSchema = z
  .string()
  .trim()
  .refine(
    (val) => val === "" || /^[1-9]\d{10}$/.test(val),
    "TC kimlik no 11 haneli rakam olmalıdır",
  );

export const phoneFormSchema = z.object({
  imei: z
    .string()
    .trim()
    .min(5, "IMEI numarası en az 5 karakter olmalıdır")
    .max(20, "IMEI numarası en fazla 20 karakter olabilir"),
  brand: z.string().trim().min(1, "Marka seçiniz"),
  model: z
    .string()
    .trim()
    .min(1, "Model adı giriniz")
    .max(100, "Model adı en fazla 100 karakter olabilir"),
  storageGb: z.string().trim().min(1, "Depolama seçiniz"),
  color: z
    .string()
    .trim()
    .min(1, "Renk giriniz")
    .max(50, "Renk en fazla 50 karakter olabilir"),
  condition: z.string().trim().min(1, "Durum seçiniz"),
  purchasePrice: z
    .number({ invalid_type_error: "Geçerli bir alış fiyatı girin" })
    .min(0, "Alış fiyatı negatif olamaz"),
  purchasedAt: z
    .string()
    .regex(dateOrDateTimeRegex, "Geçerli bir tarih seçiniz"),
  purchasedFromFirstName: z
    .string()
    .trim()
    .max(60, "Ad en fazla 60 karakter olabilir"),
  purchasedFromLastName: z
    .string()
    .trim()
    .max(60, "Soyad en fazla 60 karakter olabilir"),
  purchasedFromTc: optionalTcSchema,
  notes: z.string().trim().max(500, "Not en fazla 500 karakter olabilir"),
});

export type PhoneFormValues = z.infer<typeof phoneFormSchema>;

export const sellPhoneSchema = z.object({
  salePrice: z
    .number({ invalid_type_error: "Geçerli bir satış fiyatı girin" })
    .min(0, "Satış fiyatı negatif olamaz"),
  soldAt: z
    .string()
    .regex(dateOrDateTimeRegex, "Geçerli bir tarih seçiniz"),
  soldToFirstName: z
    .string()
    .trim()
    .max(60, "Ad en fazla 60 karakter olabilir"),
  soldToLastName: z
    .string()
    .trim()
    .max(60, "Soyad en fazla 60 karakter olabilir"),
  soldToTc: optionalTcSchema,
  saleNote: z
    .string()
    .trim()
    .max(300, "Satış notu en fazla 300 karakter olabilir"),
});

export type SellPhoneFormValues = z.infer<typeof sellPhoneSchema>;
