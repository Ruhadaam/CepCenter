use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::backup;
use crate::error::{AppError, ErrorCategory};
use crate::models::{
    CreatePhoneInput, DbIntegrityReport, MonthlyHistoryRow, MonthlySummary, Phone, SellPhoneInput,
    StressSeedResult, UpdatePhoneInput,
};

pub const CURRENT_SCHEMA_VERSION: i32 = 3;
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const DB_FILENAME: &str = "cepcenter_stok.db";
const MIGRATION_MARKER_FILENAME: &str = ".migration_in_progress";

pub struct DbState(pub Mutex<DbManager>);

pub struct DbManager {
    pub app_data_dir: PathBuf,
    pub db_path: PathBuf,
    pub backup_dir: PathBuf,
    pub export_dir: PathBuf,
    pub conn: Option<Connection>,
    pub startup_error: Option<AppError>,
    pub recovered_from_interrupted_update: bool,
    pub dirty: bool,
}

impl DbManager {
    pub fn open(app_data_dir: PathBuf) -> Self {
        let db_path = app_data_dir.join(DB_FILENAME);
        let backup_dir = app_data_dir.join("backups");
        let export_dir = app_data_dir.join("exports");

        match init_db_at(&app_data_dir) {
            Ok((conn, recovered)) => {
                if let Err(err) = backup::ensure_daily_backup(&conn, &backup_dir) {
                    log::warn!("Günlük otomatik yedekleme başarısız: {err}");
                }
                Self {
                    app_data_dir,
                    db_path,
                    backup_dir,
                    export_dir,
                    conn: Some(conn),
                    startup_error: None,
                    recovered_from_interrupted_update: recovered,
                    dirty: false,
                }
            }
            Err(err) => {
                log::error!("Veritabanı güvenli açılış kontrolünde durduruldu: {err}");
                Self {
                    app_data_dir,
                    db_path,
                    backup_dir,
                    export_dir,
                    conn: None,
                    startup_error: Some(err),
                    recovered_from_interrupted_update: false,
                    dirty: false,
                }
            }
        }
    }

    pub fn conn_ref(&self) -> Result<&Connection, AppError> {
        if let Some(ref conn) = self.conn {
            Ok(conn)
        } else {
            Err(self.startup_error.clone().unwrap_or_else(|| {
                AppError::database("DB_UNAVAILABLE", "Veritabanı bağlantısı aktif değil", None)
            }))
        }
    }

    pub fn conn_mut(&mut self) -> Result<&mut Connection, AppError> {
        if let Some(ref mut conn) = self.conn {
            Ok(conn)
        } else {
            Err(self.startup_error.clone().unwrap_or_else(|| {
                AppError::database("DB_UNAVAILABLE", "Veritabanı bağlantısı aktif değil", None)
            }))
        }
    }

    pub fn db_status_label(&self) -> &'static str {
        match &self.startup_error {
            None if self.conn.is_some() => "HEALTHY",
            Some(err) if err.category == ErrorCategory::Migration => "MIGRATION_BLOCKED",
            _ => "CORRUPTED",
        }
    }

    pub fn schema_version(&self) -> i32 {
        match &self.conn {
            Some(conn) => get_user_version(conn).unwrap_or(0),
            None => 0,
        }
    }

    pub fn restore_from_backup(&mut self, file_name: &str) -> Result<DbIntegrityReport, AppError> {
        backup::validate_backup_filename(file_name)?;
        let backup_path = self.backup_dir.join(file_name);
        backup::verify_backup_file(&backup_path, CURRENT_SCHEMA_VERSION)?;

        if let Some(ref conn) = self.conn {
            backup::create_pre_restore_backup(conn, &self.backup_dir)?;
        }

        // Release all open SQLite handles before replacing the database file.
        let old_conn = self.conn.take();
        drop(old_conn);

        let restore_tmp = self.app_data_dir.join(".restore_tmp.db");
        if restore_tmp.exists() {
            let _ = fs::remove_file(&restore_tmp);
        }
        if let Err(err) = fs::copy(&backup_path, &restore_tmp) {
            let _ = fs::remove_file(&restore_tmp);
            return Err(AppError::from_io("Yedek kopyalanamadı", err));
        }

        for suffix in ["-wal", "-shm"] {
            let sidecar = self.app_data_dir.join(format!("{DB_FILENAME}{suffix}"));
            if sidecar.exists() {
                let _ = fs::remove_file(&sidecar);
            }
        }

        if let Err(err) = fs::rename(&restore_tmp, &self.db_path) {
            let _ = fs::remove_file(&restore_tmp);
            return Err(AppError::from_io("Veritabanı geri yüklenemedi", err));
        }

        let marker = self.app_data_dir.join(MIGRATION_MARKER_FILENAME);
        if marker.exists() {
            let _ = fs::remove_file(&marker);
        }

        let (new_conn, _) = init_db_at(&self.app_data_dir)?;
        let report = check_db_integrity(&new_conn)?;
        self.conn = Some(new_conn);
        self.startup_error = None;
        self.recovered_from_interrupted_update = false;
        self.dirty = false;
        log::info!("Veritabanı yedekten geri yüklendi: {file_name}");
        Ok(report)
    }

    pub fn shutdown_cleanup(&mut self) {
        if let Some(ref conn) = self.conn {
            if self.dirty {
                if let Err(err) = backup::create_backup(conn, &self.backup_dir, "shutdown", None) {
                    log::warn!("Kapanış yedeği alınamadı: {err}");
                }
            }
            if let Err(err) = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);") {
                log::warn!("Kapanış WAL checkpoint hatası: {err}");
            }
        }
    }
}

pub fn with_immediate_tx<T, F>(conn: &mut Connection, f: F) -> Result<T, AppError>
where
    F: FnOnce(&Transaction<'_>) -> Result<T, AppError>,
{
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| AppError::from_rusqlite("İşlem (transaction) başlatılamadı", e))?;
    let result = f(&tx)?;
    tx.commit()
        .map_err(|e| AppError::from_rusqlite("İşlem onaylanamadı (commit)", e))?;
    Ok(result)
}

pub fn get_user_version(conn: &Connection) -> Result<i32, AppError> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| AppError::from_rusqlite("Şema sürümü okunamadı", e))
}

struct Migration {
    version: i32,
    name: &'static str,
    up: fn(&Transaction<'_>) -> Result<(), AppError>,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_core_schema",
        up: migrate_v1_initial_core_schema,
    },
    Migration {
        version: 2,
        name: "customer_tc_and_split_names",
        up: migrate_v2_customer_tc_and_split_names,
    },
    Migration {
        version: 3,
        name: "integrity_triggers_and_meta",
        up: migrate_v3_integrity_triggers_and_meta,
    },
];

fn migrate_v1_initial_core_schema(tx: &Transaction<'_>) -> Result<(), AppError> {
    tx.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS app_meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            app_version TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );

        CREATE TABLE IF NOT EXISTS phones (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            imei TEXT NOT NULL CHECK(length(trim(imei)) >= 5),
            brand TEXT NOT NULL,
            model TEXT NOT NULL,
            storage_gb TEXT NOT NULL,
            color TEXT NOT NULL,
            condition TEXT NOT NULL DEFAULT 'İkinci El',
            purchase_price REAL NOT NULL DEFAULT 0.0 CHECK(purchase_price >= 0.0),
            purchased_at TEXT NOT NULL,
            purchased_from TEXT NOT NULL DEFAULT '',
            purchased_from_first_name TEXT NOT NULL DEFAULT '',
            purchased_from_last_name TEXT NOT NULL DEFAULT '',
            purchased_from_tc TEXT NOT NULL DEFAULT '',
            notes TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'IN_STOCK' CHECK(status IN ('IN_STOCK', 'SOLD')),
            sale_price REAL CHECK(sale_price IS NULL OR sale_price >= 0.0),
            sold_at TEXT,
            sold_to TEXT NOT NULL DEFAULT '',
            sold_to_first_name TEXT NOT NULL DEFAULT '',
            sold_to_last_name TEXT NOT NULL DEFAULT '',
            sold_to_tc TEXT NOT NULL DEFAULT '',
            sale_note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
            CHECK(
                (status = 'IN_STOCK' AND sale_price IS NULL AND sold_at IS NULL)
                OR (status = 'SOLD' AND sale_price IS NOT NULL AND sold_at IS NOT NULL)
            )
        );

        CREATE UNIQUE INDEX IF NOT EXISTS idx_phones_imei_in_stock
            ON phones(imei) WHERE status = 'IN_STOCK';
        CREATE INDEX IF NOT EXISTS idx_phones_status ON phones(status);
        CREATE INDEX IF NOT EXISTS idx_phones_purchased_at ON phones(purchased_at);
        CREATE INDEX IF NOT EXISTS idx_phones_sold_at ON phones(sold_at);

        CREATE TABLE IF NOT EXISTS phone_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            phone_id INTEGER REFERENCES phones(id) ON DELETE SET NULL,
            imei TEXT NOT NULL,
            action TEXT NOT NULL CHECK(action IN ('CREATED', 'UPDATED', 'SOLD', 'SALE_CANCELLED', 'DELETED')),
            amount REAL,
            details TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
        );
        CREATE INDEX IF NOT EXISTS idx_phone_events_phone_id ON phone_events(phone_id);
        CREATE INDEX IF NOT EXISTS idx_phone_events_created_at ON phone_events(created_at DESC);
        ",
    )
    .map_err(|e| AppError::from_rusqlite("v1 şeması oluşturulamadı", e))
}

