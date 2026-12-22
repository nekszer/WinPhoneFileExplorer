mod settings;

use serde::Serialize;
use settings::{load_settings, save_settings, Settings, SettingsPatch};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use wm_core::entry_util::entry_from_path;
use wm_core::error::{AppError, ErrorCode};
use wm_core::model::{
    ArchiveListing, ConflictDecision, ConflictInfo, DeleteResult, Entry, EntryProperties,
    FolderProperties, JobEvent, JobSummary, KnownLocation, ListEvent, PathResolution, PathSegment,
    PathSuggestion, SearchEvent, VolumeInfo,
};
use wm_core::ops::{
    self, copy_items, delete_entries as core_delete_entries, folder_properties, move_items,
    path_segments, search_items, validate_transfer, ConflictResolver, JobProgressInfo,
};
use wm_core::{CancelFlag, FileSystemProvider};
use wm_platform::thumbnails::{icon_data_url, thumbnail_data_url};
use wm_platform::WindowsFs;

pub struct AppState {
    pub fs: WindowsFs,
    next_id: AtomicU64,
    cancels: Mutex<HashMap<u64, CancelFlag>>,
    conflicts: Mutex<HashMap<u64, Sender<ConflictReply>>>,
    settings: Mutex<Settings>,
}

impl AppState {
    fn new() -> Self {
        Self {
            fs: WindowsFs::new(),
            next_id: AtomicU64::new(1),
            cancels: Mutex::new(HashMap::new()),
            conflicts: Mutex::new(HashMap::new()),
            settings: Mutex::new(Settings::default()),
        }
    }

    fn alloc_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, Copy)]
struct ConflictReply {
    conflict_id: u64,
    decision: ConflictDecision,
    apply_to_all: bool,
}

fn ensure_absolute(input: &str) -> Result<PathBuf, AppError> {
    let trimmed = input.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err(AppError::invalid_name("La ruta está vacía."));
    }
    if trimmed.contains('\0') {
        return Err(AppError::invalid_name("La ruta contiene un carácter nulo."));
    }
    let p = PathBuf::from(trimmed);
    if !p.is_absolute() {
        return Err(AppError::invalid_name("La ruta debe ser absoluta."));
    }
    Ok(p)
}

fn clean_path(p: &Path) -> String {
    let normalized: PathBuf = p.components().collect();
    normalized.to_string_lossy().to_string()
}

#[tauri::command]
fn get_known_locations(state: State<AppState>) -> Result<Vec<KnownLocation>, AppError> {
    state.fs.known_locations()
}

#[tauri::command]
fn list_volumes(state: State<AppState>) -> Result<Vec<VolumeInfo>, AppError> {
    state.fs.list_volumes()
}

#[tauri::command]
fn start_listing(
    app: AppHandle,
    state: State<AppState>,
    path: String,
    show_hidden: bool,
    channel: Channel<ListEvent>,
) -> Result<u64, AppError> {
    let path_buf = ensure_absolute(&path)?;
    let meta = fs::metadata(&path_buf).map_err(|e| AppError::from_io(&e, &path_buf))?;
    if !meta.is_dir() {
        return Err(AppError::invalid_name("La ruta no es una carpeta."));
    }
    let id = state.alloc_id();
    let cancel = CancelFlag::new();
    state.cancels.lock().unwrap().insert(id, cancel.clone());
    let app2 = app.clone();
    let path_string = clean_path(&path_buf);
    std::thread::spawn(move || {
        let state = app2.state::<AppState>();
        let effective = PathBuf::from(&path_string);
        let segments: Vec<PathSegment> = path_segments(&effective);
        let _ = channel.send(ListEvent::Started {
            listing_id: id,
            path: path_string.clone(),
            segments,
        });
        let result = state
            .fs
            .list_dir_stream(&effective, show_hidden, &cancel, &mut |entries| {
                let _ = channel.send(ListEvent::Batch {
                    listing_id: id,
                    entries,
                });
            });
        match result {
            Ok(total) => {
                let _ = channel.send(ListEvent::Done {
                    listing_id: id,
                    total,
                });
            }
            Err(e) if e.code == ErrorCode::Cancelled || cancel.is_cancelled() => {
                let _ = channel.send(ListEvent::Cancelled { listing_id: id });
            }
            Err(e) => {
                let _ = channel.send(ListEvent::Error {
                    listing_id: id,
                    error: e,
                });
            }
        }
        state.cancels.lock().unwrap().remove(&id);
    });
    Ok(id)
}

