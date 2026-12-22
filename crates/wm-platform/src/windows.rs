use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::Disks;
use wm_core::entry_util::{entry_from_metadata, entry_from_path};
use wm_core::error::AppError;
use wm_core::fs::FileSystemProvider;
use wm_core::model::{Entry, KnownLocation, VolumeInfo, VolumeKind};
use wm_core::names::{join_child, validate_name, NameStyle};

pub struct WindowsFs;

impl WindowsFs {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WindowsFs {
    fn default() -> Self {
        Self::new()
    }
}

fn style() -> NameStyle {
    if cfg!(windows) {
        NameStyle::Windows
    } else {
        NameStyle::Unix
    }
}

impl FileSystemProvider for WindowsFs {
    fn list_volumes(&self) -> Result<Vec<VolumeInfo>, AppError> {
        let Ok(disks) = Disks::new_with_refreshed_list() else {
            return Ok(Vec::new());
        };
        let mut volumes: Vec<VolumeInfo> = Vec::new();
        for disk in &disks {
            let mount = disk.mount_point().to_string_lossy().to_string();
            if mount.is_empty() {
                continue;
            }
            // En Windows interesan unidades con letra (C:\ etc.), no puntos de montaje internos.
            #[cfg(windows)]
            {
                let bytes = mount.as_bytes();
                if bytes.len() < 2 || bytes[1] != b':' {
                    continue;
                }
            }
            let is_ready = disk.total_space() > 0 || disk.available_space() > 0;
            if !is_ready {
                continue;
            }
            let mut label = disk.name().to_string_lossy().trim().to_string();
            if label.is_empty() {
                label = mount.trim_end_matches(['\\', '/']).to_string();
            }
            let id = mount.trim_end_matches(['\\', '/']).to_string();
            if volumes
                .iter()
                .any(|v| v.mount_path.eq_ignore_ascii_case(&mount))
            {
                continue;
            }
            let removable = disk.is_removable();
            let kind = if removable {
                VolumeKind::Removable
            } else {
                VolumeKind::Fixed
            };
            volumes.push(VolumeInfo {
                id,
                mount_path: mount,
                label,
                kind,
                total_bytes: Some(disk.total_space()),
                free_bytes: Some(disk.available_space()),
                is_ready,
            });
        }
        volumes.sort_by(|a, b| {
            a.mount_path
                .to_lowercase()
                .cmp(&b.mount_path.to_lowercase())
        });
        Ok(volumes)
    }

    fn known_locations(&self) -> Result<Vec<KnownLocation>, AppError> {
        let candidates: Vec<(&str, &str, Option<PathBuf>)> = vec![
            ("desktop", "known.desktop", dirs::desktop_dir()),
            ("documents", "known.documents", dirs::document_dir()),
            ("downloads", "known.downloads", dirs::download_dir()),
            ("music", "known.music", dirs::audio_dir()),
            ("pictures", "known.pictures", dirs::picture_dir()),
            ("videos", "known.videos", dirs::video_dir()),
        ];
        let mut out = Vec::new();
        for (id, key, opt) in candidates {
            if let Some(path) = opt {
                if path.is_dir() {
                    out.push(KnownLocation {
                        id: id.to_string(),
                        title_key: key.to_string(),
                        path: path.to_string_lossy().to_string(),
                        kind: "folder".to_string(),
                    });
                }
            }
        }
        Ok(out)
    }

    fn list_dir_stream(
        &self,
        path: &Path,
        show_hidden: bool,
        cancel: &wm_core::CancelFlag,
        on_batch: &mut dyn FnMut(Vec<Entry>),
    ) -> Result<usize, AppError> {
        let meta = fs::metadata(path).map_err(|e| AppError::from_io(&e, path))?;
        if !meta.is_dir() {
            return Err(AppError::invalid_name("La ruta no es una carpeta."));
        }
        let rd = fs::read_dir(path).map_err(|e| AppError::from_io(&e, path))?;
        let mut batch: Vec<Entry> = Vec::with_capacity(300);
        let mut total = 0usize;
        for entry in rd {
            if cancel.is_cancelled() {
                return Err(AppError::cancelled());
            }
            let Ok(entry) = entry else { continue };
            let p = entry.path();
            let Ok(m) = fs::symlink_metadata(&p) else {
                continue;
            };
            let entry_model = entry_from_metadata(&p, &m);
            if entry_model.is_hidden && !show_hidden {
                continue;
            }
            total += 1;
            batch.push(entry_model);
            if batch.len() >= 300 {
                on_batch(std::mem::take(&mut batch));
            }
        }
        if !batch.is_empty() {
            on_batch(batch);
        }
        Ok(total)
    }