fn migrate_v2_customer_tc_and_split_names(tx: &Transaction<'_>) -> Result<(), AppError> {
    let columns: Vec<String> = {
        let mut stmt = tx
            .prepare("PRAGMA table_info(phones)")
            .map_err(|e| AppError::from_rusqlite("Tablo sütunları okunamadı", e))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|e| AppError::from_rusqlite("Sütun bilgisi alınamadı", e))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::from_rusqlite("Sütun adı okunamadı", e))?;
        rows
    };

    let needed = [
        ("purchased_from_tc", "TEXT NOT NULL DEFAULT ''"),
        ("sold_to_tc", "TEXT NOT NULL DEFAULT ''"),
        ("purchased_from_first_name", "TEXT NOT NULL DEFAULT ''"),
        ("purchased_from_last_name", "TEXT NOT NULL DEFAULT ''"),
        ("sold_to_first_name", "TEXT NOT NULL DEFAULT ''"),
        ("sold_to_last_name", "TEXT NOT NULL DEFAULT ''"),
    ];

    for (col, def) in needed {
        if !columns.iter().any(|c| c == col) {
            tx.execute(&format!("ALTER TABLE phones ADD COLUMN {col} {def}"), [])
                .map_err(|e| AppError::from_rusqlite(&format!("{col} sütunu eklenemedi"), e))?;
        }
    }

    let rows: Vec<(i64, String, String, String, String, String, String)> = {
        let mut legacy_stmt = tx
            .prepare(
                "SELECT id, purchased_from, purchased_from_first_name, purchased_from_last_name,
                        sold_to, sold_to_first_name, sold_to_last_name
                 FROM phones
                 WHERE (purchased_from != '' AND purchased_from_first_name = '' AND purchased_from_last_name = '')
                    OR (sold_to != '' AND sold_to_first_name = '' AND sold_to_last_name = '')",
            )
            .map_err(|e| AppError::from_rusqlite("Eski isimler okunamadı", e))?;

        let mapped = legacy_stmt
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            })
            .map_err(|e| AppError::from_rusqlite("Eski isim satırları alınamadı", e))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::from_rusqlite("Eski isim satırı okunamadı", e))?;
        mapped
    };

    for (id, p_full, p_first, p_last, s_full, s_first, s_last) in rows {
        let (new_pf, new_pl) =
            if !p_full.trim().is_empty() && p_first.is_empty() && p_last.is_empty() {
                split_full_name(&p_full)
            } else {
                (p_first, p_last)
            };
        let (new_sf, new_sl) =
            if !s_full.trim().is_empty() && s_first.is_empty() && s_last.is_empty() {
                split_full_name(&s_full)
            } else {
                (s_first, s_last)
            };
        tx.execute(
            "UPDATE phones
             SET purchased_from_first_name = ?1,
                 purchased_from_last_name = ?2,
                 sold_to_first_name = ?3,
                 sold_to_last_name = ?4
             WHERE id = ?5",
            params![new_pf, new_pl, new_sf, new_sl, id],
        )
        .map_err(|e| AppError::from_rusqlite("İsim ayrıştırma güncellenemedi", e))?;
    }

    Ok(())
}

fn migrate_v3_integrity_triggers_and_meta(tx: &Transaction<'_>) -> Result<(), AppError> {
    tx.execute_batch(
        "
        CREATE TRIGGER IF NOT EXISTS trg_phones_integrity_insert
        BEFORE INSERT ON phones
        FOR EACH ROW
        BEGIN
            SELECT CASE
                WHEN length(trim(NEW.imei)) < 5
                    THEN RAISE(ABORT, 'Geçersiz IMEI')
                WHEN NEW.purchase_price < 0
                    THEN RAISE(ABORT, 'Alış fiyatı negatif olamaz')
                WHEN NEW.status = 'SOLD' AND (NEW.sale_price IS NULL OR NEW.sale_price < 0 OR NEW.sold_at IS NULL OR trim(NEW.sold_at) = '')
                    THEN RAISE(ABORT, 'Satılan cihazda satış fiyatı ve tarihi zorunludur')
                WHEN NEW.status = 'IN_STOCK' AND (NEW.sale_price IS NOT NULL OR NEW.sold_at IS NOT NULL)
                    THEN RAISE(ABORT, 'Stoktaki cihazda satış bilgisi bulunamaz')
                WHEN (NEW.purchased_from_tc != '' AND length(NEW.purchased_from_tc) != 11)
                  OR (NEW.sold_to_tc != '' AND length(NEW.sold_to_tc) != 11)
                    THEN RAISE(ABORT, 'TC kimlik no 11 haneli olmalıdır')
            END;
        END;

        CREATE TRIGGER IF NOT EXISTS trg_phones_integrity_update
        BEFORE UPDATE ON phones
        FOR EACH ROW
        BEGIN
            SELECT CASE
                WHEN length(trim(NEW.imei)) < 5
                    THEN RAISE(ABORT, 'Geçersiz IMEI')
                WHEN NEW.purchase_price < 0
                    THEN RAISE(ABORT, 'Alış fiyatı negatif olamaz')
                WHEN NEW.status = 'SOLD' AND (NEW.sale_price IS NULL OR NEW.sale_price < 0 OR NEW.sold_at IS NULL OR trim(NEW.sold_at) = '')
                    THEN RAISE(ABORT, 'Satılan cihazda satış fiyatı ve tarihi zorunludur')
                WHEN NEW.status = 'IN_STOCK' AND (NEW.sale_price IS NOT NULL OR NEW.sold_at IS NOT NULL)
                    THEN RAISE(ABORT, 'Stoktaki cihazda satış bilgisi bulunamaz')
                WHEN (NEW.purchased_from_tc != '' AND length(NEW.purchased_from_tc) != 11)
                  OR (NEW.sold_to_tc != '' AND length(NEW.sold_to_tc) != 11)
                    THEN RAISE(ABORT, 'TC kimlik no 11 haneli olmalıdır')
            END;
        END;

        INSERT OR IGNORE INTO app_meta (key, value)
        VALUES ('schema_initialized_at', datetime('now', 'localtime'));
        ",
    )
    .map_err(|e| AppError::from_rusqlite("Veri bütünlüğü tetikleyicileri oluşturulamadı", e))
}

fn apply_migrations_list(conn: &mut Connection, migrations: &[Migration]) -> Result<(), AppError> {
    let mut current_version = get_user_version(conn)?;

    let max_defined = migrations.last().map(|m| m.version).unwrap_or(0);
    if current_version > max_defined {
        return Err(AppError::migration(
            "SCHEMA_TOO_NEW",
            format!(
                "Veritabanı daha yeni bir uygulama sürümüyle oluşturulmuş (v{current_version} > v{max_defined}). Veri kaybını önlemek için lütfen uygulamayı güncelleyin."
            ),
            None,
        ));
    }

    for migration in migrations {
        if migration.version <= current_version {
            continue;
        }
        with_immediate_tx(conn, |tx| {
            (migration.up)(tx)?;
            tx.execute(
                "INSERT OR REPLACE INTO schema_migrations (version, name, app_version)
                 VALUES (?1, ?2, ?3)",
                params![migration.version, migration.name, APP_VERSION],
            )
            .map_err(|e| AppError::from_rusqlite("Migrasyon geçmişi kaydedilemedi", e))?;
            tx.pragma_update(None, "user_version", migration.version)
                .map_err(|e| AppError::from_rusqlite("Şema sürümü güncellenemedi", e))?;
            Ok(())
        })?;
        log::info!(
            "Veritabanı migrasyonu uygulandı: v{} -> v{} ({})",
            current_version,
            migration.version,
            migration.name
        );
        current_version = migration.version;
    }

    Ok(())
}

fn verify_existing_db_before_writes(conn: &Connection) -> Result<(), AppError> {
    let integrity_rows: Vec<String> = {
        let mut stmt = conn
            .prepare("PRAGMA integrity_check")
            .map_err(|e| AppError::from_rusqlite("Açılış bütünlük kontrolü başlatılamadı", e))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| AppError::from_rusqlite("Açılış bütünlük kontrolü okunamadı", e))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::from_rusqlite("Açılış bütünlük sonucu alınamadı", e))?;
        rows
    };

    let integrity_message = integrity_rows.join("; ");
    if !integrity_message.eq_ignore_ascii_case("ok") {
        return Err(AppError::corruption(
            "DB_CORRUPTED",
            "Veritabanı açılış bütünlük kontrolünden geçemedi. Veri güvenliği için üzerine yazılmadı.",
            Some(integrity_message),
        ));
    }

    let fk_errors: i64 = {
        let mut stmt = conn
            .prepare("PRAGMA foreign_key_check")
            .map_err(|e| AppError::from_rusqlite("İlişki kontrolü başlatılamadı", e))?;
        let count = stmt
            .query_map([], |_| Ok(()))
            .map_err(|e| AppError::from_rusqlite("İlişki kontrolü okunamadı", e))?
            .count();
        count as i64
    };
    if fk_errors > 0 {
        return Err(AppError::corruption(
            "DB_FOREIGN_KEY_ERROR",
            "Veritabanında ilişki tutarsızlığı tespit edildi. Üzerine yazılmadı.",
            Some(format!("fk_errors={fk_errors}")),
        ));
    }

    Ok(())
}

pub fn init_db_at(app_data_dir: &Path) -> Result<(Connection, bool), AppError> {
    fs::create_dir_all(app_data_dir)
        .map_err(|e| AppError::from_io("Uygulama veri klasörü oluşturulamadı", e))?;

    let db_path = app_data_dir.join(DB_FILENAME);
    let backup_dir = app_data_dir.join("backups");
    let marker_path = app_data_dir.join(MIGRATION_MARKER_FILENAME);

    let recovered_from_interrupted_update = marker_path.exists();
    if recovered_from_interrupted_update {
        log::warn!(
            "Önceki güncelleme veya migrasyon işleminin yarıda kaldığı tespit edildi; veritabanı bütünlüğü doğrulanıyor."
        );
    }

    let existing_nonempty_db = db_path.exists()
        && fs::metadata(&db_path)
            .map_err(|e| AppError::from_io("Veritabanı dosyası okunamadı", e))?
            .len()
            > 0;

    let mut conn =
        Connection::open(&db_path).map_err(|e| AppError::from_rusqlite("Veritabanı açılamadı", e))?;

    conn.execute_batch("PRAGMA busy_timeout = 5000; PRAGMA foreign_keys = ON;")
        .map_err(|e| AppError::from_rusqlite("Veritabanı başlangıç ayarları uygulanamadı", e))?;

    let mut wrote_migration_marker = false;
    if existing_nonempty_db {
        // Check corruption and WAL recovery BEFORE any schema/DDL writes.
        verify_existing_db_before_writes(&conn)?;

        let current_version = get_user_version(&conn)?;
        if current_version > CURRENT_SCHEMA_VERSION {
            return Err(AppError::migration(
                "SCHEMA_TOO_NEW",
                format!(
                    "Veritabanı daha yeni bir uygulama sürümüne ait (şema v{current_version} > v{CURRENT_SCHEMA_VERSION}). Verileriniz korundu; lütfen güncel CepCenter sürümünü kullanın."
                ),
                None,
            ));
        }

        if current_version < CURRENT_SCHEMA_VERSION {
            backup::create_pre_migration_backup(
                &conn,
                &backup_dir,
                current_version,
                CURRENT_SCHEMA_VERSION,
            )?;
            fs::write(
                &marker_path,
                format!("from=v{current_version};to=v{CURRENT_SCHEMA_VERSION};app={APP_VERSION}"),
            )
            .map_err(|e| AppError::from_io("Migrasyon kilidi yazılamadı", e))?;
            wrote_migration_marker = true;
        }
    }

    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = FULL;
        PRAGMA temp_store = MEMORY;
        ",
    )
    .map_err(|e| AppError::from_rusqlite("WAL ve dayanıklılık ayarları uygulanamadı", e))?;

    apply_migrations_list(&mut conn, MIGRATIONS)?;

    with_immediate_tx(&mut conn, |tx| {
        tx.execute(
            "INSERT OR REPLACE INTO app_meta (key, value) VALUES ('last_app_version', ?1)",
            params![APP_VERSION],
        )
        .map_err(|e| AppError::from_rusqlite("Uygulama sürümü kaydedilemedi", e))?;
        Ok(())
    })?;

    if (wrote_migration_marker || recovered_from_interrupted_update) && marker_path.exists() {
        let _ = fs::remove_file(&marker_path);
    }

    let report = check_db_integrity(&conn)?;
    if !report.ok {
        return Err(AppError::corruption(
            "DB_INTEGRITY_FAILED",
            "Veritabanı bütünlük kontrolü başarısız",
            Some(format!(
                "{} (fk_errors={})",
                report.integrity_message, report.foreign_key_errors
            )),
        ));
    }

    log::info!(
        "Veritabanı hazır: v{}, {} cihaz, {} işlem, journal={}",
        report.schema_version,
        report.phone_count,
        report.event_count,
        report.journal_mode
    );

    Ok((conn, recovered_from_interrupted_update))
}