#[tauri::command]
fn cancel_operation(state: State<AppState>, id: u64) {
    if let Some(flag) = state.cancels.lock().unwrap().get(&id) {
        flag.cancel();
    }
}

#[tauri::command]
fn resolve_path_input(input: String) -> Result<PathResolution, AppError> {
    let p = ensure_absolute(&input)?;
    let meta = fs::metadata(&p).map_err(|e| AppError::from_io(&e, &p))?;
    let normalized = PathBuf::from(clean_path(&p));
    if meta.is_dir() {
        let parent = normalized.parent().map(|x| x.to_string_lossy().to_string());
        Ok(PathResolution {
            kind: "folder".to_string(),
            path: normalized.to_string_lossy().to_string(),
            parent_path: parent,
        })
    } else if meta.is_file() {
        let parent = normalized.parent().map(|x| x.to_string_lossy().to_string());
        Ok(PathResolution {
            kind: "file".to_string(),
            path: normalized.to_string_lossy().to_string(),
            parent_path: parent,
        })
    } else {
        Err(AppError::unsupported(
            "La ruta no es un archivo ni una carpeta.",
        ))
    }
}

#[tauri::command]
fn get_path_suggestions(
    input: String,
    history: Vec<String>,
    limit: Option<usize>,
) -> Result<Vec<PathSuggestion>, AppError> {
    let limit = limit.unwrap_or(8).clamp(1, 20);
    let trimmed = input.trim().to_string();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let lower_input = trimmed.to_lowercase();
    let mut out: Vec<PathSuggestion> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    // 1) Historial de navegación que coincide por prefijo.
    for h in &history {
        let hp = Path::new(h);
        let norm = ops::normalize_compare(hp);
        if seen.contains(&norm) {
            continue;
        }
        if h.to_lowercase().starts_with(&lower_input) && hp.is_dir() {
            seen.push(norm);
            out.push(PathSuggestion {
                path: clean_path(hp),
                label: h.clone(),
                kind: "history".to_string(),
            });
            if out.len() >= limit {
                return Ok(out);
            }
        }
    }

    // 2) Subcarpetas del padre escrito.
    let p = PathBuf::from(&trimmed);
    let (parent_dir, prefix) = if trimmed.ends_with(['\\', '/']) {
        (p.clone(), String::new())
    } else {
        match (p.parent(), p.file_name()) {
            (Some(parent), Some(name)) => {
                (parent.to_path_buf(), name.to_string_lossy().to_string())
            }
            _ => (p.clone(), String::new()),
        }
    };
    if parent_dir.is_dir() {
        let prefix_lower = prefix.to_lowercase();
        let mut dirs: Vec<PathBuf> = Vec::new();
        if let Ok(rd) = fs::read_dir(&parent_dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if !is_dir {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if name.to_lowercase().starts_with(&prefix_lower) {
                    dirs.push(path);
                }
            }
        }
        dirs.sort_by_key(|d| d.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        for d in dirs {
            let norm = ops::normalize_compare(&d);
            if seen.contains(&norm) {
                continue;
            }
            seen.push(norm);
            let cleaned = clean_path(&d);
            out.push(PathSuggestion {
                path: cleaned.clone(),
                label: cleaned,
                kind: "folder".to_string(),
            });
            if out.len() >= limit {
                break;
            }
        }
    }
    Ok(out)
}

#[tauri::command]
fn create_folder(
    state: State<AppState>,
    parent_path: String,
    name: String,
) -> Result<Entry, AppError> {
    let parent = ensure_absolute(&parent_path)?;
    state.fs.create_folder(&parent, name.trim())
}

#[tauri::command]
fn rename_entry(state: State<AppState>, path: String, new_name: String) -> Result<Entry, AppError> {
    let p = ensure_absolute(&path)?;
    state.fs.rename(&p, new_name.trim())
}

#[tauri::command]
fn delete_entries(paths: Vec<String>, to_trash: bool) -> Result<DeleteResult, AppError> {
    let mut bufs = Vec::new();
    for p in paths {
        bufs.push(ensure_absolute(&p)?);
    }
    Ok(core_delete_entries(&bufs, to_trash))
}

#[tauri::command]
fn get_entry_properties(state: State<AppState>, path: String) -> Result<EntryProperties, AppError> {
    let _ = state;
    let p = ensure_absolute(&path)?;
    let entry = entry_from_path(&p)?;
    let parent = p.parent().map(clean_path).unwrap_or_default();
    Ok(EntryProperties {
        name: entry.name,
        path: entry.path,
        parent_path: parent,
        kind: entry.kind,
        size_bytes: entry.size_bytes,
        modified_ms: entry.modified_ms,
        created_ms: entry.created_ms,
        is_read_only: entry.is_read_only,
        is_hidden: entry.is_hidden,
        extension: entry.extension,
    })
}

#[tauri::command]
async fn get_folder_properties(path: String) -> Result<FolderProperties, AppError> {
    let p = ensure_absolute(&path)?;
    tauri::async_runtime::spawn_blocking(move || folder_properties(&p))
        .await
        .map_err(|e| AppError::io("No se pudieron calcular las propiedades.", e.to_string()))?
}

#[tauri::command]
async fn get_thumbnail(
    app: AppHandle,
    path: String,
    dimension: Option<u32>,
) -> Result<String, AppError> {
    let p = ensure_absolute(&path)?;
    let cache_base = app
        .path()
        .app_cache_dir()
        .map_err(|e| AppError::io("No se pudo obtener la carpeta de caché.", e.to_string()))?;
    let cache_dir = cache_base.join("thumbs");
    let dim = dimension.unwrap_or(128);
    tauri::async_runtime::spawn_blocking(move || thumbnail_data_url(&p, dim, &cache_dir))
        .await
        .map_err(|e| AppError::io("No se pudo generar la miniatura.", e.to_string()))?
}

#[tauri::command]
fn get_system_accent() -> String {
    wm_platform::windows::system_accent_color()
}

/// Activa el efecto Acrylic de Windows para el estilo Fluent 2 (muestra el fondo de pantalla detrás).
#[tauri::command]
fn set_window_acrylic(app: AppHandle, enabled: bool, dark: bool) -> bool {
    let Some(window) = app.get_webview_window("main") else {
        return false;
    };
    #[cfg(target_os = "windows")]
    {
        if enabled {
            // Tinte ligero: el CSS de Fluent aplica la opacidad Acrylic sobre toda la app.
            let tint = if dark {
                Some((18, 18, 18, 70))
            } else {
                Some((243, 243, 243, 95))
            };
            match window_vibrancy::apply_acrylic(&window, tint) {
                Ok(()) => true,
                Err(_) => window_vibrancy::apply_mica(&window, Some(dark)).is_ok(),
            }
        } else {
            let _ = window_vibrancy::clear_acrylic(&window);
            let _ = window_vibrancy::clear_mica(&window);
            let _ = window_vibrancy::clear_blur(&window);
            false
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, enabled, dark);
        false
    }
}

#[tauri::command]
async fn list_archive(path: String) -> Result<ArchiveListing, AppError> {
    let p = ensure_absolute(&path)?;
    tauri::async_runtime::spawn_blocking(move || wm_platform::archives::list_archive(&p))
        .await
        .map_err(|e| AppError::io("No se pudo previsualizar el archivo.", e.to_string()))?
}

#[tauri::command]
async fn extract_archive_entry(path: String, entry_path: String) -> Result<String, AppError> {
    let p = ensure_absolute(&path)?;
    let unique = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    );
    let dest_dir = std::env::temp_dir().join("wmexplorer-preview").join(unique);
    let extracted = tauri::async_runtime::spawn_blocking(move || {
        wm_platform::archives::extract_archive_entry(&p, &entry_path, &dest_dir)
    })
    .await
    .map_err(|e| AppError::io("No se pudo extraer el elemento.", e.to_string()))??;
    Ok(extracted.to_string_lossy().to_string())
}

