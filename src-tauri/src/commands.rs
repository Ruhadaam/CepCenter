use std::fs;
use std::path::PathBuf;
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::backup;
use crate::db::{self, DbState, APP_VERSION, CURRENT_SCHEMA_VERSION};
use crate::error::AppError;
use crate::export;
use crate::models::{
    BackupInfo, CreatePhoneInput, DbIntegrityReport, ExportResult, MonthlyHistoryRow,
    MonthlySummary, Phone, SellPhoneInput, StressSeedResult, SystemStatus, UpdatePhoneInput,
};

pub struct LogDirState(pub PathBuf);

fn lock_db_failed(op: &str) -> AppError {
    log::error!("{op}: veritabanı kilidi alınamadı");
    AppError::internal("DB_LOCK_POISONED", "Veritabanı kilidi alınamadı", None)
}

#[tauri::command]
pub fn list_phones(state: State<'_, DbState>) -> Result<Vec<Phone>, AppError> {
    let manager = state.0.lock().map_err(|_| lock_db_failed("list_phones"))?;
    let conn = manager.conn_ref()?;
    db::list_phones(conn).map_err(|e| {
        log::error!("list_phones hatası: {e}");
        e
    })
}

#[tauri::command]
pub fn create_phone(
    state: State<'_, DbState>,
    input: CreatePhoneInput,
) -> Result<Phone, AppError> {
    let mut manager = state.0.lock().map_err(|_| lock_db_failed("create_phone"))?;
    let conn = manager.conn_mut()?;
    match db::create_phone(conn, input) {
        Ok(phone) => {
            manager.dirty = true;
            log::info!(
                "Yeni telefon eklendi: id={}, {} {}, IMEI={}",
                phone.id,
                phone.brand,
                phone.model,
                phone.imei
            );
            Ok(phone)
        }
        Err(e) => {
            log::warn!("create_phone reddedildi: {e}");
            Err(e)
        }
    }
}

#[tauri::command]
pub fn update_phone(
    state: State<'_, DbState>,
    id: i64,
    input: UpdatePhoneInput,
) -> Result<Phone, AppError> {
    let mut manager = state.0.lock().map_err(|_| lock_db_failed("update_phone"))?;
    let conn = manager.conn_mut()?;
    match db::update_phone(conn, id, input) {
        Ok(phone) => {
            manager.dirty = true;
            log::info!(
                "Telefon güncellendi: id={}, {} {}, IMEI={}",
                phone.id,
                phone.brand,
                phone.model,
                phone.imei
            );
            Ok(phone)
        }
        Err(e) => {
            log::warn!("update_phone hatası (id={id}): {e}");
            Err(e)
        }
    }
}

#[tauri::command]
pub fn sell_phone(
    state: State<'_, DbState>,
    id: i64,
    input: SellPhoneInput,
) -> Result<Phone, AppError> {
    let mut manager = state.0.lock().map_err(|_| lock_db_failed("sell_phone"))?;
    let conn = manager.conn_mut()?;
    match db::sell_phone(conn, id, input) {
        Ok(phone) => {
            manager.dirty = true;
            log::info!(
                "Telefon satışı kaydedildi: id={}, {} {}, satış={:?}, tarih={:?}",
                phone.id,
                phone.brand,
                phone.model,
                phone.sale_price,
                phone.sold_at
            );
            Ok(phone)
        }
        Err(e) => {
            log::warn!("sell_phone hatası (id={id}): {e}");
            Err(e)
        }
    }
}

#[tauri::command]
pub fn cancel_sale(state: State<'_, DbState>, id: i64) -> Result<Phone, AppError> {
    let mut manager = state.0.lock().map_err(|_| lock_db_failed("cancel_sale"))?;
    let conn = manager.conn_mut()?;
    match db::cancel_sale(conn, id) {
        Ok(phone) => {
            manager.dirty = true;
            log::info!(
                "Satış geri alındı (iade): id={}, {} {}",
                phone.id,
                phone.brand,
                phone.model
            );
            Ok(phone)
        }
        Err(e) => {
            log::warn!("cancel_sale hatası (id={id}): {e}");
            Err(e)
        }
    }
}

#[tauri::command]
pub fn delete_phone(state: State<'_, DbState>, id: i64) -> Result<(), AppError> {
    let mut manager = state.0.lock().map_err(|_| lock_db_failed("delete_phone"))?;
    let conn = manager.conn_mut()?;
    match db::delete_phone(conn, id) {
        Ok(()) => {
            manager.dirty = true;
            log::info!("Telefon kaydı silindi: id={id}");
            Ok(())
        }
        Err(e) => {
            log::warn!("delete_phone hatası (id={id}): {e}");
            Err(e)
        }
    }
}