#[cfg(test)]
pub fn initialize_schema(conn: &mut Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = FULL;
        PRAGMA busy_timeout = 5000;
        PRAGMA temp_store = MEMORY;
        ",
    )
    .map_err(|e| AppError::from_rusqlite("Veritabanı ayarları uygulanamadı", e))?;

    apply_migrations_list(conn, MIGRATIONS)?;
    Ok(())
}

fn split_full_name(full_name: &str) -> (String, String) {
    let parts: Vec<&str> = full_name.split_whitespace().collect();
    match parts.len() {
        0 => (String::new(), String::new()),
        1 => (parts[0].to_string(), String::new()),
        n => (parts[..n - 1].join(" "), parts[n - 1].to_string()),
    }
}

fn combine_name(first: &str, last: &str) -> String {
    match (first.trim(), last.trim()) {
        ("", "") => String::new(),
        (f, "") => f.to_string(),
        ("", l) => l.to_string(),
        (f, l) => format!("{f} {l}"),
    }
}

fn is_leap_year(year: u32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn validate_date_or_datetime(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    let bytes = trimmed.as_bytes();
    let has_time = match bytes.len() {
        10 => false,
        16 => true,
        _ => {
            return Err(AppError::validation(
                "INVALID_DATE",
                "Tarih formatı YYYY-AA-GG veya YYYY-AA-GG SS:DD olmalıdır",
            ))
        }
    };

    if bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(AppError::validation(
            "INVALID_DATE",
            "Tarih formatı YYYY-AA-GG olmalıdır",
        ));
    }
    let date_digits = [0, 1, 2, 3, 5, 6, 8, 9]
        .iter()
        .all(|&idx| bytes[idx].is_ascii_digit());
    if !date_digits {
        return Err(AppError::validation(
            "INVALID_DATE",
            "Tarih geçersiz karakter içeriyor",
        ));
    }

    let year: u32 = trimmed[0..4]
        .parse()
        .map_err(|_| AppError::validation("INVALID_DATE", "Geçersiz yıl bilgisi"))?;
    let month: u32 = trimmed[5..7]
        .parse()
        .map_err(|_| AppError::validation("INVALID_DATE", "Geçersiz ay bilgisi"))?;
    let day: u32 = trimmed[8..10]
        .parse()
        .map_err(|_| AppError::validation("INVALID_DATE", "Geçersiz gün bilgisi"))?;
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return Err(AppError::validation(
            "INVALID_DATE",
            "Tarih geçerli bir takvim günü olmalıdır",
        ));
    }

    if !has_time {
        return Ok(trimmed.to_string());
    }

    if (bytes[10] != b' ' && bytes[10] != b'T') || bytes[13] != b':' {
        return Err(AppError::validation(
            "INVALID_TIME",
            "Saat formatı SS:DD olmalıdır",
        ));
    }
    let time_digits = [11, 12, 14, 15]
        .iter()
        .all(|&idx| bytes[idx].is_ascii_digit());
    if !time_digits {
        return Err(AppError::validation(
            "INVALID_TIME",
            "Saat geçersiz karakter içeriyor",
        ));
    }

    let hour: u32 = trimmed[11..13]
        .parse()
        .map_err(|_| AppError::validation("INVALID_TIME", "Geçersiz saat bilgisi"))?;
    let minute: u32 = trimmed[14..16]
        .parse()
        .map_err(|_| AppError::validation("INVALID_TIME", "Geçersiz dakika bilgisi"))?;
    if hour > 23 || minute > 59 {
        return Err(AppError::validation(
            "INVALID_TIME",
            "Saat 00:00 ile 23:59 arasında olmalıdır",
        ));
    }

    Ok(format!(
        "{} {}:{}",
        &trimmed[0..10],
        &trimmed[11..13],
        &trimmed[14..16]
    ))
}