#[tauri::command]
async fn get_icon_data_url(path: String) -> Result<String, AppError> {
    let p = ensure_absolute(&path)?;
    tauri::async_runtime::spawn_blocking(move || icon_data_url(&p, 64))
        .await
        .map_err(|e| AppError::io("No se pudo cargar el icono.", e.to_string()))?
}

#[tauri::command]
fn open_entry(state: State<AppState>, path: String) -> Result<(), AppError> {
    let p = ensure_absolute(&path)?;
    state.fs.open(&p)
}

#[tauri::command]
fn set_entry_hidden(path: String, hidden: bool) -> Result<Entry, AppError> {
    let p = ensure_absolute(&path)?;
    if p.parent().is_none() {
        return Err(AppError::unsupported("No se puede ocultar una raíz."));
    }
    wm_platform::windows::set_hidden_attribute(&p, hidden)?;
    // En sistemas tipo Unix el nombre puede cambiar al alternar el prefijo '.';
    // se devuelve la entrada actualizada o el camino original si no cambió.
    let final_path = if cfg!(windows) {
        p
    } else {
        let parent = p.parent().unwrap();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        let target = if hidden {
            if name.starts_with('.') {
                p.clone()
            } else {
                parent.join(format!(".{name}"))
            }
        } else {
            parent.join(name.trim_start_matches('.'))
        };
        target
    };
    entry_from_path(&final_path)
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<AppState>,
    patch: SettingsPatch,
) -> Result<Settings, AppError> {
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|e| AppError::io("No se pudo ubicar la configuración.", e.to_string()))?;
    let mut current = state.settings.lock().unwrap().clone();
    current.apply_patch(&patch)?;
    save_settings(&config_dir, &current)?;
    *state.settings.lock().unwrap() = current.clone();
    Ok(current)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    platform: String,
}