#[tauri::command]
pub fn get_monthly_summary(
    state: State<'_, DbState>,
    month: String,
) -> Result<MonthlySummary, AppError> {
    let manager = state
        .0
        .lock()
        .map_err(|_| lock_db_failed("get_monthly_summary"))?;
    let conn = manager.conn_ref()?;
    db::get_monthly_summary(conn, &month).map_err(|e| {
        log::error!("get_monthly_summary hatası (month={month}): {e}");
        e
    })
}

#[tauri::command]
pub fn list_monthly_history(
    state: State<'_, DbState>,
) -> Result<Vec<MonthlyHistoryRow>, AppError> {
    let manager = state
        .0
        .lock()
        .map_err(|_| lock_db_failed("list_monthly_history"))?;
    let conn = manager.conn_ref()?;
    db::list_monthly_history(conn).map_err(|e| {
        log::error!("list_monthly_history hatası: {e}");
        e
    })
}

#[tauri::command]
pub fn get_log_dir(state: State<'_, LogDirState>) -> String {
    state.0.to_string_lossy().into_owned()
}

#[tauri::command]
pub fn open_log_dir(
    app: tauri::AppHandle,
    state: State<'_, LogDirState>,
) -> Result<(), AppError> {
    fs::create_dir_all(&state.0)
        .map_err(|e| AppError::from_io("Log klasörü oluşturulamadı", e))?;
    let path_str = state.0.to_string_lossy().into_owned();
    app.opener()
        .open_path(&path_str, None::<&str>)
        .map_err(|e| AppError::io("OPEN_DIR_FAILED", format!("Log klasörü açılamadı: {e}"), None))?;
    log::info!("Log klasörü açıldı: {path_str}");
    Ok(())
}

#[tauri::command]
pub fn check_db_integrity(state: State<'_, DbState>) -> Result<DbIntegrityReport, AppError> {
    let manager = state
        .0
        .lock()
        .map_err(|_| lock_db_failed("check_db_integrity"))?;
    let conn = manager.conn_ref()?;
    let report = db::check_db_integrity(conn)?;
    if report.ok {
        log::info!(
            "Veritabanı bütünlük kontrolü başarılı: v{}, {} cihaz, {} olay, journal={}",
            report.schema_version,
            report.phone_count,
            report.event_count,
            report.journal_mode
        );
    } else {
        log::error!(
            "Veritabanı bütünlük hatası: {}, fk_errors={}",
            report.integrity_message,
            report.foreign_key_errors
        );
    }
    Ok(report)
}

#[tauri::command]
pub fn get_system_status(
    db_state: State<'_, DbState>,
    log_state: State<'_, LogDirState>,
) -> Result<SystemStatus, AppError> {
    let manager = db_state
        .0
        .lock()
        .map_err(|_| lock_db_failed("get_system_status"))?;
    let backups = backup::list_backups(&manager.backup_dir).unwrap_or_default();
    let last_backup_at = backups.first().map(|b| b.created_at.clone());

    Ok(SystemStatus {
        db_status: manager.db_status_label().to_string(),
        app_version: APP_VERSION.to_string(),
        schema_version: manager.schema_version(),
        expected_schema_version: CURRENT_SCHEMA_VERSION,
        recovered_from_interrupted_update: manager.recovered_from_interrupted_update,
        last_backup_at,
        backup_count: backups.len(),
        backup_dir: manager.backup_dir.to_string_lossy().into_owned(),
        export_dir: manager.export_dir.to_string_lossy().into_owned(),
        log_dir: log_state.0.to_string_lossy().into_owned(),
        startup_error: manager.startup_error.clone(),
    })
}

#[tauri::command]
pub fn list_backups(state: State<'_, DbState>) -> Result<Vec<BackupInfo>, AppError> {
    let manager = state.0.lock().map_err(|_| lock_db_failed("list_backups"))?;
    backup::list_backups(&manager.backup_dir)
}

#[tauri::command]
pub fn create_backup_now(state: State<'_, DbState>) -> Result<BackupInfo, AppError> {
    let manager = state
        .0
        .lock()
        .map_err(|_| lock_db_failed("create_backup_now"))?;
    let conn = manager.conn_ref()?;
    backup::create_backup(conn, &manager.backup_dir, "manual", None)
}

#[tauri::command]
pub fn restore_backup(
    state: State<'_, DbState>,
    file_name: String,
) -> Result<DbIntegrityReport, AppError> {
    let mut manager = state
        .0
        .lock()
        .map_err(|_| lock_db_failed("restore_backup"))?;
    manager.restore_from_backup(&file_name)
}