fn validate_month_yyyy_mm(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 7 || bytes[4] != b'-' {
        return Err(AppError::validation(
            "INVALID_MONTH",
            "Ay formatı YYYY-AA olmalıdır",
        ));
    }
    let valid_digits = bytes
        .iter()
        .enumerate()
        .all(|(idx, b)| if idx == 4 { true } else { b.is_ascii_digit() });
    if !valid_digits {
        return Err(AppError::validation(
            "INVALID_MONTH",
            "Ay formatı geçersiz karakter içeriyor",
        ));
    }
    let month: u32 = trimmed[5..7]
        .parse()
        .map_err(|_| AppError::validation("INVALID_MONTH", "Geçersiz ay bilgisi"))?;
    if !(1..=12).contains(&month) {
        return Err(AppError::validation(
            "INVALID_MONTH",
            "Ay 01 ile 12 arasında olmalıdır",
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_tc_optional(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() != 11 || !bytes.iter().all(|b| b.is_ascii_digit()) || bytes[0] == b'0' {
        return Err(AppError::validation(
            "INVALID_TC",
            "TC kimlik no 11 haneli rakam olmalıdır",
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_phone_input(input: &CreatePhoneInput) -> Result<CreatePhoneInput, AppError> {
    let imei = input.imei.trim().to_string();
    let brand = input.brand.trim().to_string();
    let model = input.model.trim().to_string();
    let storage_gb = input.storage_gb.trim().to_string();
    let color = input.color.trim().to_string();
    let condition = if input.condition.trim().is_empty() {
        "İkinci El".to_string()
    } else {
        input.condition.trim().to_string()
    };
    let purchased_at = validate_date_or_datetime(&input.purchased_at)?;
    let purchased_from_first_name = input.purchased_from_first_name.trim().to_string();
    let purchased_from_last_name = input.purchased_from_last_name.trim().to_string();
    let purchased_from_tc = validate_tc_optional(&input.purchased_from_tc)?;
    let notes = input.notes.trim().to_string();

    if imei.len() < 5 {
        return Err(AppError::validation(
            "INVALID_IMEI",
            "IMEI numarası en az 5 karakter olmalıdır",
        ));
    }
    if brand.is_empty() {
        return Err(AppError::validation("INVALID_BRAND", "Marka boş olamaz"));
    }
    if model.is_empty() {
        return Err(AppError::validation("INVALID_MODEL", "Model boş olamaz"));
    }
    if storage_gb.is_empty() {
        return Err(AppError::validation(
            "INVALID_STORAGE",
            "Depolama (GB) boş olamaz",
        ));
    }
    if color.is_empty() {
        return Err(AppError::validation("INVALID_COLOR", "Renk boş olamaz"));
    }
    if !input.purchase_price.is_finite() || input.purchase_price < 0.0 {
        return Err(AppError::validation(
            "INVALID_PURCHASE_PRICE",
            "Alış fiyatı geçerli ve sıfır veya büyük olmalıdır",
        ));
    }

    Ok(CreatePhoneInput {
        imei,
        brand,
        model,
        storage_gb,
        color,
        condition,
        purchase_price: input.purchase_price,
        purchased_at,
        purchased_from_first_name,
        purchased_from_last_name,
        purchased_from_tc,
        notes,
    })
}

fn map_phone_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Phone> {
    Ok(Phone {
        id: row.get(0)?,
        imei: row.get(1)?,
        brand: row.get(2)?,
        model: row.get(3)?,
        storage_gb: row.get(4)?,
        color: row.get(5)?,
        condition: row.get(6)?,
        purchase_price: row.get(7)?,
        purchased_at: row.get(8)?,
        purchased_from: row.get(9)?,
        purchased_from_first_name: row.get(10)?,
        purchased_from_last_name: row.get(11)?,
        purchased_from_tc: row.get(12)?,
        notes: row.get(13)?,
        status: row.get(14)?,
        sale_price: row.get(15)?,
        sold_at: row.get(16)?,
        sold_to: row.get(17)?,
        sold_to_first_name: row.get(18)?,
        sold_to_last_name: row.get(19)?,
        sold_to_tc: row.get(20)?,
        sale_note: row.get(21)?,
        created_at: row.get(22)?,
        updated_at: row.get(23)?,
    })
}

fn get_phone_by_id(conn: &Connection, id: i64) -> Result<Phone, AppError> {
    conn.query_row(
        "SELECT id, imei, brand, model, storage_gb, color, condition, purchase_price, purchased_at,
                purchased_from, purchased_from_first_name, purchased_from_last_name, purchased_from_tc,
                notes, status, sale_price, sold_at,
                sold_to, sold_to_first_name, sold_to_last_name, sold_to_tc,
                sale_note, created_at, updated_at
         FROM phones WHERE id = ?1",
        params![id],
        map_phone_row,
    )
    .optional()
    .map_err(|e| AppError::from_rusqlite("Telefon getirilemedi", e))?
    .ok_or_else(|| AppError::not_found("PHONE_NOT_FOUND", "Telefon kaydı bulunamadı"))
}

fn record_phone_event(
    tx: &Transaction<'_>,
    phone_id: Option<i64>,
    imei: &str,
    action: &str,
    amount: Option<f64>,
    details: &str,
) -> Result<(), AppError> {
    tx.execute(
        "INSERT INTO phone_events (phone_id, imei, action, amount, details)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![phone_id, imei, action, amount, details],
    )
    .map_err(|e| AppError::from_rusqlite("Denetim kaydı yazılamadı", e))?;
    Ok(())
}

pub fn check_db_integrity(conn: &Connection) -> Result<DbIntegrityReport, AppError> {
    let integrity_rows: Vec<String> = {
        let mut stmt = conn
            .prepare("PRAGMA integrity_check")
            .map_err(|e| AppError::from_rusqlite("Bütünlük kontrolü başlatılamadı", e))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| AppError::from_rusqlite("Bütünlük kontrolü okunamadı", e))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::from_rusqlite("Bütünlük sonucu alınamadı", e))?;
        rows
    };
    let integrity_message = integrity_rows.join("; ");

    let foreign_key_errors: i64 = {
        let mut stmt = conn
            .prepare("PRAGMA foreign_key_check")
            .map_err(|e| AppError::from_rusqlite("Yabancı anahtar kontrolü başlatılamadı", e))?;
        let count = stmt
            .query_map([], |_| Ok(()))
            .map_err(|e| AppError::from_rusqlite("Yabancı anahtar kontrolü okunamadı", e))?
            .count();
        count as i64
    };

    let phone_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM phones", [], |row| row.get(0))
        .map_err(|e| AppError::from_rusqlite("Telefon sayısı alınamadı", e))?;
    let event_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM phone_events", [], |row| row.get(0))
        .map_err(|e| AppError::from_rusqlite("Olay sayısı alınamadı", e))?;
    let journal_mode: String = conn
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap_or_else(|_| "unknown".to_string());
    let schema_version = get_user_version(conn)?;

    let ok = integrity_message.eq_ignore_ascii_case("ok") && foreign_key_errors == 0;

    Ok(DbIntegrityReport {
        ok,
        integrity_message,
        foreign_key_errors,
        phone_count,
        event_count,
        journal_mode,
        schema_version,
    })
}

pub fn list_phones(conn: &Connection) -> Result<Vec<Phone>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, imei, brand, model, storage_gb, color, condition, purchase_price, purchased_at,
                    purchased_from, purchased_from_first_name, purchased_from_last_name, purchased_from_tc,
                    notes, status, sale_price, sold_at,
                    sold_to, sold_to_first_name, sold_to_last_name, sold_to_tc,
                    sale_note, created_at, updated_at
             FROM phones
             ORDER BY CASE WHEN status = 'IN_STOCK' THEN 0 ELSE 1 END,
                      COALESCE(sold_at, purchased_at) DESC,
                      id DESC",
        )
        .map_err(|e| AppError::from_rusqlite("Telefon sorgusu hazırlanamadı", e))?;

    let rows = stmt
        .query_map([], map_phone_row)
        .map_err(|e| AppError::from_rusqlite("Telefonlar okunamadı", e))?;

    let mut phones = Vec::new();
    for row in rows {
        phones.push(row.map_err(|e| AppError::from_rusqlite("Telefon satırı okunamadı", e))?);
    }
    Ok(phones)
}

fn create_phone_in_tx(tx: &Transaction<'_>, input: CreatePhoneInput) -> Result<Phone, AppError> {
    let clean = validate_phone_input(&input)?;
    let purchased_from = combine_name(
        &clean.purchased_from_first_name,
        &clean.purchased_from_last_name,
    );

    tx.execute(
        "INSERT INTO phones (imei, brand, model, storage_gb, color, condition, purchase_price, purchased_at, purchased_from, purchased_from_first_name, purchased_from_last_name, purchased_from_tc, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            clean.imei,
            clean.brand,
            clean.model,
            clean.storage_gb,
            clean.color,
            clean.condition,
            clean.purchase_price,
            clean.purchased_at,
            purchased_from,
            clean.purchased_from_first_name,
            clean.purchased_from_last_name,
            clean.purchased_from_tc,
            clean.notes,
        ],
    )
    .map_err(|e| AppError::from_rusqlite("Telefon eklenemedi", e))?;

    let id = tx.last_insert_rowid();
    record_phone_event(
        tx,
        Some(id),
        &clean.imei,
        "CREATED",
        Some(clean.purchase_price),
        &format!("{} {} ({})", clean.brand, clean.model, clean.storage_gb),
    )?;
    get_phone_by_id(tx, id)
}

pub fn create_phone(conn: &mut Connection, input: CreatePhoneInput) -> Result<Phone, AppError> {
    with_immediate_tx(conn, |tx| create_phone_in_tx(tx, input))
}

pub fn update_phone(
    conn: &mut Connection,
    id: i64,
    input: UpdatePhoneInput,
) -> Result<Phone, AppError> {
    with_immediate_tx(conn, |tx| {
        let clean = validate_phone_input(&input)?;
        let purchased_from = combine_name(
            &clean.purchased_from_first_name,
            &clean.purchased_from_last_name,
        );

        let affected = tx
            .execute(
                "UPDATE phones
                 SET imei = ?1,
                     brand = ?2,
                     model = ?3,
                     storage_gb = ?4,
                     color = ?5,
                     condition = ?6,
                     purchase_price = ?7,
                     purchased_at = ?8,
                     purchased_from = ?9,
                     purchased_from_first_name = ?10,
                     purchased_from_last_name = ?11,
                     purchased_from_tc = ?12,
                     notes = ?13,
                     updated_at = datetime('now', 'localtime')
                 WHERE id = ?14",
                params![
                    clean.imei,
                    clean.brand,
                    clean.model,
                    clean.storage_gb,
                    clean.color,
                    clean.condition,
                    clean.purchase_price,
                    clean.purchased_at,
                    purchased_from,
                    clean.purchased_from_first_name,
                    clean.purchased_from_last_name,
                    clean.purchased_from_tc,
                    clean.notes,
                    id,
                ],
            )
            .map_err(|e| AppError::from_rusqlite("Telefon güncellenemedi", e))?;

        if affected == 0 {
            return Err(AppError::not_found(
                "PHONE_NOT_FOUND",
                "Güncellenecek telefon bulunamadı",
            ));
        }
        record_phone_event(
            tx,
            Some(id),
            &clean.imei,
            "UPDATED",
            Some(clean.purchase_price),
            &format!("{} {}", clean.brand, clean.model),
        )?;
        get_phone_by_id(tx, id)
    })
}

fn sell_phone_in_tx(
    tx: &Transaction<'_>,
    id: i64,
    input: SellPhoneInput,
) -> Result<Phone, AppError> {
    if !input.sale_price.is_finite() || input.sale_price < 0.0 {
        return Err(AppError::validation(
            "INVALID_SALE_PRICE",
            "Satış fiyatı geçerli ve sıfır veya büyük olmalıdır",
        ));
    }
    let sold_at = validate_date_or_datetime(&input.sold_at)?;
    let sold_to_first_name = input.sold_to_first_name.trim().to_string();
    let sold_to_last_name = input.sold_to_last_name.trim().to_string();
    let sold_to = combine_name(&sold_to_first_name, &sold_to_last_name);
    let sold_to_tc = validate_tc_optional(&input.sold_to_tc)?;
    let sale_note = input.sale_note.trim().to_string();

    let affected = tx
        .execute(
            "UPDATE phones
             SET status = 'SOLD',
                 sale_price = ?1,
                 sold_at = ?2,
                 sold_to = ?3,
                 sold_to_first_name = ?4,
                 sold_to_last_name = ?5,
                 sold_to_tc = ?6,
                 sale_note = ?7,
                 updated_at = datetime('now', 'localtime')
             WHERE id = ?8",
            params![
                input.sale_price,
                sold_at,
                sold_to,
                sold_to_first_name,
                sold_to_last_name,
                sold_to_tc,
                sale_note,
                id
            ],
        )
        .map_err(|e| AppError::from_rusqlite("Satış kaydedilemedi", e))?;

    if affected == 0 {
        return Err(AppError::not_found(
            "PHONE_NOT_FOUND",
            "Satılacak telefon bulunamadı",
        ));
    }
    let phone = get_phone_by_id(tx, id)?;
    record_phone_event(
        tx,
        Some(id),
        &phone.imei,
        "SOLD",
        Some(input.sale_price),
        &format!("{} {}", phone.brand, phone.model),
    )?;
    Ok(phone)
}

pub fn sell_phone(
    conn: &mut Connection,
    id: i64,
    input: SellPhoneInput,
) -> Result<Phone, AppError> {
    with_immediate_tx(conn, |tx| sell_phone_in_tx(tx, id, input))
}

pub fn cancel_sale(conn: &mut Connection, id: i64) -> Result<Phone, AppError> {
    with_immediate_tx(conn, |tx| {
        let existing = get_phone_by_id(tx, id)?;
        if existing.status == "IN_STOCK" {
            return Err(AppError::validation(
                "ALREADY_IN_STOCK",
                "Bu cihaz zaten stokta görünüyor",
            ));
        }

        tx.execute(
            "UPDATE phones
             SET status = 'IN_STOCK',
                 sale_price = NULL,
                 sold_at = NULL,
                 sold_to = '',
                 sold_to_first_name = '',
                 sold_to_last_name = '',
                 sold_to_tc = '',
                 sale_note = '',
                 updated_at = datetime('now', 'localtime')
             WHERE id = ?1",
            params![id],
        )
        .map_err(|e| AppError::from_rusqlite("Satış geri alınamadı", e))?;

        record_phone_event(
            tx,
            Some(id),
            &existing.imei,
            "SALE_CANCELLED",
            existing.sale_price,
            &format!("{} {}", existing.brand, existing.model),
        )?;
        get_phone_by_id(tx, id)
    })
}

pub fn delete_phone(conn: &mut Connection, id: i64) -> Result<(), AppError> {
    with_immediate_tx(conn, |tx| {
        let existing = get_phone_by_id(tx, id)?;
        let affected = tx
            .execute("DELETE FROM phones WHERE id = ?1", params![id])
            .map_err(|e| AppError::from_rusqlite("Telefon silinemedi", e))?;

        if affected == 0 {
            return Err(AppError::not_found(
                "PHONE_NOT_FOUND",
                "Silinecek telefon bulunamadı",
            ));
        }
        record_phone_event(
            tx,
            None,
            &existing.imei,
            "DELETED",
            Some(existing.purchase_price),
            &format!("{} {}", existing.brand, existing.model),
        )?;
        Ok(())
    })
}

pub fn get_monthly_summary(conn: &Connection, month: &str) -> Result<MonthlySummary, AppError> {
    let clean_month = validate_month_yyyy_mm(month)?;

    let (purchased_count, purchased_total): (i64, f64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(purchase_price), 0.0)
             FROM phones
             WHERE substr(purchased_at, 1, 7) = ?1",
            params![clean_month],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| AppError::from_rusqlite("Aylık alış özeti hesaplanamadı", e))?;

    let (sold_count, sold_revenue, sold_cost): (i64, f64, f64) = conn
        .query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(COALESCE(sale_price, 0.0)), 0.0),
                    COALESCE(SUM(purchase_price), 0.0)
             FROM phones
             WHERE status = 'SOLD' AND substr(sold_at, 1, 7) = ?1",
            params![clean_month],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|e| AppError::from_rusqlite("Aylık satış özeti hesaplanamadı", e))?;

    let (remaining_stock_count, remaining_stock_cost): (i64, f64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(purchase_price), 0.0)
             FROM phones
             WHERE status = 'IN_STOCK'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| AppError::from_rusqlite("Kalan stok özeti hesaplanamadı", e))?;

    Ok(MonthlySummary {
        month: clean_month,
        purchased_count,
        purchased_total,
        sold_count,
        sold_revenue,
        sold_cost,
        monthly_profit: sold_revenue - sold_cost,
        remaining_stock_count,
        remaining_stock_cost,
    })
}

