use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use wm_core::error::{AppError, ErrorCode};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkLocation {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomIconConfig {
    /// "drive:C:" para unidades o "network:<id>" para ubicaciones de red.
    pub target: String,
    /// "builtin:<nombre>" o "file:<ruta absoluta a .ico>"
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub schema_version: u32,
    pub theme: String,
    pub show_hidden: bool,
    pub show_extensions: bool,
    pub default_view: String,
    pub sort_key: String,
    pub sort_direction: String,
    pub ui_style: String,
    pub accent_color: String,
    pub network_locations: Vec<NetworkLocation>,
    pub custom_icons: Vec<CustomIconConfig>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            theme: "system".to_string(),
            show_hidden: false,
            show_extensions: true,
            default_view: "list".to_string(),
            sort_key: "name".to_string(),
            sort_direction: "asc".to_string(),
            ui_style: "w10m".to_string(),
            accent_color: "system".to_string(),
            network_locations: Vec::new(),
            custom_icons: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub theme: Option<String>,
    pub show_hidden: Option<bool>,
    pub show_extensions: Option<bool>,
    pub default_view: Option<String>,
    pub sort_key: Option<String>,
    pub sort_direction: Option<String>,
    pub ui_style: Option<String>,
    pub accent_color: Option<String>,
    pub network_locations: Option<Vec<NetworkLocation>>,
    pub custom_icons: Option<Vec<CustomIconConfig>>,
}

impl Settings {
    pub fn apply_patch(&mut self, patch: &SettingsPatch) -> Result<(), AppError> {
        if let Some(theme) = &patch.theme {
            if !matches!(theme.as_str(), "system" | "dark" | "light") {
                return Err(AppError::new(ErrorCode::InvalidName, "Tema no válido."));
            }
            self.theme = theme.clone();
        }
        if let Some(show_hidden) = patch.show_hidden {
            self.show_hidden = show_hidden;
        }
        if let Some(show_extensions) = patch.show_extensions {
            self.show_extensions = show_extensions;
        }
        if let Some(view) = &patch.default_view {
            if !matches!(
                view.as_str(),
                "list"
                    | "grid"
                    | "icons-xl"
                    | "icons-lg"
                    | "icons-md"
                    | "icons-sm"
                    | "details"
                    | "tiles"
                    | "content"
            ) {
                return Err(AppError::new(ErrorCode::InvalidName, "Vista no válida."));
            }
            self.default_view = view.clone();
        }
        if let Some(sort_key) = &patch.sort_key {
            if !matches!(sort_key.as_str(), "name" | "dateModified" | "size" | "type") {
                return Err(AppError::new(
                    ErrorCode::InvalidName,
                    "Criterio de orden no válido.",
                ));
            }
            self.sort_key = sort_key.clone();
        }
        if let Some(dir) = &patch.sort_direction {
            if !matches!(dir.as_str(), "asc" | "desc") {
                return Err(AppError::new(
                    ErrorCode::InvalidName,
                    "Dirección de orden no válida.",
                ));
            }
            self.sort_direction = dir.clone();
        }
        if let Some(style) = &patch.ui_style {
            if !matches!(style.as_str(), "w10m" | "fluent") {
                return Err(AppError::new(
                    ErrorCode::InvalidName,
                    "Estilo visual no válido.",
                ));
            }
            self.ui_style = style.clone();
        }
        if let Some(accent) = &patch.accent_color {
            let a = accent.trim();
            let valid_hex =
                a.len() == 7 && a.starts_with('#') && a[1..].chars().all(|c| c.is_ascii_hexdigit());
            if !(a == "system" || valid_hex) {
                return Err(AppError::new(
                    ErrorCode::InvalidName,
                    "Color de acento no válido.",
                ));
            }
            self.accent_color = if a == "system" {
                "system".to_string()
            } else {
                a.to_uppercase()
            };
        }
        if let Some(locations) = &patch.network_locations {
            let mut seen: Vec<String> = Vec::new();
            let mut clean: Vec<NetworkLocation> = Vec::new();
            for loc in locations {
                let path = loc.path.trim().to_string();
                if path.is_empty() || path.contains('\0') {
                    return Err(AppError::new(
                        ErrorCode::InvalidName,
                        "La ruta de red no es válida.",
                    ));
                }
                let normalized = path.replace('/', "\\").to_lowercase();
                if seen.contains(&normalized) {
                    continue;
                }
                // Aceptar rutas UNC (\\servidor\recurso) o rutas absolutas locales/montadas.
                if !(path.starts_with("\\\\") || Path::new(&path).is_absolute()) {
                    return Err(AppError::new(
                        ErrorCode::InvalidName,
                        "La ruta de red debe ser una ruta UNC (\\\\servidor\\recurso) o absoluta.",
                    ));
                }
                seen.push(normalized);
                let name = if loc.name.trim().is_empty() {
                    Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.clone())
                } else {
                    loc.name.trim().to_string()
                };
                clean.push(NetworkLocation {
                    id: if loc.id.trim().is_empty() {
                        format!("net-{}", clean.len() + 1)
                    } else {
                        loc.id.clone()
                    },
                    name,
                    path,
                });
            }
            self.network_locations = clean;
        }
        if let Some(icons) = &patch.custom_icons {
            let mut clean: Vec<CustomIconConfig> = Vec::new();
            for cfg in icons {
                let target = cfg.target.trim().to_string();
                let icon = cfg.icon.trim().to_string();
                if target.is_empty() {
                    return Err(AppError::new(
                        ErrorCode::InvalidName,
                        "El destino del icono no es válido.",
                    ));
                }
                if icon.is_empty() {
                    continue;
                }
                if let Some(name) = icon.strip_prefix("builtin:") {
                    if name.is_empty()
                        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                    {
                        return Err(AppError::new(
                            ErrorCode::InvalidName,
                            "Icono integrado no válido.",
                        ));
                    }
                } else if let Some(path) = icon.strip_prefix("file:") {
                    if path.is_empty() || !Path::new(path).is_absolute() {
                        return Err(AppError::new(
                            ErrorCode::InvalidName,
                            "La ruta del archivo .ico debe ser absoluta.",
                        ));
                    }
                } else {
                    return Err(AppError::new(
                        ErrorCode::InvalidName,
                        "El icono debe ser integrado o un archivo .ico.",
                    ));
                }
                clean.retain(|c| c.target != target);
                clean.push(CustomIconConfig { target, icon });
            }
            self.custom_icons = clean;
        }
        self.schema_version = 1;
        Ok(())
    }
}

pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

pub fn load_settings(config_dir: &Path) -> Settings {
    let path = settings_path(config_dir);
    let Ok(text) = fs::read_to_string(&path) else {
        return Settings::default();
    };
    match serde_json::from_str::<Settings>(&text) {
        Ok(s) if s.schema_version == 1 => {
            let mut s = s;
            let _ = s.apply_patch(&SettingsPatch::default());
            s
        }
        _ => {
            let _ = fs::copy(&path, config_dir.join("settings.json.bak"));
            Settings::default()
        }
    }
}

pub fn save_settings(config_dir: &Path, settings: &Settings) -> Result<(), AppError> {
    fs::create_dir_all(config_dir).map_err(|e| AppError::from_io(&e, config_dir))?;
    let path = settings_path(config_dir);
    let tmp = config_dir.join(format!("settings.json.tmp-{}", std::process::id()));
    let data = serde_json::to_string_pretty(settings)
        .map_err(|e| AppError::io("No se pudieron guardar los ajustes.", e.to_string()))?;
    fs::write(&tmp, data).map_err(|e| AppError::from_io(&e, &tmp))?;
    if fs::rename(&tmp, &path).is_err() {
        let _ = fs::remove_file(&path);
        fs::rename(&tmp, &path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            AppError::from_io(&e, &path)
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_corruption() {
        let tmp = tempfile::tempdir().unwrap();
        let mut s = Settings::default();
        assert_eq!(s.theme, "system");
        s.apply_patch(&SettingsPatch {
            theme: Some("dark".into()),
            ui_style: Some("fluent".into()),
            network_locations: Some(vec![NetworkLocation {
                id: "net-1".into(),
                name: "Share".into(),
                path: r"\\server\share".into(),
            }]),
            custom_icons: Some(vec![
                CustomIconConfig {
                    target: "drive:C:".into(),
                    icon: "builtin:star".into(),
                },
                CustomIconConfig {
                    target: r"folder:c:\users\demo\docs".into(),
                    icon: r"file:C:\icons\folder.ico".into(),
                },
            ]),
            ..Default::default()
        })
        .unwrap();
        save_settings(tmp.path(), &s).unwrap();
        let mut loaded = load_settings(tmp.path());
        assert_eq!(loaded.theme, "dark");
        assert_eq!(loaded.ui_style, "fluent");
        assert_eq!(loaded.network_locations.len(), 1);
        assert_eq!(loaded.custom_icons.len(), 2);
        assert_eq!(loaded.custom_icons[0].target, "drive:C:");
        assert_eq!(loaded.custom_icons[1].icon, r"file:C:\icons\folder.ico");
        assert!(loaded.show_extensions);
        assert!(loaded
            .apply_patch(&SettingsPatch {
                theme: Some("neon".into()),
                ..Default::default()
            })
            .is_err());

        fs::write(settings_path(tmp.path()), "{not json").unwrap();
        let loaded = load_settings(tmp.path());
        assert_eq!(loaded.theme, "system");
        assert!(tmp.path().join("settings.json.bak").exists());
    }

    #[test]
    fn validates_network_locations_and_ui_style() {
        let mut s = Settings::default();
        assert_eq!(s.ui_style, "w10m");
        s.apply_patch(&SettingsPatch {
            ui_style: Some("fluent".into()),
            accent_color: Some("#0078d7".into()),
            network_locations: Some(vec![NetworkLocation {
                id: "net-1".into(),
                name: "Share".into(),
                path: r"\\server\share".into(),
            }]),
            custom_icons: Some(vec![
                CustomIconConfig {
                    target: "drive:C:".into(),
                    icon: "builtin:star".into(),
                },
                CustomIconConfig {
                    target: r"folder:c:\users\demo\docs".into(),
                    icon: r"file:C:\icons\folder.ico".into(),
                },
            ]),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(s.ui_style, "fluent");
        assert_eq!(s.accent_color, "#0078D7");
        assert_eq!(s.network_locations.len(), 1);
        assert_eq!(s.custom_icons.len(), 2);
        assert!(s
            .apply_patch(&SettingsPatch {
                ui_style: Some("other".into()),
                ..Default::default()
            })
            .is_err());
        assert!(s
            .apply_patch(&SettingsPatch {
                accent_color: Some("nope".into()),
                ..Default::default()
            })
            .is_err());
        assert!(s
            .apply_patch(&SettingsPatch {
                network_locations: Some(vec![NetworkLocation {
                    id: "x".into(),
                    name: "bad".into(),
                    path: "not-a-network-path".into(),
                }]),
                ..Default::default()
            })
            .is_err());
    }
}
