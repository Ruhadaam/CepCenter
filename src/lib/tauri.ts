import { invoke } from "@tauri-apps/api/core";
import type {
  BackupInfo,
  CreatePhoneInput,
  DbIntegrityReport,
  ExportResult,
  MonthlyHistoryRow,
  MonthlySummary,
  Phone,
  SellPhoneInput,
  StressSeedResult,
  SystemStatus,
  UpdatePhoneInput,
} from "@/types/phone";

export async function listPhones(): Promise<Phone[]> {
  return invoke<Phone[]>("list_phones");
}

export async function createPhone(input: CreatePhoneInput): Promise<Phone> {
  return invoke<Phone>("create_phone", { input });
}

export async function updatePhone(
  id: number,
  input: UpdatePhoneInput,
): Promise<Phone> {
  return invoke<Phone>("update_phone", { id, input });
}

export async function sellPhone(
  id: number,
  input: SellPhoneInput,
): Promise<Phone> {
  return invoke<Phone>("sell_phone", { id, input });
}

export async function cancelSale(id: number): Promise<Phone> {
  return invoke<Phone>("cancel_sale", { id });
}

export async function deletePhone(id: number): Promise<void> {
  return invoke<void>("delete_phone", { id });
}

export async function getMonthlySummary(
  month: string,
): Promise<MonthlySummary> {
  return invoke<MonthlySummary>("get_monthly_summary", { month });
}

export async function listMonthlyHistory(): Promise<MonthlyHistoryRow[]> {
  return invoke<MonthlyHistoryRow[]>("list_monthly_history");
}

export async function getLogDir(): Promise<string> {
  return invoke<string>("get_log_dir");
}

export async function openLogDir(): Promise<void> {
  return invoke<void>("open_log_dir");
}

export async function checkDbIntegrity(): Promise<DbIntegrityReport> {
  return invoke<DbIntegrityReport>("check_db_integrity");
}

export async function getSystemStatus(): Promise<SystemStatus> {
  return invoke<SystemStatus>("get_system_status");
}

export async function listBackups(): Promise<BackupInfo[]> {
  return invoke<BackupInfo[]>("list_backups");
}

export async function createBackupNow(): Promise<BackupInfo> {
  return invoke<BackupInfo>("create_backup_now");
}

export async function restoreBackup(
  fileName: string,
): Promise<DbIntegrityReport> {
  return invoke<DbIntegrityReport>("restore_backup", { fileName });
}

export async function openBackupDir(): Promise<void> {
  return invoke<void>("open_backup_dir");
}

export async function exportPhonesCsv(): Promise<ExportResult> {
  return invoke<ExportResult>("export_phones_csv");
}

export async function exportPhonesXlsx(): Promise<ExportResult> {
  return invoke<ExportResult>("export_phones_xlsx");
}

export async function openExportDir(): Promise<void> {
  return invoke<void>("open_export_dir");
}

export async function seedStressPhones(
  count: number,
): Promise<StressSeedResult> {
  return invoke<StressSeedResult>("seed_stress_phones", { count });
}

export async function clearStressPhones(): Promise<number> {
  return invoke<number>("clear_stress_phones");
}