#[tauri::command]
fn get_app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: std::env::consts::OS.to_string(),
    }
}

/// Directorio a abrir al iniciar cuando la app recibe una ruta como argumento
/// (integración con "Abrir con wmexplorer" del Explorador de Windows).
fn startup_directory_from_args<I: Iterator<Item = String>>(args: I) -> Option<String> {
    for raw in args {
        let arg = raw.trim().trim_matches('"');
        if arg.is_empty() || arg.starts_with('-') {
            continue;
        }
        let path = PathBuf::from(arg);
        if path.is_dir() {
            return Some(path.to_string_lossy().to_string());
        }
        if path.is_file() {
            if let Some(parent) = path.parent() {
                if parent.is_dir() {
                    return Some(parent.to_string_lossy().to_string());
                }
            }
        }
    }
    None
}

#[tauri::command]
fn get_startup_path() -> Option<String> {
    startup_directory_from_args(std::env::args().skip(1))
}

struct TauriConflictResolver<'a> {
    job_id: u64,
    channel: &'a Channel<JobEvent>,
    rx: Receiver<ConflictReply>,
    cancel: CancelFlag,
    conflict_seq: u64,
    policy: Option<ConflictDecision>,
}

impl ConflictResolver for TauriConflictResolver<'_> {
    fn resolve(&mut self, info: &ConflictInfo) -> ConflictDecision {
        if let Some(d) = self.policy {
            return d;
        }
        self.conflict_seq += 1;
        let cid = self.conflict_seq;
        let sent = self.channel.send(JobEvent::Conflict {
            job_id: self.job_id,
            conflict_id: cid,
            source_path: info.source_path.clone(),
            target_path: info.target_path.clone(),
            is_dir: info.is_dir,
        });
        if sent.is_err() {
            return ConflictDecision::Cancel;
        }
        loop {
            if self.cancel.is_cancelled() {
                return ConflictDecision::Cancel;
            }
            match self.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(reply) if reply.conflict_id == cid => {
                    if reply.apply_to_all {
                        self.policy = Some(reply.decision);
                    }
                    return reply.decision;
                }
                Ok(_) => continue,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return ConflictDecision::Cancel,
            }
        }
    }
}