#[tauri::command]
pub fn open_backup_dir(
    app: tauri::AppHandle,
    state: State<'_, DbState>,
) -> Result<(), AppError> {
    let dir = {
        let manager = state
            .0
            .lock()
            .map_err(|_| lock_db_failed("open_backup_dir"))?;
        manager.backup_dir.clone()
    };
    fs::create_dir_all(&dir)
        .map_err(|e| AppError::from_io("Yedek klasörü oluşturulamadı", e))?;
    let path_str = dir.to_string_lossy().into_owned();
    app.opener()
        .open_path(&path_str, None::<&str>)
        .map_err(|e| AppError::io("OPEN_DIR_FAILED", format!("Yedek klasörü açılamadı: {e}"), None))?;
    log::info!("Yedek klasörü açıldı: {path_str}");
    Ok(())
}

#[tauri::command]
pub fn export_phones_csv(state: State<'_, DbState>) -> Result<ExportResult, AppError> {
    let manager = state
        .0
        .lock()
        .map_err(|_| lock_db_failed("export_phones_csv"))?;
    let conn = manager.conn_ref()?;
    let phones = db::list_phones(conn)?;
    let ts = backup::local_timestamp_str(conn)?;
    let target = manager
        .export_dir
        .join(format!("cepcenter_stok_{ts}.csv"));
    let result = export::export_phones_csv(&phones, &target)?;
    log::info!(
        "CSV dışa aktarıldı: {} ({} kayıt)",
        result.file_name,
        result.row_count
    );
    Ok(result)
}

#[tauri::command]
pub fn export_phones_xlsx(state: State<'_, DbState>) -> Result<ExportResult, AppError> {
    let manager = state
        .0
        .lock()
        .map_err(|_| lock_db_failed("export_phones_xlsx"))?;
    let conn = manager.conn_ref()?;
    let phones = db::list_phones(conn)?;
    let history = db::list_monthly_history(conn)?;
    let ts = backup::local_timestamp_str(conn)?;
    let target = manager
        .export_dir
        .join(format!("cepcenter_stok_{ts}.xlsx"));
    let result = export::export_phones_xlsx(&phones, &history, &target)?;
    log::info!(
        "Excel (.xlsx) dışa aktarıldı: {} ({} kayıt)",
        result.file_name,
        result.row_count
    );
    Ok(result)
}

#[tauri::command]
pub fn open_export_dir(
    app: tauri::AppHandle,
    state: State<'_, DbState>,
) -> Result<(), AppError> {
    let dir = {
        let manager = state
            .0
            .lock()
            .map_err(|_| lock_db_failed("open_export_dir"))?;
        manager.export_dir.clone()
    };
    fs::create_dir_all(&dir)
        .map_err(|e| AppError::from_io("Dışa aktarma klasörü oluşturulamadı", e))?;
    let path_str = dir.to_string_lossy().into_owned();
    app.opener()
        .open_path(&path_str, None::<&str>)
        .map_err(|e| {
            AppError::io(
                "OPEN_DIR_FAILED",
                format!("Dışa aktarma klasörü açılamadı: {e}"),
                None,
            )
        })?;
    log::info!("Dışa aktarma klasörü açıldı: {path_str}");
    Ok(())
}

#[tauri::command]
pub fn seed_stress_phones(
    state: State<'_, DbState>,
    count: usize,
) -> Result<StressSeedResult, AppError> {
    let mut manager = state
        .0
        .lock()
        .map_err(|_| lock_db_failed("seed_stress_phones"))?;
    let conn = manager.conn_mut()?;
    let result = db::seed_stress_phones(conn, count)?;
    manager.dirty = true;
    log::info!(
        "Stres testi verisi eklendi: {} cihaz ({} stok, {} satıldı, {} ms)",
        result.inserted_count,
        result.stock_count,
        result.sold_count,
        result.elapsed_ms
    );
    Ok(result)
}

#[tauri::command]
pub fn clear_stress_phones(state: State<'_, DbState>) -> Result<usize, AppError> {
    let mut manager = state
        .0
        .lock()
        .map_err(|_| lock_db_failed("clear_stress_phones"))?;
    let conn = manager.conn_mut()?;
    let deleted = db::clear_stress_phones(conn)?;
    if deleted > 0 {
        manager.dirty = true;
    }
    log::info!("Stres testi verileri temizlendi: {} kayıt silindi", deleted);
    Ok(deleted)
}
