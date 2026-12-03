use std::fmt;
use std::io;

use rusqlite::ErrorCode;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCategory {
    Database,
    DatabaseCorruption,
    DiskFull,
    PermissionDenied,
    Network,
    Validation,
    NotFound,
    Migration,
    Io,
    Internal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub category: ErrorCategory,
    pub code: String,
    pub message: String,
    pub detail: Option<String>,
}

impl AppError {
    pub fn new(
        category: ErrorCategory,
        code: impl Into<String>,
        message: impl Into<String>,
        detail: Option<String>,
    ) -> Self {
        Self {
            category,
            code: code.into(),
            message: message.into(),
            detail,
        }
    }

    pub fn validation(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(ErrorCategory::Validation, code, message, None)
    }

    pub fn not_found(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(ErrorCategory::NotFound, code, message, None)
    }

    pub fn database(
        code: impl Into<String>,
        message: impl Into<String>,
        detail: Option<String>,
    ) -> Self {
        Self::new(ErrorCategory::Database, code, message, detail)
    }

    pub fn corruption(
        code: impl Into<String>,
        message: impl Into<String>,
        detail: Option<String>,
    ) -> Self {
        Self::new(ErrorCategory::DatabaseCorruption, code, message, detail)
    }

    pub fn disk_full(message: impl Into<String>, detail: Option<String>) -> Self {
        Self::new(ErrorCategory::DiskFull, "DISK_FULL", message, detail)
    }

    pub fn permission_denied(message: impl Into<String>, detail: Option<String>) -> Self {
        Self::new(
            ErrorCategory::PermissionDenied,
            "PERMISSION_DENIED",
            message,
            detail,
        )
    }

    pub fn network(
        code: impl Into<String>,
        message: impl Into<String>,
        detail: Option<String>,
    ) -> Self {
        Self::new(ErrorCategory::Network, code, message, detail)
    }

    pub fn migration(
        code: impl Into<String>,
        message: impl Into<String>,
        detail: Option<String>,
    ) -> Self {
        Self::new(ErrorCategory::Migration, code, message, detail)
    }

    pub fn io(
        code: impl Into<String>,
        message: impl Into<String>,
        detail: Option<String>,
    ) -> Self {
        Self::new(ErrorCategory::Io, code, message, detail)
    }

    pub fn internal(
        code: impl Into<String>,
        message: impl Into<String>,
        detail: Option<String>,
    ) -> Self {
        Self::new(ErrorCategory::Internal, code, message, detail)
    }

    pub fn from_io(context: &str, err: io::Error) -> Self {
        let raw = err.raw_os_error();
        let detail = Some(format!("{context}: {err}"));

        if err.kind() == io::ErrorKind::StorageFull || matches!(raw, Some(28) | Some(112)) {
            return Self::disk_full(
                "Disk alanı dolu. Lütfen yer açıp tekrar deneyin.",
                detail,
            );
        }

        if err.kind() == io::ErrorKind::PermissionDenied
            || matches!(raw, Some(13) | Some(1) | Some(5))
        {
            return Self::permission_denied(
                "Dosya veya klasör erişim izni reddedildi.",
                detail,
            );
        }

        if err.kind() == io::ErrorKind::NotFound {
            return Self::new(
                ErrorCategory::NotFound,
                "FILE_NOT_FOUND",
                format!("{context}: Dosya veya klasör bulunamadı"),
                detail,
            );
        }

        if matches!(
            err.kind(),
            io::ErrorKind::TimedOut
                | io::ErrorKind::ConnectionRefused
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::ConnectionAborted
                | io::ErrorKind::NotConnected
                | io::ErrorKind::AddrNotAvailable
                | io::ErrorKind::AddrInUse
        ) {
            return Self::network(
                "NETWORK_ERROR",
                "Ağ bağlantısı hatası oluştu.",
                detail,
            );
        }

        Self::io("IO_ERROR", format!("{context}: {err}"), detail)
    }

