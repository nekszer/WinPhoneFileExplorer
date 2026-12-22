use crate::error::AppError;
use crate::model::{Entry, EntryKind};
use crate::names::split_stem_ext;
use std::fs::{self, Metadata};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn epoch_ms(t: Option<SystemTime>) -> Option<u64> {
    t.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
}

#[allow(unused_variables)]
pub fn is_hidden(path: &Path, meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
        let attrs = meta.file_attributes();
        (attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)) != 0
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        path.file_name()
            .map(|n| n.to_string_lossy().starts_with('.'))
            .unwrap_or(false)
    }
}

pub fn is_read_only(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        (meta.file_attributes() & 0x1) != 0
    }
    #[cfg(not(windows))]
    {
        meta.permissions().readonly()
    }
}

pub fn entry_from_metadata(path: &Path, meta: &Metadata) -> Entry {
    let ft = meta.file_type();
    let kind = if ft.is_symlink() {
        EntryKind::Symlink
    } else if ft.is_dir() {
        EntryKind::Folder
    } else if ft.is_file() {
        EntryKind::File
    } else {
        EntryKind::Other
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    let extension = if kind == EntryKind::File {
        let (_, ext) = split_stem_ext(&name);
        let trimmed = ext.trim_start_matches('.');
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_lowercase())
        }
    } else {
        None
    };
    Entry {
        path: path.to_string_lossy().to_string(),
        name,
        kind,
        size_bytes: if kind == EntryKind::File || kind == EntryKind::Symlink {
            meta.len()
        } else {
            0
        },
        modified_ms: epoch_ms(meta.modified().ok()),
        created_ms: epoch_ms(meta.created().ok()),
        extension,
        is_hidden: is_hidden(path, meta),
        is_read_only: is_read_only(meta),
        can_open: matches!(kind, EntryKind::File | EntryKind::Other),
    }
}

pub fn entry_from_path(path: &Path) -> Result<Entry, AppError> {
    let meta = fs::symlink_metadata(path).map_err(|e| AppError::from_io(&e, path))?;
    Ok(entry_from_metadata(path, &meta))
}
