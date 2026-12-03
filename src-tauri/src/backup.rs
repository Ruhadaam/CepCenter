use std::cmp::Reverse;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OpenFlags};

use crate::error::{AppError, ErrorCategory};
use crate::models::BackupInfo;

pub fn local_date_str(conn: &Connection) -> Result<String, AppError> {
    conn.query_row("SELECT strftime('%Y-%m-%d', 'now', 'localtime')", [], |row| {
        row.get(0)
    })
    .map_err(|e| AppError::from_rusqlite("Yerel tarih alınamadı", e))
}

pub fn local_timestamp_str(conn: &Connection) -> Result<String, AppError> {
    conn.query_row(
        "SELECT strftime('%Y-%m-%d_%H-%M-%S', 'now', 'localtime')",
        [],
        |row| row.get(0),
    )
    .map_err(|e| AppError::from_rusqlite("Yerel saat bilgisi alınamadı", e))
}

pub fn validate_backup_filename(file_name: &str) -> Result<(), AppError> {
    let trimmed = file_name.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('.')
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || !trimmed.ends_with(".db")
    {
        return Err(AppError::validation(
            "INVALID_BACKUP_FILENAME",
            "Geçersiz yedek dosya adı",
        ));
    }
    Ok(())
}

pub fn verify_backup_file(path: &Path, max_supported_version: i32) -> Result<i32, AppError> {
    let meta = fs::metadata(path).map_err(|e| AppError::from_io("Yedek dosyası okunamadı", e))?;
    if meta.len() == 0 {
        return Err(AppError::corruption(
            "EMPTY_BACKUP",
            "Yedek dosyası boş veya eksik",
            Some(path.display().to_string()),
        ));
    }

    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| AppError::from_rusqlite("Yedek dosyası açılamadı", e))?;

    let integrity_rows: Vec<String> = {
        let mut stmt = conn
            .prepare("PRAGMA integrity_check")
            .map_err(|e| AppError::from_rusqlite("Yedek bütünlük kontrolü başlatılamadı", e))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| AppError::from_rusqlite("Yedek bütünlük kontrolü okunamadı", e))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::from_rusqlite("Yedek bütünlük sonucu alınamadı", e))?;
        rows
    };

    let integrity_message = integrity_rows.join("; ");
    if !integrity_message.eq_ignore_ascii_case("ok") {
        return Err(AppError::corruption(
            "CORRUPT_BACKUP",
            "Yedek dosyası bütünlük kontrolünden geçemedi",
            Some(integrity_message),
        ));
    }

    let fk_errors: i64 = {
        let mut stmt = conn
            .prepare("PRAGMA foreign_key_check")
            .map_err(|e| AppError::from_rusqlite("Yedek ilişki kontrolü başlatılamadı", e))?;
        let count = stmt
            .query_map([], |_| Ok(()))
            .map_err(|e| AppError::from_rusqlite("Yedek ilişki kontrolü okunamadı", e))?
            .count();
        count as i64
    };
    if fk_errors > 0 {
        return Err(AppError::corruption(
            "CORRUPT_BACKUP_FK",
            "Yedek dosyasında ilişki (foreign key) tutarsızlığı var",
            Some(format!("fk_errors={fk_errors}")),
        ));
    }

    let has_phones: Option<String> = conn
        .query_row(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='phones'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| AppError::from_rusqlite("Yedek tablo yapısı doğrulanamadı", e))
        .and_then(|name: String| Ok(Some(name)))
        .or_else(|err| {
            if err.category == ErrorCategory::Database
                && err
                    .detail
                    .as_deref()
                    .is_some_and(|d| d.contains("QueryReturnedNoRows"))
            {
                Ok(None)
            } else {
                Err(err)
            }
        })?;

    if has_phones.is_none() {
        return Err(AppError::corruption(
            "INVALID_BACKUP_SCHEMA",
            "Seçilen dosya geçerli bir CepCenter veritabanı yedeği değil",
            Some(path.display().to_string()),
        ));
    }

    let version: i32 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| AppError::from_rusqlite("Yedek şema sürümü okunamadı", e))?;

    if version > max_supported_version {
        return Err(AppError::migration(
            "BACKUP_NEWER_SCHEMA",
            format!(
                "Yedek daha yeni bir uygulama sürümüne ait (şema v{version} > desteklenen v{max_supported_version}). Lütfen uygulamayı güncelleyin."
            ),
            None,
        ));
    }

    Ok(version)
}