    pub fn from_rusqlite(context: &str, err: rusqlite::Error) -> Self {
        let raw_msg = err.to_string();
        let lower = raw_msg.to_ascii_lowercase();
        let detail = Some(format!("{context}: {raw_msg}"));

        if let Some(code) = err.sqlite_error_code() {
            match code {
                ErrorCode::DiskFull => {
                    return Self::disk_full(
                        "Disk alanı dolu olduğu için veritabanı işlemi tamamlanamadı.",
                        detail,
                    );
                }
                ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase => {
                    return Self::corruption(
                        "DB_CORRUPTED",
                        "Veritabanı dosyasında bozulma tespit edildi. Veri kaybını önlemek için dosya üzerine yazılmadı.",
                        detail,
                    );
                }
                ErrorCode::ReadOnly | ErrorCode::PermissionDenied => {
                    return Self::permission_denied(
                        "Veritabanı dosyasına yazma izni yok veya salt okunur.",
                        detail,
                    );
                }
                ErrorCode::CannotOpen => {
                    if lower.contains("permission")
                        || lower.contains("readonly")
                        || lower.contains("denied")
                        || lower.contains("access")
                    {
                        return Self::permission_denied(
                            "Veritabanı dosyası açılamadı: erişim izni reddedildi.",
                            detail,
                        );
                    }
                    return Self::database(
                        "DB_CANNOT_OPEN",
                        format!("{context}: Veritabanı açılamadı"),
                        detail,
                    );
                }
                ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked => {
                    return Self::database(
                        "DB_BUSY",
                        "Veritabanı şu an meşgul, lütfen tekrar deneyin.",
                        detail,
                    );
                }
                ErrorCode::ConstraintViolation => {
                    return Self::classify_constraint(context, &raw_msg, detail);
                }
                _ => {}
            }
        }

        if lower.contains("unique constraint failed") || lower.contains("idx_phones_imei_in_stock")
        {
            return Self::validation(
                "DUPLICATE_IMEI",
                "Bu IMEI numarası zaten aktif stokta kayıtlı",
            );
        }
        if lower.contains("check constraint failed") || lower.contains("constraint failed") {
            return Self::classify_constraint(context, &raw_msg, detail);
        }
        if lower.contains("database disk image is malformed")
            || lower.contains("file is not a database")
        {
            return Self::corruption(
                "DB_CORRUPTED",
                "Veritabanı dosyası bozulmuş görünüyor. Dosya üzerine yazılmadı.",
                detail,
            );
        }
        if lower.contains("database or disk is full") {
            return Self::disk_full(
                "Disk alanı dolu olduğu için veritabanı işlemi tamamlanamadı.",
                detail,
            );
        }
        if lower.contains("readonly") || lower.contains("attempt to write a readonly database") {
            return Self::permission_denied(
                "Veritabanı salt okunur durumda, yazma yapılamıyor.",
                detail,
            );
        }
        if lower.contains("timed out")
            || lower.contains("network")
            || lower.contains("connection refused")
        {
            return Self::network("NETWORK_ERROR", "Ağ bağlantısı hatası oluştu.", detail);
        }

        Self::database("DB_ERROR", format!("{context}: {raw_msg}"), detail)
    }

    fn classify_constraint(context: &str, raw_msg: &str, detail: Option<String>) -> Self {
        if raw_msg.contains("UNIQUE constraint failed")
            || raw_msg.contains("idx_phones_imei_in_stock")
        {
            return Self::validation(
                "DUPLICATE_IMEI",
                "Bu IMEI numarası zaten aktif stokta kayıtlı",
            );
        }
        if raw_msg.contains("CHECK constraint failed") {
            return Self::new(
                ErrorCategory::Validation,
                "INTEGRITY_VIOLATION",
                "Veri bütünlüğü kuralı ihlal edildi",
                detail,
            );
        }
        if let Some(sqlite_err_msg) = raw_msg.split(':').next_back() {
            let trimmed = sqlite_err_msg.trim();
            if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("abort due to constraint violation") {
                return Self::new(
                    ErrorCategory::Validation,
                    "INTEGRITY_VIOLATION",
                    trimmed.to_string(),
                    detail,
                );
            }
        }
        Self::new(
            ErrorCategory::Validation,
            "INTEGRITY_VIOLATION",
            format!("{context}: Veri bütünlüğü kuralı ihlal edildi"),
            detail,
        )
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{:?}:{}] {}", self.category, self.code, self.message)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_errors_map_to_expected_categories() {
        let disk_full = AppError::from_io(
            "Yedek yazma",
            io::Error::from_raw_os_error(28),
        );
        assert_eq!(disk_full.category, ErrorCategory::DiskFull);
        assert_eq!(disk_full.code, "DISK_FULL");

        let denied = AppError::from_io(
            "Dosya açma",
            io::Error::new(io::ErrorKind::PermissionDenied, "permission denied"),
        );
        assert_eq!(denied.category, ErrorCategory::PermissionDenied);

        let not_found = AppError::from_io(
            "Okuma",
            io::Error::new(io::ErrorKind::NotFound, "missing"),
        );
        assert_eq!(not_found.category, ErrorCategory::NotFound);

        let net = AppError::from_io(
            "Ağ",
            io::Error::new(io::ErrorKind::ConnectionRefused, "refused"),
        );
        assert_eq!(net.category, ErrorCategory::Network);
    }

    #[test]
    fn rusqlite_errors_map_to_expected_categories() {
        let corrupt = AppError::from_rusqlite(
            "Sorgu",
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT),
                Some("database disk image is malformed".to_string()),
            ),
        );
        assert_eq!(corrupt.category, ErrorCategory::DatabaseCorruption);

        let full = AppError::from_rusqlite(
            "Yazma",
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
                Some("database or disk is full".to_string()),
            ),
        );
        assert_eq!(full.category, ErrorCategory::DiskFull);

        let readonly = AppError::from_rusqlite(
            "Yazma",
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_READONLY),
                Some("attempt to write a readonly database".to_string()),
            ),
        );
        assert_eq!(readonly.category, ErrorCategory::PermissionDenied);

        let busy = AppError::from_rusqlite(
            "Yazma",
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                Some("database is locked".to_string()),
            ),
        );
        assert_eq!(busy.category, ErrorCategory::Database);
        assert_eq!(busy.code, "DB_BUSY");
    }
}
