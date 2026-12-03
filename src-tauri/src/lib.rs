mod backup;
mod commands;
mod db;
mod error;
mod export;
mod models;

use std::fs;
use std::sync::Mutex;
use log::LevelFilter;
use tauri::{Manager, RunEvent};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

use commands::LogDirState;
use db::{DbManager, DbState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Uygulama veri dizini çözümlenemedi: {e}"))?;
            let log_dir = app_data_dir.join(".log");
            fs::create_dir_all(&log_dir)
                .map_err(|e| format!("Log klasörü oluşturulamadı: {e}"))?;

            let log_level = if cfg!(debug_assertions) {
                LevelFilter::Debug
            } else {
                LevelFilter::Info
            };

            app.handle().plugin(
                tauri_plugin_log::Builder::new()
                    .level(log_level)
                    .timezone_strategy(TimezoneStrategy::UseLocal)
                    .max_file_size(2_000_000)
                    .rotation_strategy(RotationStrategy::KeepSome(5))
                    .targets([
                        Target::new(TargetKind::Stdout),
                        Target::new(TargetKind::Folder {
                            path: log_dir.clone(),
                            file_name: Some("cepcenter".to_string()),
                        }),
                    ])
                    .build(),
            )?;

            app.manage(LogDirState(log_dir.clone()));

            let manager = DbManager::open(app_data_dir.clone());
            log::info!(
                "CepCenter başlatıldı. Veri: {}, Log: {}, DB Durumu: {}",
                app_data_dir.display(),
                log_dir.display(),
                manager.db_status_label()
            );
            app.manage(DbState(Mutex::new(manager)));

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_phones,
            commands::create_phone,
            commands::update_phone,
            commands::sell_phone,
            commands::cancel_sale,
            commands::delete_phone,
            commands::get_monthly_summary,
            commands::list_monthly_history,
            commands::get_log_dir,
            commands::open_log_dir,
            commands::check_db_integrity,
            commands::get_system_status,
            commands::list_backups,
            commands::create_backup_now,
            commands::restore_backup,
            commands::open_backup_dir,
            commands::export_phones_csv,
            commands::export_phones_xlsx,
            commands::open_export_dir,
            commands::seed_stress_phones,
            commands::clear_stress_phones,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(db_state) = app_handle.try_state::<DbState>() {
                if let Ok(mut manager) = db_state.0.lock() {
                    manager.shutdown_cleanup();
                }
            }
        }
    });
}