fn start_transfer(
    app: AppHandle,
    state: &State<AppState>,
    sources: Vec<String>,
    dest_dir: String,
    channel: Channel<JobEvent>,
    is_move: bool,
) -> Result<u64, AppError> {
    let dest = ensure_absolute(&dest_dir)?;
    let mut srcs: Vec<PathBuf> = Vec::new();
    for s in &sources {
        srcs.push(ensure_absolute(s)?);
    }
    validate_transfer(&srcs, &dest)?;
    let id = state.alloc_id();
    let cancel = CancelFlag::new();
    state.cancels.lock().unwrap().insert(id, cancel.clone());
    let (tx, rx) = mpsc::channel::<ConflictReply>();
    state.conflicts.lock().unwrap().insert(id, tx);
    let app2 = app.clone();
    let op = if is_move { "move" } else { "copy" };
    std::thread::spawn(move || {
        let state = app2.state::<AppState>();
        let _ = channel.send(JobEvent::Scanning {
            job_id: id,
            operation: op.to_string(),
            total_items: 0,
            total_bytes: 0,
        });
        let mut resolver = TauriConflictResolver {
            job_id: id,
            channel: &channel,
            rx,
            cancel: cancel.clone(),
            conflict_seq: 0,
            policy: None,
        };
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let mut progress = |info: JobProgressInfo| {
            if info.current_path.is_none() || last_emit.elapsed().as_millis() >= 80 {
                last_emit = Instant::now();
                let _ = channel.send(JobEvent::Progress {
                    job_id: id,
                    operation: op.to_string(),
                    done_items: info.done_items,
                    total_items: info.total_items,
                    done_bytes: info.done_bytes,
                    total_bytes: info.total_bytes,
                    current_path: info.current_path.map(|p| p.to_string_lossy().to_string()),
                });
            }
        };
        let summary: JobSummary = if is_move {
            move_items(&srcs, &dest, &cancel, &mut resolver, &mut progress)
        } else {
            copy_items(&srcs, &dest, &cancel, &mut resolver, &mut progress)
        };
        let _ = channel.send(JobEvent::Done {
            job_id: id,
            summary,
        });
        state.cancels.lock().unwrap().remove(&id);
        state.conflicts.lock().unwrap().remove(&id);
    });
    Ok(id)
}

#[tauri::command]
fn start_copy(
    app: AppHandle,
    state: State<AppState>,
    sources: Vec<String>,
    dest_dir: String,
    channel: Channel<JobEvent>,
) -> Result<u64, AppError> {
    start_transfer(app, &state, sources, dest_dir, channel, false)
}

#[tauri::command]
fn start_move(
    app: AppHandle,
    state: State<AppState>,
    sources: Vec<String>,
    dest_dir: String,
    channel: Channel<JobEvent>,
) -> Result<u64, AppError> {
    start_transfer(app, &state, sources, dest_dir, channel, true)
}

#[tauri::command]
fn resolve_job_conflict(
    state: State<AppState>,
    job_id: u64,
    conflict_id: u64,
    decision: ConflictDecision,
    apply_to_all: bool,
) -> Result<(), AppError> {
    let sender = state
        .conflicts
        .lock()
        .unwrap()
        .get(&job_id)
        .cloned()
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "La operación ya terminó."))?;
    sender
        .send(ConflictReply {
            conflict_id,
            decision,
            apply_to_all,
        })
        .map_err(|_| AppError::new(ErrorCode::NotFound, "La operación ya terminó."))
}

