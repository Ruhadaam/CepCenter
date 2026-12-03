use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Phone {
    pub id: i64,
    pub imei: String,
    pub brand: String,
    pub model: String,
    pub storage_gb: String,
    pub color: String,
    pub condition: String,
    pub purchase_price: f64,
    pub purchased_at: String,
    pub purchased_from: String,
    pub purchased_from_first_name: String,
    pub purchased_from_last_name: String,
    pub purchased_from_tc: String,
    pub notes: String,
    pub status: String,
    pub sale_price: Option<f64>,
    pub sold_at: Option<String>,
    pub sold_to: String,
    pub sold_to_first_name: String,
    pub sold_to_last_name: String,
    pub sold_to_tc: String,
    pub sale_note: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePhoneInput {
    pub imei: String,
    pub brand: String,
    pub model: String,
    pub storage_gb: String,
    pub color: String,
    pub condition: String,
    pub purchase_price: f64,
    pub purchased_at: String,
    #[serde(default)]
    pub purchased_from_first_name: String,
    #[serde(default)]
    pub purchased_from_last_name: String,
    #[serde(default)]
    pub purchased_from_tc: String,
    pub notes: String,
}

pub type UpdatePhoneInput = CreatePhoneInput;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SellPhoneInput {
    pub sale_price: f64,
    pub sold_at: String,
    #[serde(default)]
    pub sold_to_first_name: String,
    #[serde(default)]
    pub sold_to_last_name: String,
    #[serde(default)]
    pub sold_to_tc: String,
    pub sale_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlySummary {
    pub month: String,
    pub purchased_count: i64,
    pub purchased_total: f64,
    pub sold_count: i64,
    pub sold_revenue: f64,
    pub sold_cost: f64,
    pub monthly_profit: f64,
    pub remaining_stock_count: i64,
    pub remaining_stock_cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyHistoryRow {
    pub month: String,
    pub purchased_count: i64,
    pub purchased_total: f64,
    pub sold_count: i64,
    pub sold_revenue: f64,
    pub sold_cost: f64,
    pub profit: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbIntegrityReport {
    pub ok: bool,
    pub integrity_message: String,
    pub foreign_key_errors: i64,
    pub phone_count: i64,
    pub event_count: i64,
    pub journal_mode: String,
    pub schema_version: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file_name: String,
    pub file_path: String,
    pub kind: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub format: String,
    pub file_path: String,
    pub file_name: String,
    pub row_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStatus {
    pub db_status: String,
    pub app_version: String,
    pub schema_version: i32,
    pub expected_schema_version: i32,
    pub recovered_from_interrupted_update: bool,
    pub last_backup_at: Option<String>,
    pub backup_count: usize,
    pub backup_dir: String,
    pub export_dir: String,
    pub log_dir: String,
    pub startup_error: Option<AppError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StressSeedResult {
    pub inserted_count: usize,
    pub stock_count: usize,
    pub sold_count: usize,
    pub elapsed_ms: u128,
}