    fn metadata(&self, path: &Path) -> Result<Entry, AppError> {
        entry_from_path(path)
    }

    fn create_folder(&self, parent: &Path, name: &str) -> Result<Entry, AppError> {
        let target = join_child(parent, name, style())?;
        if target.exists() {
            return Err(AppError::already_exists(&target));
        }
        let pmeta = fs::metadata(parent).map_err(|e| AppError::from_io(&e, parent))?;
        if !pmeta.is_dir() {
            return Err(AppError::invalid_name(
                "La ubicación actual no es una carpeta.",
            ));
        }
        fs::create_dir(&target).map_err(|e| AppError::from_io(&e, &target))?;
        entry_from_path(&target)
    }

    fn rename(&self, path: &Path, new_name: &str) -> Result<Entry, AppError> {
        let meta = fs::metadata(path).map_err(|e| AppError::from_io(&e, path))?;
        let _ = meta;
        let current_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .ok_or_else(|| AppError::invalid_name("No se puede renombrar una raíz."))?;
        validate_name(new_name, style())?;
        if new_name == current_name {
            return entry_from_path(path);
        }
        let parent = path
            .parent()
            .ok_or_else(|| AppError::invalid_name("No se puede renombrar una raíz."))?;
        let target = parent.join(new_name);
        let same_target =
            wm_core::ops::normalize_compare(&target) == wm_core::ops::normalize_compare(path);
        if target.exists() && !same_target {
            return Err(AppError::already_exists(&target));
        }
        if same_target {
            // Cambio solo de mayúsculas/minúsculas: pasar por temporal.
            let tmp = parent.join(format!(
                ".wm-rename-{}-{}",
                std::process::id(),
                rand_suffix()
            ));
            fs::rename(path, &tmp).map_err(|e| AppError::from_io(&e, path))?;
            match fs::rename(&tmp, &target) {
                Ok(()) => {}
                Err(e) => {
                    let _ = fs::rename(&tmp, path);
                    return Err(AppError::from_io(&e, &target));
                }
            }
        } else {
            fs::rename(path, &target).map_err(|e| AppError::from_io(&e, path))?;
        }
        entry_from_path(&target)
    }

    fn delete(&self, path: &Path, to_trash: bool) -> Result<(), AppError> {
        if to_trash {
            trash::delete(path).map_err(|e| {
                AppError::io(
                    "No se pudo mover a la Papelera de reciclaje.",
                    format!("{}: {}", path.display(), e),
                )
            })
        } else {
            let m = fs::symlink_metadata(path).map_err(|e| AppError::from_io(&e, path))?;
            if m.is_dir() && !m.file_type().is_symlink() {
                fs::remove_dir_all(path).map_err(|e| AppError::from_io(&e, path))
            } else {
                fs::remove_file(path).map_err(|e| AppError::from_io(&e, path))
            }
        }
    }

