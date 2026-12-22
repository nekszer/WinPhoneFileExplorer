use std::fs;
use std::path::{Path, PathBuf};
use wm_core::entry_util::{entry_from_metadata, entry_from_path};
use wm_core::error::AppError;
use wm_core::fs::FileSystemProvider;
use wm_core::model::{Entry, KnownLocation, VolumeInfo, VolumeKind};
use wm_core::names::{join_child, validate_name, NameStyle};

/// Proveedor de archivos para Android. Usa acceso directo al almacenamiento compartido
/// (la app solicita "All files access" en Android 11+; en versiones anteriores permisos clásicos).
pub struct AndroidFs;

impl AndroidFs {
    pub fn new() -> Self {
        Self
    }
}

impl Default for AndroidFs {
    fn default() -> Self {
        Self::new()
    }
}

fn style() -> NameStyle {
    NameStyle::Unix
}

pub fn primary_storage() -> PathBuf {
    PathBuf::from("/storage/emulated/0")
}

fn removable_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir("/storage") else {
        return out;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "emulated" || name == "self" || name == "runtime" || name == "sdcard0" {
            continue;
        }
        // Las tarjetas SD suelen tener un id tipo "1A2B-3C4D".
        if name.len() == 9 && name.as_bytes().get(4) == Some(&b'-') && path.is_dir() {
            out.push(path);
        }
    }
    out.sort();
    out
}

impl FileSystemProvider for AndroidFs {
    fn list_volumes(&self) -> Result<Vec<VolumeInfo>, AppError> {
        let mut out = vec![VolumeInfo {
            id: "storage-emulated-0".to_string(),
            mount_path: primary_storage().to_string_lossy().to_string(),
            label: "Almacenamiento interno".to_string(),
            kind: VolumeKind::Fixed,
            total_bytes: None,
            free_bytes: None,
            is_ready: true,
        }];
        for (idx, root) in removable_roots().into_iter().enumerate() {
            out.push(VolumeInfo {
                id: format!("storage-sd-{idx}"),
                mount_path: root.to_string_lossy().to_string(),
                label: "Tarjeta SD".to_string(),
                kind: VolumeKind::Removable,
                total_bytes: None,
                free_bytes: None,
                is_ready: true,
            });
        }
        Ok(out)
    }

    fn known_locations(&self) -> Result<Vec<KnownLocation>, AppError> {
        let root = primary_storage();
        let candidates: Vec<(&str, &str, PathBuf)> = vec![
            ("documents", "known.documents", root.join("Documents")),
            ("downloads", "known.downloads", root.join("Download")),
            ("pictures", "known.pictures", root.join("Pictures")),
            ("music", "known.music", root.join("Music")),
            ("videos", "known.videos", root.join("Movies")),
        ];
        let mut out = Vec::new();
        for (id, key, path) in candidates {
            if path.is_dir() {
                out.push(KnownLocation {
                    id: id.to_string(),
                    title_key: key.to_string(),
                    path: path.to_string_lossy().to_string(),
                    kind: "folder".to_string(),
                });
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
        if target.exists() {
            return Err(AppError::already_exists(&target));
        }
        fs::rename(path, &target).map_err(|e| AppError::from_io(&e, path))?;
        entry_from_path(&target)
    }

    fn delete(&self, path: &Path, to_trash: bool) -> Result<(), AppError> {
        if to_trash {
            return Err(AppError::unsupported(
                "En Android la eliminación es permanente.",
            ));
        }
        let m = fs::symlink_metadata(path).map_err(|e| AppError::from_io(&e, path))?;
        if m.is_dir() && !m.file_type().is_symlink() {
            fs::remove_dir_all(path).map_err(|e| AppError::from_io(&e, path))
        } else {
            fs::remove_file(path).map_err(|e| AppError::from_io(&e, path))
        }
    }

    fn open(&self, path: &Path) -> Result<(), AppError> {
        if !path.exists() {
            return Err(AppError::not_found(path));
        }
        Err(AppError::unsupported(
            "Abrir archivos con otra app en Android estará disponible en una próxima actualización.",
        ))
    }
}

/// Alterna el prefijo '.' como atributo de oculto en Android (sin atributos nativos de Windows).
pub fn set_hidden_attribute(path: &Path, hidden: bool) -> Result<(), AppError> {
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

pub fn system_accent_color() -> String {
    "#0078D7".to_string()
}