fn next_unique_backup_path(backup_dir: &Path, stem: &str) -> PathBuf {
    let primary = backup_dir.join(format!("{stem}.db"));
    if !primary.exists() {
        return primary;
    }
    for idx in 1..=1000 {
        let candidate = backup_dir.join(format!("{stem}_{idx}.db"));
        if !candidate.exists() {
            return candidate;
        }
    }
    backup_dir.join(format!("{stem}_{}.db", unix_secs_now()))
}

fn unix_secs_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn create_backup(
    conn: &Connection,
    backup_dir: &Path,
    kind: &str,
    custom_stem: Option<&str>,
) -> Result<BackupInfo, AppError> {
    fs::create_dir_all(backup_dir)
        .map_err(|e| AppError::from_io("Yedek klasörü oluşturulamadı", e))?;

    let stem = match custom_stem {
        Some(s) => s.to_string(),
        None => {
            let ts = local_timestamp_str(conn)?;
            format!("{kind}_{ts}")
        }
    };

    let final_path = next_unique_backup_path(backup_dir, &stem);
    let file_name = final_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AppError::internal("BACKUP_NAME", "Yedek dosya adı oluşturulamadı", None))?
        .to_string();

    validate_backup_filename(&file_name)?;

    let tmp_path = backup_dir.join(format!(".tmp_{file_name}"));
    if tmp_path.exists() {
        let _ = fs::remove_file(&tmp_path);
    }

    let tmp_str = tmp_path.to_string_lossy().into_owned();
    if let Err(err) = conn.execute("VACUUM INTO ?1", params![tmp_str]) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AppError::from_rusqlite("Yedek alınamadı (VACUUM INTO)", err));
    }

    if let Err(err) = verify_backup_file(&tmp_path, crate::db::CURRENT_SCHEMA_VERSION) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, &final_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AppError::from_io("Yedek dosyası kaydedilemedi", err));
    }

    prune_old_backups(backup_dir);

    let meta = fs::metadata(&final_path)
        .map_err(|e| AppError::from_io("Yedek dosya bilgisi okunamadı", e))?;

    let created_at = extract_created_at(&file_name, meta.modified().ok());
    log::info!(
        "Yedek alındı: {} ({} bayt, tür={})",
        file_name,
        meta.len(),
        kind
    );

    Ok(BackupInfo {
        file_name,
        file_path: final_path.to_string_lossy().into_owned(),
        kind: kind.to_string(),
        size_bytes: meta.len(),
        created_at,
    })
}

pub fn ensure_daily_backup(
    conn: &Connection,
    backup_dir: &Path,
) -> Result<Option<BackupInfo>, AppError> {
    let today = local_date_str(conn)?;
    let stem = format!("auto_{today}");
    let target = backup_dir.join(format!("{stem}.db"));
    if target.exists() {
        return Ok(None);
    }
    let info = create_backup(conn, backup_dir, "auto", Some(&stem))?;
    Ok(Some(info))
}

pub fn create_pre_migration_backup(
    conn: &Connection,
    backup_dir: &Path,
    from_ver: i32,
    to_ver: i32,
) -> Result<BackupInfo, AppError> {
    let ts = local_timestamp_str(conn)?;
    let stem = format!("pre_migration_v{from_ver}_to_v{to_ver}_{ts}");
    create_backup(conn, backup_dir, "pre_migration", Some(&stem))
}

pub fn create_pre_restore_backup(
    conn: &Connection,
    backup_dir: &Path,
) -> Result<BackupInfo, AppError> {
    create_backup(conn, backup_dir, "pre_restore", None)
}

fn infer_backup_kind(file_name: &str) -> &'static str {
    if file_name.starts_with("auto_") {
        "auto"
    } else if file_name.starts_with("manual_") {
        "manual"
    } else if file_name.starts_with("pre_migration_") {
        "pre_migration"
    } else if file_name.starts_with("pre_restore_") {
        "pre_restore"
    } else if file_name.starts_with("shutdown_") {
        "shutdown"
    } else {
        "manual"
    }
}

fn format_system_time(st: SystemTime) -> String {
    let secs = st
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // Civil calendar calculation from Unix days (UTC fallback)
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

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

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}:{second:02}")
}