pub fn list_monthly_history(conn: &Connection) -> Result<Vec<MonthlyHistoryRow>, AppError> {
    let mut stmt = conn
        .prepare(
            "WITH months AS (
                SELECT substr(purchased_at, 1, 7) AS month FROM phones
                UNION
                SELECT substr(sold_at, 1, 7) AS month FROM phones WHERE status = 'SOLD' AND sold_at IS NOT NULL
            )
            SELECT
                m.month,
                (SELECT COUNT(*) FROM phones p WHERE substr(p.purchased_at, 1, 7) = m.month) AS purchased_count,
                (SELECT COALESCE(SUM(p.purchase_price), 0.0) FROM phones p WHERE substr(p.purchased_at, 1, 7) = m.month) AS purchased_total,
                (SELECT COUNT(*) FROM phones p WHERE p.status = 'SOLD' AND substr(p.sold_at, 1, 7) = m.month) AS sold_count,
                (SELECT COALESCE(SUM(COALESCE(p.sale_price, 0.0)), 0.0) FROM phones p WHERE p.status = 'SOLD' AND substr(p.sold_at, 1, 7) = m.month) AS sold_revenue,
                (SELECT COALESCE(SUM(p.purchase_price), 0.0) FROM phones p WHERE p.status = 'SOLD' AND substr(p.sold_at, 1, 7) = m.month) AS sold_cost
            FROM months m
            ORDER BY m.month DESC
            LIMIT 12",
        )
        .map_err(|e| AppError::from_rusqlite("Aylık geçmiş sorgusu hazırlanamadı", e))?;

    let rows = stmt
        .query_map([], |row| {
            let sold_revenue: f64 = row.get(4)?;
            let sold_cost: f64 = row.get(5)?;
            Ok(MonthlyHistoryRow {
                month: row.get(0)?,
                purchased_count: row.get(1)?,
                purchased_total: row.get(2)?,
                sold_count: row.get(3)?,
                sold_revenue,
                sold_cost,
                profit: sold_revenue - sold_cost,
            })
        })
        .map_err(|e| AppError::from_rusqlite("Aylık geçmiş okunamadı", e))?;

    let mut history = Vec::new();
    for row in rows {
        history.push(row.map_err(|e| AppError::from_rusqlite("Aylık geçmiş satırı okunamadı", e))?);
    }
    Ok(history)
}

const STRESS_NOTE_PREFIX: &str = "[TEST]";

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_adj = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m_adj + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m, d)
}

fn xorshift64(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    if x == 0 {
        x = 0x9E37_79B9_7F4A_7C15;
    }
    *state = x;
    x
}

fn make_stress_tc(rng: &mut u64) -> String {
    let r = xorshift64(rng);
    if r % 10 < 3 {
        return String::new();
    }
    let first = 1 + (r % 9);
    let rest = xorshift64(rng) % 10_000_000_000;
    format!("{first}{rest:010}")
}

