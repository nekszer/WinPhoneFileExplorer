use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    NotFound,
    PermissionDenied,
    InvalidName,
    AlreadyExists,
    Conflict,
    Busy,
    Io,
    Unsupported,
    Cancelled,
    OutOfSpace,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
        }
    }

    pub fn with_detail(
        code: ErrorCode,
        message: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            detail: Some(detail.into()),
        }
    }

    pub fn not_found(path: &Path) -> Self {
        Self::with_detail(
            ErrorCode::NotFound,
            "La carpeta o el archivo ya no existe.",
            path.display().to_string(),
        )
    }

    pub fn permission_denied(path: &Path) -> Self {
        Self::with_detail(
            ErrorCode::PermissionDenied,
            "No tienes permiso para acceder a esta ubicación.",
            path.display().to_string(),
        )
    }

    pub fn invalid_name(detail: impl Into<String>) -> Self {
        Self::with_detail(ErrorCode::InvalidName, "El nombre no es válido.", detail)
    }

    pub fn already_exists(path: &Path) -> Self {
        Self::with_detail(
            ErrorCode::AlreadyExists,
            "Ya existe un elemento con ese nombre.",
            path.display().to_string(),
        )
    }

    pub fn unsupported(detail: impl Into<String>) -> Self {
        Self::with_detail(
            ErrorCode::Unsupported,
            "Esta operación no es compatible en este dispositivo.",
            detail,
        )
    }

    pub fn cancelled() -> Self {
        Self::new(ErrorCode::Cancelled, "Operación cancelada.")
    }

    pub fn io(message: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::with_detail(ErrorCode::Io, message, detail)
    }

    pub fn from_io(err: &std::io::Error, path: &Path) -> Self {
        use std::io::ErrorKind;
        let code = match err.kind() {
            ErrorKind::NotFound => ErrorCode::NotFound,
            ErrorKind::PermissionDenied => ErrorCode::PermissionDenied,
            ErrorKind::AlreadyExists => ErrorCode::AlreadyExists,
            ErrorKind::InvalidInput | ErrorKind::InvalidFilename => ErrorCode::InvalidName,
            ErrorKind::StorageFull => ErrorCode::OutOfSpace,
            _ => {
                if let Some(raw) = err.raw_os_error() {
                    // Windows: ERROR_ACCESS_DENIED=5, ERROR_SHARING_VIOLATION=32, ERROR_LOCK_VIOLATION=33, ERROR_DISK_FULL=112
                    match raw {
                        5 => ErrorCode::PermissionDenied,
                        32 | 33 => ErrorCode::Busy,
                        112 => ErrorCode::OutOfSpace,
                        _ => ErrorCode::Io,
                    }
                } else {
                    ErrorCode::Io
                }
            }
        };
        let message = match code {
            ErrorCode::NotFound => "La carpeta o el archivo ya no existe.".to_string(),
            ErrorCode::PermissionDenied => {
                "No tienes permiso para acceder a esta ubicación.".to_string()
            }
            ErrorCode::AlreadyExists => "Ya existe un elemento con ese nombre.".to_string(),
            ErrorCode::InvalidName => "El nombre no es válido.".to_string(),
            ErrorCode::Busy => "El elemento está en uso por otra aplicación.".to_string(),
            ErrorCode::OutOfSpace => "No hay suficiente espacio disponible.".to_string(),
            _ => "Ocurrió un error al acceder a esta ubicación.".to_string(),
        };
        Self::with_detail(code, message, format!("{}: {}", path.display(), err))
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        let path = Path::new("");
        Self::from_io(&err, path)
    }
}
