use crate::error::AppError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    Folder,
    File,
    Symlink,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Ruta absoluta opaca para el frontend.
    pub path: String,
    pub name: String,
    pub kind: EntryKind,
    /// Bytes (0 para carpetas).
    pub size_bytes: u64,
    /// Epoch ms UTC.
    pub modified_ms: Option<u64>,
    pub created_ms: Option<u64>,
    pub extension: Option<String>,
    pub is_hidden: bool,
    pub is_read_only: bool,
    pub can_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VolumeKind {
    Internal,
    SdCard,
    Fixed,
    Removable,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeInfo {
    pub id: String,
    pub mount_path: String,
    pub label: String,
    pub kind: VolumeKind,
    pub total_bytes: Option<u64>,
    pub free_bytes: Option<u64>,
    pub is_ready: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownLocation {
    pub id: String,
    /// Clave i18n (p. ej. "known.documents").
    pub title_key: String,
    pub path: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathSegment {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathResolution {
    pub kind: String, // "folder" | "file"
    pub path: String,
    pub parent_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathSuggestion {
    pub path: String,
    pub label: String,
    pub kind: String, // "history" | "folder"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveEntry {
    /// Ruta relativa dentro del archivo, con '/' como separador.
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified_ms: Option<u64>,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveListing {
    /// "ZIP", "RAR", "7Z" o "ISO9660".
    pub format: String,
    pub entries: Vec<ArchiveEntry>,
    pub total_entries: usize,
    pub total_bytes: u64,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteResult {
    pub deleted: Vec<String>,
    pub failed: Vec<OpErrorItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpErrorItem {
    pub path: String,
    pub message: String,
    pub code: crate::error::ErrorCode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryProperties {
    pub name: String,
    pub path: String,
    pub parent_path: String,
    pub kind: EntryKind,
    pub size_bytes: u64,
    pub modified_ms: Option<u64>,
    pub created_ms: Option<u64>,
    pub is_read_only: bool,
    pub is_hidden: bool,
    pub extension: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderProperties {
    pub item_count: u64,
    pub folder_count: u64,
    pub file_count: u64,
    pub size_bytes: u64,
    pub skipped: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSummary {
    pub operation: String, // "copy" | "move"
    pub copied: usize,
    pub moved: usize,
    pub skipped: usize,
    pub failed: usize,
    pub errors: Vec<OpErrorItem>,
    pub cancelled: bool,
}

impl JobSummary {
    pub fn new(operation: &str) -> Self {
        Self {
            operation: operation.to_string(),
            copied: 0,
            moved: 0,
            skipped: 0,
            failed: 0,
            errors: Vec::new(),
            cancelled: false,
        }
    }

    pub fn push_error(&mut self, path: &std::path::Path, error: &AppError) {
        self.failed += 1;
        self.errors.push(OpErrorItem {
            path: path.display().to_string(),
            message: error.message.clone(),
            code: error.code,
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictDecision {
    Replace,
    KeepBoth,
    Skip,
    Cancel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictInfo {
    pub source_path: String,
    pub target_path: String,
    pub is_dir: bool,
}

/// Eventos de listado enviados por `Channel` al frontend.
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ListEvent {
    Started {
        listing_id: u64,
        path: String,
        segments: Vec<PathSegment>,
    },
    Batch {
        listing_id: u64,
        entries: Vec<Entry>,
    },
    Done {
        listing_id: u64,
        total: usize,
    },
    Error {
        listing_id: u64,
        error: AppError,
    },
    Cancelled {
        listing_id: u64,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SearchEvent {
    Started {
        search_id: u64,
        root_path: String,
        query: String,
    },
    Batch {
        search_id: u64,
        entries: Vec<Entry>,
    },
    Done {
        search_id: u64,
        total: usize,
        truncated: bool,
        skipped_dirs: u64,
    },
    Error {
        search_id: u64,
        error: AppError,
    },
    Cancelled {
        search_id: u64,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JobEvent {
    Scanning {
        job_id: u64,
        operation: String,
        total_items: u64,
        total_bytes: u64,
    },
    Progress {
        job_id: u64,
        operation: String,
        done_items: u64,
        total_items: u64,
        done_bytes: u64,
        total_bytes: u64,
        current_path: Option<String>,
    },
    Conflict {
        job_id: u64,
        conflict_id: u64,
        source_path: String,
        target_path: String,
        is_dir: bool,
    },
    Done {
        job_id: u64,
        summary: JobSummary,
    },
    Failed {
        job_id: u64,
        error: AppError,
    },
}