    fn open(&self, path: &Path) -> Result<(), AppError> {
        if !path.exists() {
            return Err(AppError::not_found(path));
        }
        open::that(path).map_err(|e| {
            AppError::io(
                "No se pudo abrir el archivo.",
                format!("{}: {}", path.display(), e),
            )
        })
    }
}

/// Activa o desactiva el atributo Oculto en Windows.
#[cfg(windows)]
pub fn set_hidden_attribute(path: &Path, hidden: bool) -> Result<(), AppError> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileAttributesW(lpFileName: *const u16) -> u32;
        fn SetFileAttributesW(lpFileName: *const u16, dwFileAttributes: u32) -> i32;
    }
    const INVALID_FILE_ATTRIBUTES: u32 = 0xFFFF_FFFF;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
    if attrs == INVALID_FILE_ATTRIBUTES {
        return Err(AppError::from_io(&std::io::Error::last_os_error(), path));
    }
    let new_attrs = if hidden {
        attrs | FILE_ATTRIBUTE_HIDDEN
    } else {
        attrs & !FILE_ATTRIBUTE_HIDDEN
    };
    let ok = unsafe { SetFileAttributesW(wide.as_ptr(), new_attrs) };
    if ok == 0 {
        return Err(AppError::from_io(&std::io::Error::last_os_error(), path));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn set_hidden_attribute(path: &Path, hidden: bool) -> Result<(), AppError> {
    // En sistemas tipo Unix el "oculto" es el prefijo '.'; se renombra el archivo.
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| AppError::unsupported("No se puede ocultar una raíz."))?;
    let parent = path
        .parent()
        .ok_or_else(|| AppError::unsupported("No se puede ocultar una raíz."))?;
    let target_name = if hidden {
        if name.starts_with('.') {
            name.clone()
        } else {
            format!(".{name}")
        }
    } else {
        name.trim_start_matches('.').to_string()
    };
    if target_name != name {
        let target = parent.join(&target_name);
        if target.exists() {
            return Err(AppError::already_exists(&target));
        }
        fs::rename(path, &target).map_err(|e| AppError::from_io(&e, path))?;
    }
    Ok(())
}

/// Devuelve el color de acento configurado en Windows (DWM) como #RRGGBB.
#[cfg(windows)]
pub fn system_accent_color() -> String {
    use std::ffi::c_void;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hkey: *mut c_void,
            lpsubkey: *const u16,
            lpvalue: *const u16,
            dwflags: u32,
            pdwtype: *mut u32,
            pvdata: *mut c_void,
            pcbdata: *mut u32,
        ) -> i32;
    }
    const HKEY_CURRENT_USER: usize = 0x8000_0001;
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let subkey = wide(r"Software\Microsoft\Windows\DWM");
    let value = wide("AccentColor");
    let mut data: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER as *mut c_void,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut c_void,
            &mut size,
        )
    };
    if rc == 0 && size >= 4 {
        // DWM guarda AccentColor como 0xAABBGGRR.
        let r = data & 0xFF;
        let g = (data >> 8) & 0xFF;
        let b = (data >> 16) & 0xFF;
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        "#0078D7".to_string()
    }
}

#[cfg(not(windows))]
pub fn system_accent_color() -> String {
    "#0078D7".to_string()
}

fn rand_suffix() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn lists_and_manages_temp_dir() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("a.txt"), b"hola").unwrap();
        fs::create_dir(tmp.path().join("sub")).unwrap();
        let fs_provider = WindowsFs::new();
        let cancel = wm_core::CancelFlag::new();
        let mut entries = Vec::new();
        let total = fs_provider
            .list_dir_stream(tmp.path(), false, &cancel, &mut |batch| {
                entries.extend(batch)
            })
            .unwrap();
        assert_eq!(total, 2);
        assert_eq!(entries.len(), 2);
        assert!(entries
            .iter()
            .any(|e| e.name == "sub" && e.kind == wm_core::model::EntryKind::Folder));

        let created = fs_provider.create_folder(tmp.path(), "nueva").unwrap();
        assert!(Path::new(&created.path).is_dir());
        let renamed = fs_provider
            .rename(Path::new(&created.path), "renombrada")
            .unwrap();
        assert_eq!(renamed.name, "renombrada");
        assert!(fs_provider
            .rename(Path::new(&renamed.path), "a.txt")
            .is_err());
    }

    #[test]
    #[cfg(windows)]
    fn hides_and_unhides_file() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("oculto.txt");
        fs::write(&file, b"x").unwrap();
        assert!(!entry_from_path(&file).unwrap().is_hidden);
        set_hidden_attribute(&file, true).unwrap();
        assert!(entry_from_path(&file).unwrap().is_hidden);
        set_hidden_attribute(&file, false).unwrap();
        assert!(!entry_from_path(&file).unwrap().is_hidden);
    }
}
