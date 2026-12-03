export type PhoneStatus = "IN_STOCK" | "SOLD";

export type PhoneCondition = "Sıfır" | "İkinci El" | "Yurt Dışı";

export interface Phone {
  id: number;
  imei: string;
  brand: string;
  model: string;
  storageGb: string;
  color: string;
  condition: string;
  purchasePrice: number;
  purchasedAt: string;
  purchasedFrom: string;
  purchasedFromFirstName: string;
  purchasedFromLastName: string;
  purchasedFromTc: string;
  notes: string;
  status: PhoneStatus;
  salePrice: number | null;
  soldAt: string | null;
  soldTo: string;
  soldToFirstName: string;
  soldToLastName: string;
  soldToTc: string;
  saleNote: string;
  createdAt: string;
  updatedAt: string;
}

export interface CreatePhoneInput {
  imei: string;
  brand: string;
  model: string;
  storageGb: string;
  color: string;
  condition: string;
  purchasePrice: number;
  purchasedAt: string;
  purchasedFromFirstName: string;
  purchasedFromLastName: string;
  purchasedFromTc: string;
  notes: string;
}

export type UpdatePhoneInput = CreatePhoneInput;

export interface SellPhoneInput {
  salePrice: number;
  soldAt: string;
  soldToFirstName: string;
  soldToLastName: string;
  soldToTc: string;
  saleNote: string;
}

export interface MonthlySummary {
  month: string;
  purchasedCount: number;
  purchasedTotal: number;
  soldCount: number;
  soldRevenue: number;
  soldCost: number;
  monthlyProfit: number;
  remainingStockCount: number;
  remainingStockCost: number;
}

export interface MonthlyHistoryRow {
  month: string;
  purchasedCount: number;
  purchasedTotal: number;
  soldCount: number;
  soldRevenue: number;
  soldCost: number;
  profit: number;
}

export type ErrorCategory =
  | "DATABASE"
  | "DATABASE_CORRUPTION"
  | "DISK_FULL"
  | "PERMISSION_DENIED"
  | "NETWORK"
  | "VALIDATION"
  | "NOT_FOUND"
  | "MIGRATION"
  | "IO"
  | "INTERNAL";

export interface AppErrorPayload {
  category: ErrorCategory;
  code: string;
  message: string;
  detail?: string | null;
}

export interface DbIntegrityReport {
  ok: boolean;
  integrityMessage: string;
  foreignKeyErrors: number;
  phoneCount: number;
  eventCount: number;
  journalMode: string;
  schemaVersion: number;
}

export interface BackupInfo {
  fileName: string;
  filePath: string;
  kind: "auto" | "manual" | "pre_migration" | "pre_restore" | "shutdown" | string;
  sizeBytes: number;
  createdAt: string;
}

export interface ExportResult {
  format: "csv" | "xlsx";
  filePath: string;
  fileName: string;
  rowCount: number;
}

export interface SystemStatus {
  dbStatus: "HEALTHY" | "CORRUPTED" | "MIGRATION_BLOCKED";
  appVersion: string;
  schemaVersion: number;
  expectedSchemaVersion: number;
  recoveredFromInterruptedUpdate: boolean;
  lastBackupAt: string | null;
  backupCount: number;
  backupDir: string;
  exportDir: string;
  logDir: string;
  startupError: AppErrorPayload | null;
}

export interface StressSeedResult {
  insertedCount: number;
  stockCount: number;
  soldCount: number;
  elapsedMs: number;
}

export const PHONE_BRANDS = [
  "Apple",
  "Samsung",
  "Xiaomi",
  "Huawei",
  "Oppo",
  "Realme",
  "Honor",
  "Poco",
  "Vivo",
  "Google",
  "Diğer",
] as const;

export const STORAGE_OPTIONS = [
  "64 GB",
  "128 GB",
  "256 GB",
  "512 GB",
  "1 TB",
  "2 TB",
] as const;

export const CONDITION_OPTIONS: PhoneCondition[] = [
  "İkinci El",
  "Sıfır",
  "Yurt Dışı",
];

export const COLOR_SUGGESTIONS = [
  "Siyah",
  "Beyaz",
  "Doğal Titanyum",
  "Çöl Titanyumu",
  "Mavi",
  "Gri",
  "Yeşil",
  "Mor",
  "Altın",
  "Gümüş",
  "Kırmızı",
] as const;