pub fn seed_stress_phones(conn: &mut Connection, count: usize) -> Result<StressSeedResult, AppError> {
    if count == 0 || count > 5000 {
        return Err(AppError::validation(
            "INVALID_STRESS_COUNT",
            "Test verisi adedi 1 ile 5000 arasında olmalıdır",
        ));
    }

    let started = Instant::now();
    let today_str = backup::local_date_str(conn)?;
    let today_y: i64 = today_str[0..4].parse().unwrap_or(2026);
    let today_m: i64 = today_str[5..7].parse().unwrap_or(12);
    let today_d: i64 = today_str[8..10].parse().unwrap_or(1);
    let today_days = days_from_civil(today_y, today_m, today_d);

    let max_id: i64 = conn
        .query_row("SELECT COALESCE(MAX(id), 0) FROM phones", [], |row| row.get(0))
        .map_err(|e| AppError::from_rusqlite("Son kayıt ID okunamadı", e))?;

    let now_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(123_456_789);
    let mut rng = now_nanos ^ ((max_id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ 0xA5A5_5A5A;
    if rng == 0 {
        rng = 0x9E37_79B9_7F4A_7C15;
    }

    let base_imei_seq = 1_000_000_000_000u64 + ((now_nanos / 1_000) % 8_000_000_000_000);

    let devices: [(&str, &str, f64); 18] = [
        ("Apple", "iPhone 13", 23000.0),
        ("Apple", "iPhone 14 Pro", 37000.0),
        ("Apple", "iPhone 15", 41000.0),
        ("Apple", "iPhone 15 Pro", 54000.0),
        ("Apple", "iPhone 16 Pro Max", 78000.0),
        ("Samsung", "Galaxy S23", 22000.0),
        ("Samsung", "Galaxy S24", 31000.0),
        ("Samsung", "Galaxy S24 Ultra", 46000.0),
        ("Samsung", "Galaxy A55", 14500.0),
        ("Xiaomi", "13T", 19500.0),
        ("Xiaomi", "14T Pro", 29500.0),
        ("Xiaomi", "Redmi Note 13 Pro", 13000.0),
        ("Poco", "X6 Pro", 16000.0),
        ("Honor", "Magic 6 Pro", 34000.0),
        ("Huawei", "Pura 70", 28000.0),
        ("Oppo", "Reno 11", 15500.0),
        ("Realme", "GT 6", 21000.0),
        ("Google", "Pixel 9", 36000.0),
    ];
    let storages = ["64 GB", "128 GB", "256 GB", "512 GB", "1 TB"];
    let colors = [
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
    ];
    let conditions = ["İkinci El", "İkinci El", "İkinci El", "Sıfır", "Yurt Dışı"];
    let first_names = [
        "Ahmet", "Mehmet", "Ayşe", "Fatma", "Mustafa", "Zeynep", "Emre", "Elif", "Burak", "Selin",
        "Caner", "Deniz", "Gökhan", "İrem", "Çağlar", "Şükrü", "Özgür", "Ümit", "Büşra", "Kaan",
    ];
    let last_names = [
        "Yılmaz", "Kaya", "Demir", "Şahin", "Çelik", "Yıldız", "Öztürk", "Aydın", "Özdemir",
        "Arslan", "Doğan", "Kılıç", "Aslan", "Çetin", "Kara", "Koç", "Kurt", "Özkan", "Şimşek",
        "Güneş",
    ];
    let purchase_notes = [
        "Pil sağlığı %94, kutulu",
        "Temiz cihaz, faturalı",
        "Ekran koruyuculu, kozmetik 9/10",
        "Kapalı kutu TR cihazı",
        "Pil %88, şarj kablosu var",
        "Garantisi devam ediyor",
    ];
    let sale_notes = [
        "Nakit satış",
        "Kredi kartı tek çekim",
        "Havale / EFT",
        "Takas + nakit",
        "Kılıf ve cam hediye",
    ];

    let (stock_count, sold_count) = with_immediate_tx(conn, |tx| {
        let mut insert_phone = tx
            .prepare_cached(
                "INSERT INTO phones (
                    imei, brand, model, storage_gb, color, condition,
                    purchase_price, purchased_at, purchased_from,
                    purchased_from_first_name, purchased_from_last_name, purchased_from_tc,
                    notes, status, sale_price, sold_at, sold_to,
                    sold_to_first_name, sold_to_last_name, sold_to_tc, sale_note
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6,
                    ?7, ?8, ?9,
                    ?10, ?11, ?12,
                    ?13, ?14, ?15, ?16, ?17,
                    ?18, ?19, ?20, ?21
                 )",
            )
            .map_err(|e| AppError::from_rusqlite("Test cihaz sorgusu hazırlanamadı", e))?;

        let mut insert_event = tx
            .prepare_cached(
                "INSERT INTO phone_events (phone_id, imei, action, amount, details)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .map_err(|e| AppError::from_rusqlite("Test olay sorgusu hazırlanamadı", e))?;

        let mut stock_total = 0usize;
        let mut sold_total = 0usize;

        for idx in 0..count {
            let imei = format!("35{:013}", base_imei_seq + idx as u64);
            let (brand, model, base_price) = devices[(xorshift64(&mut rng) as usize) % devices.len()];
            let storage = storages[(xorshift64(&mut rng) as usize) % storages.len()];
            let color = colors[(xorshift64(&mut rng) as usize) % colors.len()];
            let condition = conditions[(xorshift64(&mut rng) as usize) % conditions.len()];

            let cond_factor = match condition {
                "Sıfır" => 1.12,
                "Yurt Dışı" => 0.78,
                _ => 0.95,
            };
            let variance = 0.88 + ((xorshift64(&mut rng) % 25) as f64) * 0.01;
            let raw_purchase = base_price * cond_factor * variance;
            let purchase_price = ((raw_purchase / 250.0).round() * 250.0).max(5000.0);

            // 40% within last 28 days so current month looks populated; 60% over prior 11 months
            let days_ago = if idx % 10 < 4 {
                (xorshift64(&mut rng) % 28) as i64
            } else {
                28 + (xorshift64(&mut rng) % 302) as i64
            };
            let (py, pm, pd) = civil_from_days(today_days - days_ago);
            let purchased_at = format!("{py:04}-{pm:02}-{pd:02}");

            let pf = first_names[(xorshift64(&mut rng) as usize) % first_names.len()];
            let pl = last_names[(xorshift64(&mut rng) as usize) % last_names.len()];
            let p_full = combine_name(pf, pl);
            let p_tc = make_stress_tc(&mut rng);
            let p_note_body = purchase_notes[(xorshift64(&mut rng) as usize) % purchase_notes.len()];
            let notes = format!("{STRESS_NOTE_PREFIX} {p_note_body}");

            let is_sold = (xorshift64(&mut rng) % 100) < 55;
            let (status, sale_price, sold_at, sold_to, s_first, s_last, s_tc, sale_note) =
                if is_sold {
                    sold_total += 1;
                    let max_lag = days_ago.max(1) as u64;
                    let sold_days_ago = (xorshift64(&mut rng) % max_lag) as i64;
                    let (sy, sm, sd) = civil_from_days(today_days - sold_days_ago);
                    let sold_at_str = format!("{sy:04}-{sm:02}-{sd:02}");

                    let margin_factor = if (xorshift64(&mut rng) % 100) < 8 {
                        // Occasional slight loss so negative profit badges can also be checked
                        0.93 + ((xorshift64(&mut rng) % 5) as f64) * 0.01
                    } else {
                        1.05 + ((xorshift64(&mut rng) % 18) as f64) * 0.01
                    };
                    let sp = ((purchase_price * margin_factor / 250.0).round() * 250.0).max(1000.0);

                    let sf = first_names[(xorshift64(&mut rng) as usize) % first_names.len()];
                    let sl = last_names[(xorshift64(&mut rng) as usize) % last_names.len()];
                    let s_full = combine_name(sf, sl);
                    let stc = make_stress_tc(&mut rng);
                    let snote = sale_notes[(xorshift64(&mut rng) as usize) % sale_notes.len()];
                    (
                        "SOLD",
                        Some(sp),
                        Some(sold_at_str),
                        s_full,
                        sf,
                        sl,
                        stc,
                        snote,
                    )
                } else {
                    stock_total += 1;
                    (
                        "IN_STOCK",
                        None,
                        None,
                        String::new(),
                        "",
                        "",
                        String::new(),
                        "",
                    )
                };

            insert_phone
                .execute(params![
                    imei,
                    brand,
                    model,
                    storage,
                    color,
                    condition,
                    purchase_price,
                    purchased_at,
                    p_full,
                    pf,
                    pl,
                    p_tc,
                    notes,
                    status,
                    sale_price,
                    sold_at,
                    sold_to,
                    s_first,
                    s_last,
                    s_tc,
                    sale_note,
                ])
                .map_err(|e| AppError::from_rusqlite("Test cihazı eklenemedi", e))?;

            let phone_id = tx.last_insert_rowid();
            let details = format!("{brand} {model} ({storage})");
            insert_event
                .execute(params![
                    Some(phone_id),
                    imei,
                    "CREATED",
                    Some(purchase_price),
                    details
                ])
                .map_err(|e| AppError::from_rusqlite("Test alış olayı yazılamadı", e))?;

            if let Some(sp) = sale_price {
                insert_event
                    .execute(params![
                        Some(phone_id),
                        imei,
                        "SOLD",
                        Some(sp),
                        format!("{brand} {model}")
                    ])
                    .map_err(|e| AppError::from_rusqlite("Test satış olayı yazılamadı", e))?;
            }
        }

        Ok((stock_total, sold_total))
    })?;

    Ok(StressSeedResult {
        inserted_count: count,
        stock_count,
        sold_count,
        elapsed_ms: started.elapsed().as_millis(),
    })
}

pub fn clear_stress_phones(conn: &mut Connection) -> Result<usize, AppError> {
    with_immediate_tx(conn, |tx| {
        tx.execute(
            "DELETE FROM phone_events
             WHERE phone_id IN (SELECT id FROM phones WHERE notes LIKE '[TEST]%')",
            [],
        )
        .map_err(|e| AppError::from_rusqlite("Test olay kayıtları silinemedi", e))?;

        let deleted = tx
            .execute("DELETE FROM phones WHERE notes LIKE '[TEST]%'", [])
            .map_err(|e| AppError::from_rusqlite("Test cihazları silinemedi", e))?;
        Ok(deleted)
    })
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(1);

    struct TempTestDir(PathBuf);

    impl TempTestDir {
        fn new(label: &str) -> Self {
            let seq = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "cepcenter_test_{label}_{}_{}",
                std::process::id(),
                seq
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn setup_empty_db() -> Connection {
        let mut conn = Connection::open_in_memory().expect("in-memory sqlite");
        initialize_schema(&mut conn).expect("schema init");
        conn
    }

    #[test]
    fn schema_and_seed_are_idempotent() {
        let mut conn = Connection::open_in_memory().expect("in-memory sqlite");
        initialize_schema(&mut conn).expect("schema init");
        assert_eq!(get_user_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
        let first = list_phones(&conn).expect("list");
        assert_eq!(first.len(), 0);

        initialize_schema(&mut conn).expect("re-init");
        let second = list_phones(&conn).expect("list again");
        assert_eq!(second.len(), 0);
    }

    #[test]
    fn active_imei_is_unique_but_sold_imei_can_be_repurchased() {
        let mut conn = setup_empty_db();
        let phone = create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "351111111111111".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 15".to_string(),
                storage_gb: "128 GB".to_string(),
                color: "Siyah".to_string(),
                condition: "İkinci El".to_string(),
                purchase_price: 40000.0,
                purchased_at: "2026-11-10".to_string(),
                purchased_from_first_name: "Ali".to_string(),
                purchased_from_last_name: "".to_string(),
                purchased_from_tc: "".to_string(),
                notes: "".to_string(),
            },
        )
        .expect("create first");

        let dup = create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "351111111111111".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 15".to_string(),
                storage_gb: "128 GB".to_string(),
                color: "Siyah".to_string(),
                condition: "İkinci El".to_string(),
                purchase_price: 41000.0,
                purchased_at: "2026-11-11".to_string(),
                purchased_from_first_name: "Veli".to_string(),
                purchased_from_last_name: "".to_string(),
                purchased_from_tc: "".to_string(),
                notes: "".to_string(),
            },
        );
        assert!(dup.is_err());
        assert!(dup.unwrap_err().message.contains("aktif stokta kayıtlı"));

        sell_phone(
            &mut conn,
            phone.id,
            SellPhoneInput {
                sale_price: 45000.0,
                sold_at: "2026-11-12".to_string(),
                sold_to_first_name: "Müşteri".to_string(),
                sold_to_last_name: "".to_string(),
                sold_to_tc: "".to_string(),
                sale_note: "".to_string(),
            },
        )
        .expect("sell");

        let rebought = create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "351111111111111".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 15".to_string(),
                storage_gb: "128 GB".to_string(),
                color: "Siyah".to_string(),
                condition: "İkinci El".to_string(),
                purchase_price: 38000.0,
                purchased_at: "2026-11-20".to_string(),
                purchased_from_first_name: "Müşteri".to_string(),
                purchased_from_last_name: "".to_string(),
                purchased_from_tc: "".to_string(),
                notes: "Takastan geri alındı".to_string(),
            },
        )
        .expect("rebuy");

        let cancel_err = cancel_sale(&mut conn, phone.id);
        assert!(cancel_err.is_err());

        delete_phone(&mut conn, rebought.id).expect("delete rebought");
        let reverted = cancel_sale(&mut conn, phone.id).expect("cancel sale");
        assert_eq!(reverted.status, "IN_STOCK");
        assert!(reverted.sale_price.is_none());
        assert!(reverted.sold_at.is_none());
    }

    #[test]
    fn monthly_summary_and_history_calculate_accurately() {
        let mut conn = setup_empty_db();

        let p1 = create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "352222222222222".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 14".to_string(),
                storage_gb: "128 GB".to_string(),
                color: "Mavi".to_string(),
                condition: "İkinci El".to_string(),
                purchase_price: 30000.0,
                purchased_at: "2026-10-15".to_string(),
                purchased_from_first_name: "".to_string(),
                purchased_from_last_name: "".to_string(),
                purchased_from_tc: "".to_string(),
                notes: "".to_string(),
            },
        )
        .unwrap();
        sell_phone(
            &mut conn,
            p1.id,
            SellPhoneInput {
                sale_price: 35500.0,
                sold_at: "2026-11-05".to_string(),
                sold_to_first_name: "Hasan".to_string(),
                sold_to_last_name: "".to_string(),
                sold_to_tc: "".to_string(),
                sale_note: "".to_string(),
            },
        )
        .unwrap();

        create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "353333333333333".to_string(),
                brand: "Samsung".to_string(),
                model: "Galaxy S24".to_string(),
                storage_gb: "256 GB".to_string(),
                color: "Gri".to_string(),
                condition: "Sıfır".to_string(),
                purchase_price: 32000.0,
                purchased_at: "2026-11-12".to_string(),
                purchased_from_first_name: "".to_string(),
                purchased_from_last_name: "".to_string(),
                purchased_from_tc: "".to_string(),
                notes: "".to_string(),
            },
        )
        .unwrap();

        let oct = get_monthly_summary(&conn, "2026-10").expect("oct");
        assert_eq!(oct.purchased_count, 1);
        assert_eq!(oct.purchased_total, 30000.0);
        assert_eq!(oct.sold_count, 0);
        assert_eq!(oct.monthly_profit, 0.0);
        assert_eq!(oct.remaining_stock_count, 1);
        assert_eq!(oct.remaining_stock_cost, 32000.0);

        let nov = get_monthly_summary(&conn, "2026-11").expect("nov");
        assert_eq!(nov.purchased_count, 1);
        assert_eq!(nov.purchased_total, 32000.0);
        assert_eq!(nov.sold_count, 1);
        assert_eq!(nov.sold_revenue, 35500.0);
        assert_eq!(nov.sold_cost, 30000.0);
        assert_eq!(nov.monthly_profit, 5500.0);
        assert_eq!(nov.remaining_stock_count, 1);
        assert_eq!(nov.remaining_stock_cost, 32000.0);

        let history = list_monthly_history(&conn).expect("history");
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].month, "2026-11");
        assert_eq!(history[0].profit, 5500.0);
        assert_eq!(history[1].month, "2026-10");
        assert_eq!(history[1].purchased_count, 1);
    }

    #[test]
    fn datetime_values_work_for_create_sell_and_summary() {
        let mut conn = setup_empty_db();
        let phone = create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "359999999999999".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 16".to_string(),
                storage_gb: "256 GB".to_string(),
                color: "Siyah".to_string(),
                condition: "Sıfır".to_string(),
                purchase_price: 50000.0,
                purchased_at: "2026-11-26 14:30".to_string(),
                purchased_from_first_name: "".to_string(),
                purchased_from_last_name: "".to_string(),
                purchased_from_tc: "".to_string(),
                notes: "".to_string(),
            },
        )
        .expect("create with datetime");
        assert_eq!(phone.purchased_at, "2026-11-26 14:30");

        let sold = sell_phone(
            &mut conn,
            phone.id,
            SellPhoneInput {
                sale_price: 56000.0,
                sold_at: "2026-11-26T18:45".to_string(),
                sold_to_first_name: "Test".to_string(),
                sold_to_last_name: "".to_string(),
                sold_to_tc: "".to_string(),
                sale_note: "".to_string(),
            },
        )
        .expect("sell with datetime");
        assert_eq!(sold.sold_at.as_deref(), Some("2026-11-26 18:45"));

        let summary = get_monthly_summary(&conn, "2026-11").expect("summary");
        assert_eq!(summary.purchased_count, 1);
        assert_eq!(summary.sold_count, 1);
        assert_eq!(summary.monthly_profit, 6000.0);
    }

    #[test]
    fn tc_validation_and_legacy_table_migration_work() {
        let mut conn = Connection::open_in_memory().expect("in-memory sqlite");
        conn.execute_batch(
            "
            CREATE TABLE app_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            INSERT INTO app_meta (key, value) VALUES ('phones_seeded', '1');
            CREATE TABLE phones (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                imei TEXT NOT NULL,
                brand TEXT NOT NULL,
                model TEXT NOT NULL,
                storage_gb TEXT NOT NULL,
                color TEXT NOT NULL,
                condition TEXT NOT NULL DEFAULT 'İkinci El',
                purchase_price REAL NOT NULL DEFAULT 0.0,
                purchased_at TEXT NOT NULL,
                purchased_from TEXT NOT NULL DEFAULT '',
                notes TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'IN_STOCK',
                sale_price REAL,
                sold_at TEXT,
                sold_to TEXT NOT NULL DEFAULT '',
                sale_note TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
            );
            INSERT INTO phones (imei, brand, model, storage_gb, color, purchase_price, purchased_at, purchased_from, status, sale_price, sold_at, sold_to)
            VALUES ('357000000000001', 'Apple', 'iPhone 13', '128 GB', 'Siyah', 25000.0, '2026-11-01', 'Ali Veli Yılmaz', 'SOLD', 29000.0, '2026-11-05', 'Ayşe Kaya');
            ",
        )
        .unwrap();

        initialize_schema(&mut conn).expect("migrate legacy schema");
        assert_eq!(get_user_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);

        let migrated = list_phones(&conn).expect("list migrated");
        assert_eq!(migrated.len(), 1);
        assert_eq!(migrated[0].purchased_from_first_name, "Ali Veli");
        assert_eq!(migrated[0].purchased_from_last_name, "Yılmaz");
        assert_eq!(migrated[0].sold_to_first_name, "Ayşe");
        assert_eq!(migrated[0].sold_to_last_name, "Kaya");

        let bad_tc = create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "358888888888888".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 15".to_string(),
                storage_gb: "128 GB".to_string(),
                color: "Siyah".to_string(),
                condition: "İkinci El".to_string(),
                purchase_price: 40000.0,
                purchased_at: "2026-11-28".to_string(),
                purchased_from_first_name: "Mehmet".to_string(),
                purchased_from_last_name: "Demir".to_string(),
                purchased_from_tc: "01234567890".to_string(),
                notes: "".to_string(),
            },
        );
        assert!(bad_tc.is_err());
        assert!(bad_tc.unwrap_err().message.contains("11 haneli"));

        let created = create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "358888888888888".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 15".to_string(),
                storage_gb: "128 GB".to_string(),
                color: "Siyah".to_string(),
                condition: "İkinci El".to_string(),
                purchase_price: 40000.0,
                purchased_at: "2026-11-28".to_string(),
                purchased_from_first_name: "Mehmet".to_string(),
                purchased_from_last_name: "Demir".to_string(),
                purchased_from_tc: "12345678901".to_string(),
                notes: "".to_string(),
            },
        )
        .expect("create with valid tc");
        assert_eq!(created.purchased_from_tc, "12345678901");
        assert_eq!(created.purchased_from, "Mehmet Demir");

        let sold = sell_phone(
            &mut conn,
            created.id,
            SellPhoneInput {
                sale_price: 46000.0,
                sold_at: "2026-11-29".to_string(),
                sold_to_first_name: "Ayşe".to_string(),
                sold_to_last_name: "Kaya".to_string(),
                sold_to_tc: "98765432109".to_string(),
                sale_note: "".to_string(),
            },
        )
        .expect("sell with valid tc");
        assert_eq!(sold.sold_to_tc, "98765432109");
        assert_eq!(sold.sold_to, "Ayşe Kaya");

        let cancelled = cancel_sale(&mut conn, created.id).expect("cancel sale");
        assert_eq!(cancelled.sold_to_tc, "");
        assert_eq!(cancelled.sold_to_first_name, "");
        assert_eq!(cancelled.sold_to_last_name, "");
        assert_eq!(cancelled.purchased_from_tc, "12345678901");
    }

    #[test]
    fn integrity_check_reports_healthy_database() {
        let mut conn = Connection::open_in_memory().expect("in-memory sqlite");
        initialize_schema(&mut conn).expect("schema init");
        let report = check_db_integrity(&conn).expect("integrity check");
        assert!(report.ok);
        assert_eq!(report.foreign_key_errors, 0);
        assert_eq!(report.phone_count, 0);
        assert_eq!(report.event_count, 0);
        assert_eq!(report.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn transactions_record_audit_events_and_rollback_on_error() {
        let mut conn = setup_empty_db();
        let phone = create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "356666666666666".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 15".to_string(),
                storage_gb: "128 GB".to_string(),
                color: "Mavi".to_string(),
                condition: "İkinci El".to_string(),
                purchase_price: 42000.0,
                purchased_at: "2026-11-28".to_string(),
                purchased_from_first_name: "Ali".to_string(),
                purchased_from_last_name: "Kaya".to_string(),
                purchased_from_tc: "".to_string(),
                notes: "".to_string(),
            },
        )
        .expect("create");

        let dup = create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "356666666666666".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 15".to_string(),
                storage_gb: "128 GB".to_string(),
                color: "Siyah".to_string(),
                condition: "İkinci El".to_string(),
                purchase_price: 40000.0,
                purchased_at: "2026-11-29".to_string(),
                purchased_from_first_name: "".to_string(),
                purchased_from_last_name: "".to_string(),
                purchased_from_tc: "".to_string(),
                notes: "".to_string(),
            },
        );
        assert!(dup.is_err());

        // Explicit multi-statement transaction rollback test: phone + event both rollback together
        let rollback_res: Result<(), AppError> = with_immediate_tx(&mut conn, |tx| {
            create_phone_in_tx(
                tx,
                CreatePhoneInput {
                    imei: "357777777777777".to_string(),
                    brand: "Samsung".to_string(),
                    model: "S25".to_string(),
                    storage_gb: "256 GB".to_string(),
                    color: "Siyah".to_string(),
                    condition: "Sıfır".to_string(),
                    purchase_price: 45000.0,
                    purchased_at: "2026-11-29".to_string(),
                    purchased_from_first_name: "".to_string(),
                    purchased_from_last_name: "".to_string(),
                    purchased_from_tc: "".to_string(),
                    notes: "".to_string(),
                },
            )?;
            Err(AppError::internal("SIMULATED_FAIL", "Simüle edilmiş hata", None))
        });
        assert!(rollback_res.is_err());
        assert_eq!(list_phones(&conn).unwrap().len(), 1);

        let updated = update_phone(
            &mut conn,
            phone.id,
            UpdatePhoneInput {
                imei: "356666666666666".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 15".to_string(),
                storage_gb: "256 GB".to_string(),
                color: "Mavi".to_string(),
                condition: "İkinci El".to_string(),
                purchase_price: 43000.0,
                purchased_at: "2026-11-28".to_string(),
                purchased_from_first_name: "Ali".to_string(),
                purchased_from_last_name: "Kaya".to_string(),
                purchased_from_tc: "".to_string(),
                notes: "".to_string(),
            },
        )
        .expect("update");
        sell_phone(
            &mut conn,
            updated.id,
            SellPhoneInput {
                sale_price: 48000.0,
                sold_at: "2026-11-29".to_string(),
                sold_to_first_name: "Veli".to_string(),
                sold_to_last_name: "Can".to_string(),
                sold_to_tc: "".to_string(),
                sale_note: "".to_string(),
            },
        )
        .expect("sell");
        cancel_sale(&mut conn, updated.id).expect("cancel");
        delete_phone(&mut conn, updated.id).expect("delete");

        let mut stmt = conn
            .prepare("SELECT action, phone_id, imei FROM phone_events ORDER BY id ASC")
            .unwrap();
        let events: Vec<(String, Option<i64>, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();

        assert_eq!(events.len(), 5);
        assert_eq!(events[0].0, "CREATED");
        assert_eq!(events[1].0, "UPDATED");
        assert_eq!(events[2].0, "SOLD");
        assert_eq!(events[3].0, "SALE_CANCELLED");
        assert_eq!(events[4].0, "DELETED");
        assert!(events[4].1.is_none());
        assert_eq!(events[4].2, "356666666666666");
    }

    #[test]
    fn sqlite_triggers_enforce_data_integrity_on_direct_sql() {
        let conn = setup_empty_db();

        let neg = conn.execute(
            "INSERT INTO phones (imei, brand, model, storage_gb, color, purchase_price, purchased_at)
             VALUES ('351234567890123', 'Apple', 'iPhone 15', '128 GB', 'Siyah', -100.0, '2026-11-28')",
            [],
        );
        assert!(neg.is_err());

        let sold_missing_price = conn.execute(
            "INSERT INTO phones (imei, brand, model, storage_gb, color, purchase_price, purchased_at, status, sold_at)
             VALUES ('351234567890124', 'Apple', 'iPhone 15', '128 GB', 'Siyah', 1000.0, '2026-11-28', 'SOLD', '2026-11-29')",
            [],
        );
        assert!(sold_missing_price.is_err());

        let stock_with_sale = conn.execute(
            "INSERT INTO phones (imei, brand, model, storage_gb, color, purchase_price, purchased_at, status, sale_price)
             VALUES ('351234567890125', 'Apple', 'iPhone 15', '128 GB', 'Siyah', 1000.0, '2026-11-28', 'IN_STOCK', 2000.0)",
            [],
        );
        assert!(stock_with_sale.is_err());

        let bad_tc = conn.execute(
            "INSERT INTO phones (imei, brand, model, storage_gb, color, purchase_price, purchased_at, purchased_from_tc)
             VALUES ('351234567890126', 'Apple', 'iPhone 15', '128 GB', 'Siyah', 1000.0, '2026-11-28', '12345')",
            [],
        );
        assert!(bad_tc.is_err());
    }

    #[test]
    fn calendar_date_validation_handles_month_lengths_and_leap_years() {
        assert_eq!(validate_date_or_datetime("2024-02-29").unwrap(), "2024-02-29");
        assert!(validate_date_or_datetime("2026-02-29").is_err());
        assert!(validate_date_or_datetime("2026-02-30").is_err());
        assert!(validate_date_or_datetime("2026-04-31").is_err());
        assert_eq!(validate_date_or_datetime("2026-04-30").unwrap(), "2026-04-30");
    }

    #[test]
    fn file_backed_legacy_migration_creates_pre_migration_backup_and_sets_user_version() {
        let dir = TempTestDir::new("legacy_mig");
        let db_path = dir.path().join(DB_FILENAME);

        {
            let conn = Connection::open(&db_path).expect("open legacy file db");
            conn.execute_batch(
                "
                CREATE TABLE app_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                INSERT INTO app_meta (key, value) VALUES ('phones_seeded', '1');
                CREATE TABLE phones (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    imei TEXT NOT NULL,
                    brand TEXT NOT NULL,
                    model TEXT NOT NULL,
                    storage_gb TEXT NOT NULL,
                    color TEXT NOT NULL,
                    condition TEXT NOT NULL DEFAULT 'İkinci El',
                    purchase_price REAL NOT NULL DEFAULT 0.0,
                    purchased_at TEXT NOT NULL,
                    purchased_from TEXT NOT NULL DEFAULT '',
                    notes TEXT NOT NULL DEFAULT '',
                    status TEXT NOT NULL DEFAULT 'IN_STOCK',
                    sale_price REAL,
                    sold_at TEXT,
                    sold_to TEXT NOT NULL DEFAULT '',
                    sale_note TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime')),
                    updated_at TEXT NOT NULL DEFAULT (datetime('now', 'localtime'))
                );
                INSERT INTO phones (imei, brand, model, storage_gb, color, purchase_price, purchased_at, purchased_from)
                VALUES ('357000000000099', 'Apple', 'iPhone 13', '128 GB', 'Siyah', 24000.0, '2026-11-10', 'Kemal Sunal');
                ",
            )
            .unwrap();
        }

        let manager = DbManager::open(dir.path().to_path_buf());
        assert_eq!(manager.db_status_label(), "HEALTHY");
        assert_eq!(manager.schema_version(), CURRENT_SCHEMA_VERSION);

        let phones = list_phones(manager.conn_ref().unwrap()).unwrap();
        assert_eq!(phones.len(), 1);
        assert_eq!(phones[0].purchased_from_first_name, "Kemal");
        assert_eq!(phones[0].purchased_from_last_name, "Sunal");

        let backups = backup::list_backups(&manager.backup_dir).unwrap();
        assert!(
            backups.iter().any(|b| b.kind == "pre_migration"
                && b.file_name.starts_with("pre_migration_v0_to_v3_")),
            "expected pre_migration backup in {:?}",
            backups
        );
    }

    #[test]
    fn backup_and_restore_preserves_data_and_creates_pre_restore_snapshot() {
        let dir = TempTestDir::new("backup_restore");
        let mut manager = DbManager::open(dir.path().to_path_buf());
        assert_eq!(manager.db_status_label(), "HEALTHY");

        let initial_count = list_phones(manager.conn_ref().unwrap()).unwrap().len();

        let added = create_phone(
            manager.conn_mut().unwrap(),
            CreatePhoneInput {
                imei: "354444444444444".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 15".to_string(),
                storage_gb: "128 GB".to_string(),
                color: "Siyah".to_string(),
                condition: "Sıfır".to_string(),
                purchase_price: 49000.0,
                purchased_at: "2026-12-01".to_string(),
                purchased_from_first_name: "Deniz".to_string(),
                purchased_from_last_name: "Yıldız".to_string(),
                purchased_from_tc: "12345678901".to_string(),
                notes: "".to_string(),
            },
        )
        .unwrap();

        let manual = backup::create_backup(
            manager.conn_ref().unwrap(),
            &manager.backup_dir,
            "manual",
            None,
        )
        .expect("create manual backup");

        // Delete the added phone and insert another one AFTER backup
        delete_phone(manager.conn_mut().unwrap(), added.id).unwrap();
        create_phone(
            manager.conn_mut().unwrap(),
            CreatePhoneInput {
                imei: "355555555555555".to_string(),
                brand: "Samsung".to_string(),
                model: "Galaxy S25".to_string(),
                storage_gb: "256 GB".to_string(),
                color: "Gri".to_string(),
                condition: "Sıfır".to_string(),
                purchase_price: 47000.0,
                purchased_at: "2026-12-02".to_string(),
                purchased_from_first_name: "".to_string(),
                purchased_from_last_name: "".to_string(),
                purchased_from_tc: "".to_string(),
                notes: "".to_string(),
            },
        )
        .unwrap();

        let report = manager
            .restore_from_backup(&manual.file_name)
            .expect("restore backup");
        assert!(report.ok);

        let restored_phones = list_phones(manager.conn_ref().unwrap()).unwrap();
        assert_eq!(restored_phones.len(), initial_count + 1);
        assert!(restored_phones.iter().any(|p| p.imei == "354444444444444"));
        assert!(!restored_phones.iter().any(|p| p.imei == "355555555555555"));

        let backups = backup::list_backups(&manager.backup_dir).unwrap();
        assert!(backups.iter().any(|b| b.kind == "pre_restore"));

        // Corrupt backup file must be rejected without mutating live DB
        let bad_backup = manager.backup_dir.join("corrupt_test.db");
        fs::write(&bad_backup, b"not a valid sqlite file at all").unwrap();
        let err = manager.restore_from_backup("corrupt_test.db").unwrap_err();
        assert_eq!(err.category, ErrorCategory::DatabaseCorruption);
        assert_eq!(
            list_phones(manager.conn_ref().unwrap()).unwrap().len(),
            initial_count + 1
        );
    }

    #[test]
    fn wal_crash_recovery_preserves_committed_frames_and_ignores_torn_tail() {
        let dir = TempTestDir::new("wal_crash");
        let db_path = dir.path().join(DB_FILENAME);
        let wal_path = dir.path().join(format!("{DB_FILENAME}-wal"));

        {
            let mut conn = Connection::open(&db_path).unwrap();
            initialize_schema(&mut conn).unwrap();
            // Prevent automatic checkpointing so committed transaction stays in WAL
            conn.execute_batch("PRAGMA wal_autocheckpoint = 0;").unwrap();
            create_phone(
                &mut conn,
                CreatePhoneInput {
                    imei: "358111111111111".to_string(),
                    brand: "Apple".to_string(),
                    model: "iPhone 15 Plus".to_string(),
                    storage_gb: "128 GB".to_string(),
                    color: "Mavi".to_string(),
                    condition: "İkinci El".to_string(),
                    purchase_price: 41000.0,
                    purchased_at: "2026-12-01".to_string(),
                    purchased_from_first_name: "Cem".to_string(),
                    purchased_from_last_name: "Kara".to_string(),
                    purchased_from_tc: "".to_string(),
                    notes: "".to_string(),
                },
            )
            .unwrap();
            // Note: WAL file holds the uncheckpointed committed frame while connection closes
        }

        // Simulate a partial/torn WAL write at the tail of -wal after crash
        if wal_path.exists() {
            let mut wal_file = fs::OpenOptions::new().append(true).open(&wal_path).unwrap();
            wal_file.write_all(&[0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0x11, 0x22, 0x33]).unwrap();
        }

        let manager = DbManager::open(dir.path().to_path_buf());
        assert_eq!(manager.db_status_label(), "HEALTHY");
        let phones = list_phones(manager.conn_ref().unwrap()).unwrap();
        assert!(
            phones.iter().any(|p| p.imei == "358111111111111"),
            "committed WAL frame should be recovered cleanly"
        );
    }

    #[test]
    fn corrupt_db_on_startup_is_never_overwritten() {
        let dir = TempTestDir::new("corrupt_guard");
        let db_path = dir.path().join(DB_FILENAME);
        let original_bytes = b"CORRUPTED_DATABASE_BYTES_DO_NOT_OVERWRITE_1234567890".to_vec();
        fs::write(&db_path, &original_bytes).unwrap();

        let manager = DbManager::open(dir.path().to_path_buf());
        assert_eq!(manager.db_status_label(), "CORRUPTED");
        assert!(manager.conn.is_none());
        let err = manager.startup_error.as_ref().expect("startup error");
        assert_eq!(err.category, ErrorCategory::DatabaseCorruption);

        // Verify the corrupted file on disk was NOT deleted, truncated, or overwritten
        let mut current_bytes = Vec::new();
        let mut f = fs::File::open(&db_path).unwrap();
        f.seek(SeekFrom::Start(0)).unwrap();
        f.read_to_end(&mut current_bytes).unwrap();
        assert_eq!(current_bytes, original_bytes);
    }

    #[test]
    fn interrupted_update_marker_and_newer_schema_protection_work() {
        let dir = TempTestDir::new("update_safety");
        let db_path = dir.path().join(DB_FILENAME);
        let marker_path = dir.path().join(MIGRATION_MARKER_FILENAME);

        // Create healthy DB then simulate an interrupted update marker
        {
            let manager = DbManager::open(dir.path().to_path_buf());
            assert_eq!(manager.db_status_label(), "HEALTHY");
        }
        fs::write(&marker_path, "from=v2;to=v3").unwrap();

        let recovered_manager = DbManager::open(dir.path().to_path_buf());
        assert_eq!(recovered_manager.db_status_label(), "HEALTHY");
        assert!(recovered_manager.recovered_from_interrupted_update);
        assert!(!marker_path.exists());
        drop(recovered_manager);

        // Failed future migration rollback verification on file DB
        {
            let mut conn = Connection::open(&db_path).unwrap();
            let custom_migs = [Migration {
                version: 99,
                name: "bad_upgrade",
                up: |tx| {
                    tx.execute(
                        "INSERT INTO app_meta (key, value) VALUES ('partial_upgrade', '1')",
                        [],
                    )
                    .map_err(|e| AppError::from_rusqlite("test", e))?;
                    Err(AppError::migration(
                        "SIMULATED_MIG_ERR",
                        "Yarım kalan güncelleme",
                        None,
                    ))
                },
            }];
            let res = apply_migrations_list(&mut conn, &custom_migs);
            assert!(res.is_err());
            assert_eq!(get_user_version(&conn).unwrap(), CURRENT_SCHEMA_VERSION);
            let partial: Option<String> = conn
                .query_row(
                    "SELECT value FROM app_meta WHERE key = 'partial_upgrade'",
                    [],
                    |r| r.get(0),
                )
                .optional()
                .unwrap();
            assert!(partial.is_none());
        }

        // DB from newer app version (user_version = 999) is blocked safely without touching DB
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.pragma_update(None, "user_version", 999).unwrap();
        }
        let blocked_manager = DbManager::open(dir.path().to_path_buf());
        assert_eq!(blocked_manager.db_status_label(), "MIGRATION_BLOCKED");
        assert!(blocked_manager.conn.is_none());
        assert_eq!(
            blocked_manager.startup_error.as_ref().unwrap().category,
            ErrorCategory::Migration
        );
    }

    #[test]
    fn stress_seed_and_clear_only_affects_test_records() {
        let mut conn = setup_empty_db();
        let real_phone = create_phone(
            &mut conn,
            CreatePhoneInput {
                imei: "350000000000001".to_string(),
                brand: "Apple".to_string(),
                model: "iPhone 15".to_string(),
                storage_gb: "128 GB".to_string(),
                color: "Siyah".to_string(),
                condition: "İkinci El".to_string(),
                purchase_price: 42000.0,
                purchased_at: "2026-12-01".to_string(),
                purchased_from_first_name: "Gerçek".to_string(),
                purchased_from_last_name: "Kayıt".to_string(),
                purchased_from_tc: "12345678901".to_string(),
                notes: "Gerçek müşteri kaydı".to_string(),
            },
        )
        .unwrap();

        let seeded = seed_stress_phones(&mut conn, 150).expect("seed 150 stress phones");
        assert_eq!(seeded.inserted_count, 150);
        assert_eq!(seeded.stock_count + seeded.sold_count, 150);
        assert!(seeded.stock_count > 0);
        assert!(seeded.sold_count > 0);

        let all = list_phones(&conn).unwrap();
        assert_eq!(all.len(), 151);
        assert!(check_db_integrity(&conn).unwrap().ok);

        let deleted = clear_stress_phones(&mut conn).expect("clear stress phones");
        assert_eq!(deleted, 150);

        let remaining = list_phones(&conn).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, real_phone.id);
        assert_eq!(remaining[0].imei, "350000000000001");
        assert!(check_db_integrity(&conn).unwrap().ok);
    }
}