fn extract_created_at(file_name: &str, modified: Option<SystemTime>) -> String {
    let stem = file_name.strip_suffix(".db").unwrap_or(file_name);
    let bytes = stem.as_bytes();
    // Look for YYYY-MM-DD_HH-MM-SS or YYYY-MM-DD inside stem
    if bytes.len() >= 19 {
        for start in 0..=bytes.len() - 19 {
            let s = &bytes[start..start + 19];
            if s[0..4].iter().all(u8::is_ascii_digit)
                && s[4] == b'-'
                && s[5..7].iter().all(u8::is_ascii_digit)
                && s[7] == b'-'
                && s[8..10].iter().all(u8::is_ascii_digit)
                && s[10] == b'_'
                && s[11..13].iter().all(u8::is_ascii_digit)
                && s[13] == b'-'
                && s[14..16].iter().all(u8::is_ascii_digit)
                && s[16] == b'-'
                && s[17..19].iter().all(u8::is_ascii_digit)
            {
                let date = std::str::from_utf8(&s[0..10]).unwrap_or("");
                let hh = std::str::from_utf8(&s[11..13]).unwrap_or("");
                let mm = std::str::from_utf8(&s[14..16]).unwrap_or("");
                let ss = std::str::from_utf8(&s[17..19]).unwrap_or("");
                return format!("{date} {hh}:{mm}:{ss}");
            }
        }
    }
    if bytes.len() >= 10 {
        for start in 0..=bytes.len() - 10 {
            let s = &bytes[start..start + 10];
            if s[0..4].iter().all(u8::is_ascii_digit)
                && s[4] == b'-'
                && s[5..7].iter().all(u8::is_ascii_digit)
                && s[7] == b'-'
                && s[8..10].iter().all(u8::is_ascii_digit)
            {
                return std::str::from_utf8(s).unwrap_or("").to_string();
            }
        }
    }
    modified
        .map(format_system_time)
        .unwrap_or_else(|| "-".to_string())
}

pub fn list_backups(backup_dir: &Path) -> Result<Vec<BackupInfo>, AppError> {
    if !backup_dir.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(backup_dir)
        .map_err(|e| AppError::from_io("Yedek klasörü okunamadı", e))?;

    let mut items: Vec<(u128, BackupInfo)> = Vec::new();
    for entry_res in entries {
        let entry = match entry_res {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
            continue;
        };
        if file_name.starts_with('.') || !file_name.ends_with(".db") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified = meta.modified().ok();
        let sort_key = modified
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let created_at = extract_created_at(&file_name, modified);
        let kind = infer_backup_kind(&file_name).to_string();
        items.push((
            sort_key,
            BackupInfo {
                file_name,
                file_path: path.to_string_lossy().into_owned(),
                kind,
                size_bytes: meta.len(),
                created_at,
            },
        ));
    }

    items.sort_by_key(|item| (Reverse(item.0), Reverse(item.1.file_name.clone())));
    Ok(items.into_iter().map(|(_, info)| info).collect())
}

fn prune_old_backups(backup_dir: &Path) {
    let Ok(backups) = list_backups(backup_dir) else {
        return;
    };

    let limits = [
        ("auto", 30usize),
        ("manual", 20usize),
        ("pre_migration", 10usize),
        ("pre_restore", 10usize),
        ("shutdown", 10usize),
    ];

    for (kind, keep) in limits {
        let matching: Vec<&BackupInfo> = backups.iter().filter(|b| b.kind == kind).collect();
        for old in matching.into_iter().skip(keep) {
            if let Err(err) = fs::remove_file(&old.file_path) {
                log::warn!("Eski yedek silinemedi ({}): {err}", old.file_name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_filename_validation_blocks_path_traversal() {
        assert!(validate_backup_filename("manual_2026-12-02_12-00-00.db").is_ok());
        assert!(validate_backup_filename("").is_err());
        assert!(validate_backup_filename("../secret.db").is_err());
        assert!(validate_backup_filename("sub/backup.db").is_err());
        assert!(validate_backup_filename("sub\\backup.db").is_err());
        assert!(validate_backup_filename(".hidden.db").is_err());
        assert!(validate_backup_filename("backup.txt").is_err());
    }
}
