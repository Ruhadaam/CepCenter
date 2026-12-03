import type { AppErrorPayload, ErrorCategory } from "@/types/phone";

export interface ParsedAppError {
  category?: ErrorCategory;
  code?: string;
  message: string;
  detail?: string;
}

const CATEGORY_TITLES: Record<ErrorCategory, string> = {
  DATABASE: "Veritabanı Hatası",
  DATABASE_CORRUPTION: "Veritabanı Bozuk",
  DISK_FULL: "Disk Dolu",
  PERMISSION_DENIED: "İzin Hatası",
  NETWORK: "Ağ Hatası",
  VALIDATION: "Geçersiz Veri",
  NOT_FOUND: "Kayıt Bulunamadı",
  MIGRATION: "Sürüm Uyumsuzluğu",
  IO: "Dosya Hatası",
  INTERNAL: "Sistem Hatası",
};

function isAppErrorObject(value: unknown): value is AppErrorPayload {
  return (
    typeof value === "object" &&
    value !== null &&
    "category" in value &&
    "message" in value &&
    typeof (value as AppErrorPayload).message === "string"
  );
}

export function parseAppError(err: unknown): ParsedAppError {
  if (isAppErrorObject(err)) {
    return {
      category: err.category,
      code: err.code,
      message: err.message,
      detail: err.detail ?? undefined,
    };
  }

  if (typeof err === "string") {
    try {
      const parsed: unknown = JSON.parse(err);
      if (isAppErrorObject(parsed)) {
        return {
          category: parsed.category,
          code: parsed.code,
          message: parsed.message,
          detail: parsed.detail ?? undefined,
        };
      }
    } catch {
      // plain string error
    }
    return { message: err };
  }

  if (err instanceof Error) {
    return { message: err.message };
  }

  return { message: "Beklenmeyen bir hata oluştu" };
}

export function formatAppErrorForToast(err: unknown): {
  title: string;
  description?: string;
  category?: ErrorCategory;
  logLine: string;
} {
  const parsed = parseAppError(err);
  const categoryTitle = parsed.category
    ? CATEGORY_TITLES[parsed.category]
    : undefined;

  const logLine = parsed.category
    ? `[${parsed.category}${parsed.code ? `:${parsed.code}` : ""}] ${parsed.message}${parsed.detail ? ` (${parsed.detail})` : ""}`
    : parsed.message;

  if (parsed.category === "VALIDATION") {
    return {
      title: parsed.message,
      category: parsed.category,
      logLine,
    };
  }

  if (categoryTitle) {
    return {
      title: categoryTitle,
      description: parsed.message,
      category: parsed.category,
      logLine,
    };
  }

  return {
    title: parsed.message,
    logLine,
  };
}