#[tauri::command]
fn start_search(
    app: AppHandle,
    state: State<AppState>,
    root_path: String,
    query: String,
    show_hidden: bool,
    channel: Channel<SearchEvent>,
) -> Result<u64, AppError> {
    let root = ensure_absolute(&root_path)?;
    let q = query.trim().to_string();
    if q.is_empty() {
        return Err(AppError::invalid_name("Escribe un texto para buscar."));
    }
    let meta = fs::metadata(&root).map_err(|e| AppError::from_io(&e, &root))?;
    if !meta.is_dir() {
        return Err(AppError::invalid_name("La búsqueda requiere una carpeta."));
    }
    let id = state.alloc_id();
    let cancel = CancelFlag::new();
    state.cancels.lock().unwrap().insert(id, cancel.clone());
    let app2 = app.clone();
    let root_string = clean_path(&root);
    std::thread::spawn(move || {
        let state = app2.state::<AppState>();
        let root_buf = PathBuf::from(&root_string);
        let _ = channel.send(SearchEvent::Started {
            search_id: id,
            root_path: root_string.clone(),
            query: q.clone(),
        });
        let result = search_items(
            &root_buf,
            &q,
            show_hidden,
            &cancel,
            ops::MAX_SEARCH_RESULTS,
            &mut |entries| {
                let _ = channel.send(SearchEvent::Batch {
                    search_id: id,
                    entries,
                });
            },
        );
        match result {
            Ok(outcome) => {
                let _ = channel.send(SearchEvent::Done {
                    search_id: id,
                    total: outcome.total,
                    truncated: outcome.truncated,
                    skipped_dirs: outcome.skipped_dirs,
                });
            }
            Err(e) if e.code == ErrorCode::Cancelled || cancel.is_cancelled() => {
                let _ = channel.send(SearchEvent::Cancelled { search_id: id });
            }
            Err(e) => {
                let _ = channel.send(SearchEvent::Error {
                    search_id: id,
                    error: e,
                });
            }
        }
        state.cancels.lock().unwrap().remove(&id);
    });
    Ok(id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Limpiar extracciones temporales de sesiones anteriores (ignorar si están en uso).
            let _ = fs::remove_dir_all(std::env::temp_dir().join("wmexplorer-preview"));
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let settings = load_settings(&config_dir);
            let state = app.state::<AppState>();
            *state.settings.lock().unwrap() = settings;
            Ok(())
        })
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            get_known_locations,
            list_volumes,
            start_listing,
            cancel_operation,
            resolve_path_input,
            get_path_suggestions,
            create_folder,
            rename_entry,
            delete_entries,
            get_entry_properties,
            get_folder_properties,
            get_thumbnail,
            get_system_accent,
            set_window_acrylic,
            get_icon_data_url,
            list_archive,
            extract_archive_entry,
            open_entry,
            set_entry_hidden,
            get_settings,
            update_settings,
            get_app_info,
            get_startup_path,
            start_copy,
            start_move,
            resolve_job_conflict,
            start_search
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar wmexplorer");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_directory_from_args_accepts_folders_and_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_string_lossy().to_string();
        assert!(startup_directory_from_args(std::iter::empty()).is_none());
        assert_eq!(
            startup_directory_from_args([dir.clone()].into_iter())
                .unwrap()
                .to_lowercase(),
            dir.to_lowercase()
        );
        let file = tmp.path().join("archivo.txt");
        std::fs::write(&file, b"x").unwrap();
        let file_arg = file.to_string_lossy().to_string();
        let got =
            startup_directory_from_args(["--ignorar".to_string(), file_arg].into_iter()).unwrap();
        assert_eq!(got.to_lowercase(), dir.to_lowercase());
    }
}
