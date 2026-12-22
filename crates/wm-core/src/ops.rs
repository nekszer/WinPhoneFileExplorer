use crate::cancel::CancelFlag;
use crate::entry_util::{entry_from_metadata, is_hidden};
use crate::error::{AppError, ErrorCode};
use crate::model::{
    ConflictDecision, ConflictInfo, Entry, FolderProperties, JobSummary, OpErrorItem, PathSegment,
};
use crate::names::{unique_name_in, NameStyle, UniqueStyle};
use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn next_tmp_name() -> String {
    let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(".wm-tmp-{}-{}", std::process::id(), n)
}

pub fn path_display(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

pub fn normalize_compare(path: &Path) -> String {
    let s = path.to_string_lossy().replace('/', "\\");
    let trimmed = s.trim_end_matches(['\\', '/']);
    #[cfg(windows)]
    {
        trimmed.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        trimmed.to_string()
    }
}

pub fn same_dir(a: &Path, b: &Path) -> bool {
    normalize_compare(a) == normalize_compare(b)
}

pub fn is_same_or_descendant(parent: &Path, candidate: &Path) -> bool {
    let p = normalize_compare(parent);
    let c = normalize_compare(candidate);
    if p == c {
        return true;
    }
    let sep = if cfg!(windows) { '\\' } else { '/' };
    c.starts_with(&format!("{p}{sep}"))
}

pub fn path_segments(path: &Path) -> Vec<PathSegment> {
    let mut out = Vec::new();
    let mut current = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(prefix) => {
                current.push(comp.as_os_str());
                let p = prefix.as_os_str().to_string_lossy().to_string();
                out.push(PathSegment {
                    name: p.trim_end_matches(['\\', '/']).to_string(),
                    path: current.to_string_lossy().to_string(),
                });
            }
            Component::RootDir => {
                current.push(comp.as_os_str());
                if let Some(last) = out.last_mut() {
                    last.path = current.to_string_lossy().to_string();
                } else {
                    out.push(PathSegment {
                        name: "/".to_string(),
                        path: current.to_string_lossy().to_string(),
                    });
                }
            }
            Component::Normal(part) => {
                current.push(part);
                out.push(PathSegment {
                    name: part.to_string_lossy().to_string(),
                    path: current.to_string_lossy().to_string(),
                });
            }
            Component::CurDir | Component::ParentDir => {}
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Escaneo y validación
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default)]
pub struct ScanTotals {
    pub items: u64,
    pub bytes: u64,
}

pub fn scan_paths(sources: &[PathBuf], cancel: &CancelFlag) -> ScanTotals {
    let mut totals = ScanTotals::default();
    let mut stack: Vec<PathBuf> = sources.to_vec();
    while let Some(path) = stack.pop() {
        if cancel.is_cancelled() {
            return totals;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let ft = meta.file_type();
        totals.items += 1;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            if let Ok(rd) = fs::read_dir(&path) {
                for entry in rd.flatten() {
                    stack.push(entry.path());
                }
            }
        } else if ft.is_file() {
            totals.bytes += meta.len();
        }
    }
    totals
}

pub fn validate_transfer(sources: &[PathBuf], dest_dir: &Path) -> Result<(), AppError> {
    if sources.is_empty() {
        return Err(AppError::invalid_name("No hay elementos para operar."));
    }
    let dest_meta = fs::metadata(dest_dir).map_err(|e| AppError::from_io(&e, dest_dir))?;
    if !dest_meta.is_dir() {
        return Err(AppError::invalid_name("El destino no es una carpeta."));
    }
    let style = if cfg!(windows) {
        NameStyle::Windows
    } else {
        NameStyle::Unix
    };
    for src in sources {
        let meta = fs::symlink_metadata(src).map_err(|e| AppError::from_io(&e, src))?;
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .ok_or_else(|| AppError::invalid_name("Origen inválido."))?;
        let _ = style;
        if meta.is_dir() && is_same_or_descendant(src, dest_dir) {
            return Err(AppError::unsupported(
                "No se puede copiar o mover una carpeta dentro de sí misma.",
            ));
        }
        if name.is_empty() {
            return Err(AppError::invalid_name("Origen inválido."));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Resolución de conflictos y progreso
// ---------------------------------------------------------------------------

pub trait ConflictResolver {
    fn resolve(&mut self, info: &ConflictInfo) -> ConflictDecision;
}

pub struct DefaultConflictResolver {
    pub decision: ConflictDecision,
}

impl ConflictResolver for DefaultConflictResolver {
    fn resolve(&mut self, _info: &ConflictInfo) -> ConflictDecision {
        self.decision
    }
}

#[derive(Debug, Clone)]
pub struct JobProgressInfo {
    pub done_items: u64,
    pub total_items: u64,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub current_path: Option<PathBuf>,
}

struct Cleanup {
    created: Vec<PathBuf>,
}

impl Cleanup {
    fn new() -> Self {
        Self {
            created: Vec::new(),
        }
    }

    fn track(&mut self, path: PathBuf) {
        self.created.push(path);
    }

    fn commit(&mut self) {
        self.created.clear();
    }

    fn rollback(&mut self) {
        for p in self.created.iter().rev() {
            if let Ok(meta) = fs::symlink_metadata(p) {
                if meta.is_dir() {
                    let _ = fs::remove_dir_all(p);
                } else {
                    let _ = fs::remove_file(p);
                }
            }
        }
        self.created.clear();
    }
}

fn ensure_dir_tracked(dir: &Path, cleanup: &mut Cleanup) -> Result<(), AppError> {
    if dir.exists() {
        return Ok(());
    }
    fs::create_dir_all(dir).map_err(|e| AppError::from_io(&e, dir))?;
    cleanup.track(dir.to_path_buf());
    Ok(())
}

struct Ctx<'a> {
    cancel: &'a CancelFlag,
    progress: &'a mut dyn FnMut(JobProgressInfo),
    cleanup: Cleanup,
    done_items: u64,
    total_items: u64,
    done_bytes: u64,
    total_bytes: u64,
    skipped_internal: usize,
}

impl<'a> Ctx<'a> {
    fn emit(&mut self, current: Option<&Path>) {
        (self.progress)(JobProgressInfo {
            done_items: self.done_items,
            total_items: self.total_items,
            done_bytes: self.done_bytes,
            total_bytes: self.total_bytes,
            current_path: current.map(|p| p.to_path_buf()),
        });
    }

    fn cancelled_error() -> AppError {
        AppError::cancelled()
    }
}

/// Copia el flujo alterno `Zone.Identifier` (Mark-of-the-Web) si el origen lo tiene.
/// Evita que al copiar/extraer un archivo descargado se pierdan las advertencias de Windows.
pub fn copy_zone_identifier(src: &Path, dst: &Path) {
    #[cfg(windows)]
    {
        let mut src_stream = src.as_os_str().to_os_string();
        src_stream.push(":Zone.Identifier");
        let mut dst_stream = dst.as_os_str().to_os_string();
        dst_stream.push(":Zone.Identifier");
        if let Ok(data) = fs::read(PathBuf::from(&src_stream)) {
            let _ = fs::write(PathBuf::from(&dst_stream), data);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (src, dst);
    }
}

fn copy_file_atomic(
    src: &Path,
    dst: &Path,
    existed_before: bool,
    ctx: &mut Ctx<'_>,
) -> Result<(), AppError> {
    let meta = fs::symlink_metadata(src).map_err(|e| AppError::from_io(&e, src))?;
    if meta.file_type().is_symlink() {
        return Err(AppError::unsupported("No se copian enlaces simbólicos."));
    }
    if !meta.is_file() {
        return Err(AppError::unsupported(
            "El elemento no es un archivo regular.",
        ));
    }
    let parent = dst
        .parent()
        .ok_or_else(|| AppError::invalid_name("Destino inválido."))?;
    ensure_dir_tracked(parent, &mut ctx.cleanup)?;
    let tmp = parent.join(next_tmp_name());
    let result: Result<(), AppError> = (|| {
        let mut reader = File::open(src).map_err(|e| AppError::from_io(&e, src))?;
        let out = File::create(&tmp).map_err(|e| AppError::from_io(&e, &tmp))?;
        let mut writer = BufWriter::with_capacity(1024 * 1024, out);
        let mut buf = vec![0u8; 1024 * 1024];
        loop {
            if ctx.cancel.is_cancelled() {
                return Err(Ctx::cancelled_error());
            }
            let n = reader
                .read(&mut buf)
                .map_err(|e| AppError::from_io(&e, src))?;
            if n == 0 {
                break;
            }
            writer
                .write_all(&buf[..n])
                .map_err(|e| AppError::from_io(&e, &tmp))?;
            ctx.done_bytes += n as u64;
            ctx.emit(Some(dst));
        }
        writer.flush().map_err(|e| AppError::from_io(&e, &tmp))?;
        drop(writer);
        // Preservar fecha de modificación.
        if let Ok(mtime) = meta.modified() {
            if let Ok(f) = fs::OpenOptions::new().write(true).open(&tmp) {
                let times = fs::FileTimes::new().set_modified(mtime);
                let _ = f.set_times(times);
            }
        }
        if existed_before {
            if fs::rename(&tmp, dst).is_err() {
                // Reemplazo en Windows cuando el rename no reemplaza.
                let _ = fs::remove_file(dst);
                fs::rename(&tmp, dst).map_err(|e| AppError::from_io(&e, dst))?;
            }
        } else {
            fs::rename(&tmp, dst).map_err(|e| AppError::from_io(&e, dst))?;
            ctx.cleanup.track(dst.to_path_buf());
        }
        copy_zone_identifier(src, dst);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    } else {
        ctx.done_items += 1;
        ctx.emit(Some(dst));
    }
    result
}

fn remove_existing(path: &Path) -> Result<(), AppError> {
    let meta = fs::symlink_metadata(path).map_err(|e| AppError::from_io(&e, path))?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(path).map_err(|e| AppError::from_io(&e, path))
    } else {
        fs::remove_file(path).map_err(|e| AppError::from_io(&e, path))
    }
}

/// Copia un archivo o carpeta a `dst`. Gestiona conflictos internos con `resolver`.
fn copy_one(
    src: &Path,
    dst: &Path,
    overwrite: bool,
    resolver: &mut dyn ConflictResolver,
    ctx: &mut Ctx<'_>,
) -> Result<(), AppError> {
    if ctx.cancel.is_cancelled() {
        return Err(Ctx::cancelled_error());
    }
    let meta = fs::symlink_metadata(src).map_err(|e| AppError::from_io(&e, src))?;
    let ft = meta.file_type();
    if ft.is_symlink() {
        return Err(AppError::unsupported("No se copian enlaces simbólicos."));
    }
    if ft.is_dir() {
        let existed = dst.exists();
        if existed && !overwrite {
            return Err(AppError::already_exists(dst));
        }
        if existed {
            let dst_meta = fs::symlink_metadata(dst).map_err(|e| AppError::from_io(&e, dst))?;
            if !dst_meta.is_dir() {
                remove_existing(dst)?;
                ensure_dir_tracked(dst, &mut ctx.cleanup)?;
                ctx.done_items += 1;
            }
        } else {
            ensure_dir_tracked(dst, &mut ctx.cleanup)?;
            ctx.done_items += 1;
            ctx.emit(Some(dst));
        }
        let mut children: Vec<fs::DirEntry> = fs::read_dir(src)
            .map_err(|e| AppError::from_io(&e, src))?
            .filter_map(|e| e.ok())
            .collect();
        children.sort_by_key(|e| e.file_name());
        for child in children {
            if ctx.cancel.is_cancelled() {
                return Err(Ctx::cancelled_error());
            }
            let child_name = child.file_name();
            let child_name_str = child_name.to_string_lossy().to_string();
            let child_src = child.path();
            let mut child_dst = dst.join(&child_name);
            let mut child_overwrite = false;
            if child_dst.exists() {
                let decision = resolver.resolve(&ConflictInfo {
                    source_path: path_display(&child_src),
                    target_path: path_display(&child_dst),
                    is_dir: child.file_type().map(|t| t.is_dir()).unwrap_or(false),
                });
                match decision {
                    ConflictDecision::Replace => child_overwrite = true,
                    ConflictDecision::KeepBoth => {
                        child_dst = unique_name_in(dst, &child_name_str, UniqueStyle::KeepBoth);
                    }
                    ConflictDecision::Skip => {
                        ctx.skipped_internal += 1;
                        continue;
                    }
                    ConflictDecision::Cancel => return Err(Ctx::cancelled_error()),
                }
            }
            copy_one(&child_src, &child_dst, child_overwrite, resolver, ctx)?;
        }
        Ok(())
    } else if ft.is_file() {
        copy_file_atomic(src, dst, overwrite, ctx)
    } else {
        Err(AppError::unsupported(
            "No se copian archivos especiales del sistema.",
        ))
    }
}

fn resolve_top_target(
    src: &Path,
    dest_dir: &Path,
    resolver: &mut dyn ConflictResolver,
    is_dir: bool,
) -> Result<TopTarget, AppError> {
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| AppError::invalid_name("Origen inválido."))?;
    let src_parent = src.parent().unwrap_or_else(|| Path::new(""));
    let mut target = dest_dir.join(&name);
    let mut overwrite = false;
    if same_dir(src_parent, dest_dir) {
        // Copiar en la misma carpeta genera siempre una copia con nombre único,
        // tanto para archivos como para carpetas (evita copiar una carpeta dentro de sí misma).
        target = unique_name_in(dest_dir, &name, UniqueStyle::Copy);
        return Ok(TopTarget {
            target,
            overwrite,
            decision: None,
        });
    }
    if target.exists() {
        let decision = resolver.resolve(&ConflictInfo {
            source_path: path_display(src),
            target_path: path_display(&target),
            is_dir,
        });
        match decision {
            ConflictDecision::Replace => overwrite = true,
            ConflictDecision::KeepBoth => {
                target = unique_name_in(dest_dir, &name, UniqueStyle::KeepBoth);
            }
            ConflictDecision::Skip => {
                return Ok(TopTarget {
                    target,
                    overwrite,
                    decision: Some(ConflictDecision::Skip),
                });
            }
            ConflictDecision::Cancel => {
                return Ok(TopTarget {
                    target,
                    overwrite,
                    decision: Some(ConflictDecision::Cancel),
                });
            }
        }
    }
    Ok(TopTarget {
        target,
        overwrite,
        decision: None,
    })
}

struct TopTarget {
    target: PathBuf,
    overwrite: bool,
    decision: Option<ConflictDecision>,
}

pub fn copy_items(
    sources: &[PathBuf],
    dest_dir: &Path,
    cancel: &CancelFlag,
    resolver: &mut dyn ConflictResolver,
    progress: &mut dyn FnMut(JobProgressInfo),
) -> JobSummary {
    let mut summary = JobSummary::new("copy");
    let totals = scan_paths(sources, cancel);
    if cancel.is_cancelled() {
        summary.cancelled = true;
        return summary;
    }
    let mut ctx = Ctx {
        cancel,
        progress,
        cleanup: Cleanup::new(),
        done_items: 0,
        total_items: totals.items,
        done_bytes: 0,
        total_bytes: totals.bytes,
        skipped_internal: 0,
    };
    ctx.emit(None);
    for src in sources {
        if cancel.is_cancelled() {
            ctx.cleanup.rollback();
            summary.cancelled = true;
            break;
        }
        let meta = match fs::symlink_metadata(src) {
            Ok(m) => m,
            Err(e) => {
                summary.push_error(src, &AppError::from_io(&e, src));
                continue;
            }
        };
        let is_dir = meta.is_dir();
        if meta.file_type().is_symlink() {
            summary.push_error(
                src,
                &AppError::unsupported("No se copian enlaces simbólicos."),
            );
            continue;
        }
        let choice = match resolve_top_target(src, dest_dir, resolver, is_dir) {
            Ok(c) => c,
            Err(e) => {
                summary.push_error(src, &e);
                continue;
            }
        };
        match choice.decision {
            Some(ConflictDecision::Skip) => {
                summary.skipped += 1;
                continue;
            }
            Some(ConflictDecision::Cancel) => {
                ctx.cleanup.rollback();
                summary.cancelled = true;
                break;
            }
            _ => {}
        }
        match copy_one(src, &choice.target, choice.overwrite, resolver, &mut ctx) {
            Ok(()) => {
                summary.copied += 1;
                ctx.cleanup.commit();
                ctx.emit(Some(&choice.target));
            }
            Err(e) if e.code == ErrorCode::Cancelled => {
                ctx.cleanup.rollback();
                summary.cancelled = true;
                break;
            }
            Err(e) => {
                // Los archivos ya copiados del árbol permanecen; el error es parcial.
                summary.push_error(src, &e);
                ctx.cleanup.commit();
            }
        }
    }
    summary.skipped += ctx.skipped_internal;
    if summary.cancelled {
        ctx.cleanup.rollback();
    }
    summary
}

fn is_cross_device(err: &std::io::Error) -> bool {
    if matches!(err.kind(), std::io::ErrorKind::CrossesDevices) {
        return true;
    }
    matches!(err.raw_os_error(), Some(17))
}

pub fn move_items(
    sources: &[PathBuf],
    dest_dir: &Path,
    cancel: &CancelFlag,
    resolver: &mut dyn ConflictResolver,
    progress: &mut dyn FnMut(JobProgressInfo),
) -> JobSummary {
    let mut summary = JobSummary::new("move");
    let totals = scan_paths(sources, cancel);
    if cancel.is_cancelled() {
        summary.cancelled = true;
        return summary;
    }
    let mut ctx = Ctx {
        cancel,
        progress,
        cleanup: Cleanup::new(),
        done_items: 0,
        total_items: totals.items,
        done_bytes: 0,
        total_bytes: totals.bytes,
        skipped_internal: 0,
    };
    ctx.emit(None);
    for src in sources {
        if cancel.is_cancelled() {
            ctx.cleanup.rollback();
            summary.cancelled = true;
            break;
        }
        let meta = match fs::symlink_metadata(src) {
            Ok(m) => m,
            Err(e) => {
                summary.push_error(src, &AppError::from_io(&e, src));
                continue;
            }
        };
        if meta.file_type().is_symlink() {
            summary.push_error(
                src,
                &AppError::unsupported("No se mueven enlaces simbólicos."),
            );
            continue;
        }
        let is_dir = meta.is_dir();
        let src_parent = src.parent().unwrap_or_else(|| Path::new(""));
        if same_dir(src_parent, dest_dir) {
            summary.skipped += 1;
            continue;
        }
        let choice = match resolve_top_target(src, dest_dir, resolver, is_dir) {
            Ok(c) => c,
            Err(e) => {
                summary.push_error(src, &e);
                continue;
            }
        };
        match choice.decision {
            Some(ConflictDecision::Skip) => {
                summary.skipped += 1;
                continue;
            }
            Some(ConflictDecision::Cancel) => {
                ctx.cleanup.rollback();
                summary.cancelled = true;
                break;
            }
            _ => {}
        }
        let target_existed = choice.target.exists();
        let item_bytes = if meta.is_file() { meta.len() } else { 0 };
        // Intentar rename directo (mismo volumen).
        let rename_result = if choice.overwrite && target_existed {
            // En Windows rename puede no reemplazar directorios; si es archivo se intenta.
            if fs::symlink_metadata(&choice.target)
                .map(|m| m.is_dir())
                .unwrap_or(false)
            {
                // Reemplazo de carpeta por carpeta: delegar a copia/mezcla para no perder datos.
                Err(std::io::Error::other("dir-merge"))
            } else {
                fs::rename(src, &choice.target)
            }
        } else {
            fs::rename(src, &choice.target)
        };
        match rename_result {
            Ok(()) => {
                summary.moved += 1;
                ctx.done_items += totals.items.min(1);
                ctx.done_bytes += item_bytes;
                ctx.emit(Some(&choice.target));
            }
            Err(err) if is_cross_device(&err) => {
                // Mover entre volúmenes: copiar y luego borrar origen.
                let before_items = ctx.done_items;
                let before_bytes = ctx.done_bytes;
                // Ajustar contadores para que el progreso no cuente doble.
                let _ = (before_items, before_bytes);
                match copy_one(src, &choice.target, choice.overwrite, resolver, &mut ctx) {
                    Ok(()) => {
                        // Confirmar copia: ya no se limpia como parcial.
                        ctx.cleanup.commit();
                        let remove_result = if is_dir {
                            fs::remove_dir_all(src)
                        } else {
                            fs::remove_file(src)
                        };
                        if let Err(re) = remove_result {
                            summary.push_error(src, &AppError::from_io(&re, src));
                        } else {
                            summary.moved += 1;
                            ctx.emit(Some(&choice.target));
                        }
                    }
                    Err(e) if e.code == ErrorCode::Cancelled => {
                        ctx.cleanup.rollback();
                        summary.cancelled = true;
                        break;
                    }
                    Err(e) => {
                        summary.push_error(src, &e);
                        ctx.cleanup.commit();
                    }
                }
            }
            Err(err)
                if err.kind() == std::io::ErrorKind::Other && err.to_string() == "dir-merge" =>
            {
                // Merge de carpetas en destino existente (decisión Replace).
                match copy_one(src, &choice.target, true, resolver, &mut ctx) {
                    Ok(()) => {
                        ctx.cleanup.commit();
                        let remove_result = fs::remove_dir_all(src);
                        if let Err(re) = remove_result {
                            summary.push_error(src, &AppError::from_io(&re, src));
                        } else {
                            summary.moved += 1;
                            ctx.emit(Some(&choice.target));
                        }
                    }
                    Err(e) if e.code == ErrorCode::Cancelled => {
                        ctx.cleanup.rollback();
                        summary.cancelled = true;
                        break;
                    }
                    Err(e) => {
                        summary.push_error(src, &e);
                        ctx.cleanup.commit();
                    }
                }
            }
            Err(err) => {
                summary.push_error(src, &AppError::from_io(&err, src));
            }
        }
    }
    summary.skipped += ctx.skipped_internal;
    if summary.cancelled {
        ctx.cleanup.rollback();
    }
    summary
}

// ---------------------------------------------------------------------------
// Búsqueda y propiedades
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default)]
pub struct SearchOutcome {
    pub total: usize,
    pub truncated: bool,
    pub skipped_dirs: u64,
}

pub const MAX_SEARCH_RESULTS: usize = 500;

pub fn search_items(
    root: &Path,
    query: &str,
    show_hidden: bool,
    cancel: &CancelFlag,
    limit: usize,
    on_batch: &mut dyn FnMut(Vec<Entry>),
) -> Result<SearchOutcome, AppError> {
    let root_meta = fs::symlink_metadata(root).map_err(|e| AppError::from_io(&e, root))?;
    if !root_meta.is_dir() {
        return Err(AppError::invalid_name("La búsqueda requiere una carpeta."));
    }
    let needle = query.to_lowercase();
    let mut outcome = SearchOutcome::default();
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    let mut batch: Vec<Entry> = Vec::new();
    while let Some(dir) = stack.pop() {
        if cancel.is_cancelled() {
            return Err(AppError::cancelled());
        }
        let rd = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => {
                outcome.skipped_dirs += 1;
                continue;
            }
        };
        let mut children: Vec<fs::DirEntry> = rd.filter_map(|e| e.ok()).collect();
        children.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for child in children {
            if cancel.is_cancelled() {
                return Err(AppError::cancelled());
            }
            let path = child.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            let hidden = is_hidden(&path, &meta);
            if hidden && !show_hidden {
                continue;
            }
            let ft = meta.file_type();
            let name_lower = child.file_name().to_string_lossy().to_lowercase();
            if name_lower.contains(&needle) {
                batch.push(entry_from_metadata(&path, &meta));
                outcome.total += 1;
                if outcome.total >= limit {
                    outcome.truncated = true;
                    if !batch.is_empty() {
                        on_batch(std::mem::take(&mut batch));
                    }
                    return Ok(outcome);
                }
                if batch.len() >= 100 {
                    on_batch(std::mem::take(&mut batch));
                }
            }
            if ft.is_dir() && !ft.is_symlink() {
                stack.push(path);
            }
        }
    }
    if !batch.is_empty() {
        on_batch(batch);
    }
    Ok(outcome)
}

pub fn folder_properties(path: &Path) -> Result<FolderProperties, AppError> {
    let meta = fs::symlink_metadata(path).map_err(|e| AppError::from_io(&e, path))?;
    if !meta.is_dir() {
        return Err(AppError::invalid_name("La ruta no es una carpeta."));
    }
    let mut props = FolderProperties {
        item_count: 0,
        folder_count: 0,
        file_count: 0,
        size_bytes: 0,
        skipped: 0,
    };
    let mut stack: VecDeque<PathBuf> = VecDeque::new();
    stack.push_back(path.to_path_buf());
    while let Some(dir) = stack.pop_front() {
        let rd = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => {
                props.skipped += 1;
                continue;
            }
        };
        for child in rd.flatten() {
            let p = child.path();
            let Ok(m) = fs::symlink_metadata(&p) else {
                props.skipped += 1;
                continue;
            };
            props.item_count += 1;
            let ft = m.file_type();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                props.folder_count += 1;
                stack.push_back(p);
            } else if ft.is_file() {
                props.file_count += 1;
                props.size_bytes += m.len();
            }
        }
    }
    Ok(props)
}

pub fn delete_entries(paths: &[PathBuf], to_trash: bool) -> crate::model::DeleteResult {
    let mut deleted = Vec::new();
    let mut failed: Vec<OpErrorItem> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    // Filtrar duplicados y descendientes de otro seleccionado.
    let mut filtered: Vec<PathBuf> = Vec::new();
    for p in paths {
        let norm = normalize_compare(p);
        if seen.contains(&norm) {
            continue;
        }
        if filtered
            .iter()
            .any(|parent| is_same_or_descendant(parent, p))
        {
            continue;
        }
        seen.push(norm);
        filtered.push(p.clone());
    }
    for p in filtered {
        let result: Result<(), AppError> = (|| {
            let meta = fs::symlink_metadata(&p).map_err(|e| AppError::from_io(&e, &p))?;
            if p.parent().is_none() {
                return Err(AppError::unsupported("No se puede eliminar una raíz."));
            }
            // Evitar eliminar raíces de volumen (C:\ o \\?\C:\).
            if let Some(parent) = p.parent() {
                if parent.as_os_str().is_empty() {
                    return Err(AppError::unsupported("No se puede eliminar una raíz."));
                }
            }
            #[cfg(windows)]
            {
                use std::path::Component;
                let comps: Vec<Component> = p.components().collect();
                if comps.len() <= 2 && matches!(comps.first(), Some(Component::Prefix(_))) {
                    return Err(AppError::unsupported(
                        "No se puede eliminar una raíz de unidad.",
                    ));
                }
            }
            if to_trash {
                #[cfg(target_os = "android")]
                {
                    return Err(AppError::unsupported(
                        "En Android la eliminación es permanente.",
                    ));
                }
                #[cfg(not(target_os = "android"))]
                {
                    trash::delete(&p).map_err(|e| {
                        AppError::io(
                            "No se pudo mover a la Papelera de reciclaje.",
                            format!("{}: {}", p.display(), e),
                        )
                    })
                }
            } else {
                if meta.is_dir() && !meta.file_type().is_symlink() {
                    fs::remove_dir_all(&p).map_err(|e| AppError::from_io(&e, &p))
                } else {
                    fs::remove_file(&p).map_err(|e| AppError::from_io(&e, &p))
                }
            }
        })();
        match result {
            Ok(()) => deleted.push(p.to_string_lossy().to_string()),
            Err(e) => failed.push(OpErrorItem {
                path: p.to_string_lossy().to_string(),
                message: e.message,
                code: e.code,
            }),
        }
    }
    crate::model::DeleteResult { deleted, failed }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write(path: &Path, content: &[u8]) {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    #[test]
    fn copy_tree_and_conflicts() {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("src");
        let dest = tmp.path().join("dest");
        write(&src.join("a.txt"), b"hola");
        write(&src.join("sub/b.txt"), b"mundo");
        fs::create_dir_all(&dest).unwrap();
        let cancel = CancelFlag::new();
        let mut resolver = DefaultConflictResolver {
            decision: ConflictDecision::Skip,
        };
        let summary = copy_items(
            std::slice::from_ref(&src),
            &dest,
            &cancel,
            &mut resolver,
            &mut |_| {},
        );
        assert_eq!(summary.copied, 1);
        assert_eq!(fs::read(dest.join("src/a.txt")).unwrap(), b"hola");
        assert_eq!(fs::read(dest.join("src/sub/b.txt")).unwrap(), b"mundo");

        // Conflicto KeepBoth.
        let mut resolver = DefaultConflictResolver {
            decision: ConflictDecision::KeepBoth,
        };
        let summary = copy_items(
            std::slice::from_ref(&src),
            &dest,
            &cancel,
            &mut resolver,
            &mut |_| {},
        );
        assert_eq!(summary.copied, 1);
        assert!(dest.join("src (2)/a.txt").exists());

        // Misma carpeta => copia con sufijo.
        let summary = copy_items(
            &[dest.join("src/a.txt")],
            &dest.join("src"),
            &cancel,
            &mut DefaultConflictResolver {
                decision: ConflictDecision::Skip,
            },
            &mut |_| {},
        );
        assert_eq!(summary.copied, 1);
        assert!(dest.join("src/a - Copia.txt").exists());

        let same_skip = move_items(
            &[dest.join("src/a.txt")],
            &dest.join("src"),
            &cancel,
            &mut DefaultConflictResolver {
                decision: ConflictDecision::Skip,
            },
            &mut |_| {},
        );
        assert_eq!(same_skip.skipped, 1);
        assert!(dest.join("src/a.txt").exists());

        let moved = move_items(
            &[dest.join("src/a.txt")],
            &dest,
            &cancel,
            &mut DefaultConflictResolver {
                decision: ConflictDecision::Skip,
            },
            &mut |_| {},
        );
        assert_eq!(moved.moved, 1);
        assert!(!dest.join("src/a.txt").exists());
        assert!(dest.join("a.txt").exists());
    }

    #[test]
    fn search_finds_recursive_and_limits() {
        let tmp = tempdir().unwrap();
        write(&tmp.path().join("uno.txt"), b"1");
        write(&tmp.path().join("sub/dos.txt"), b"2");
        write(&tmp.path().join("sub/tres.bin"), b"3");
        let cancel = CancelFlag::new();
        let mut found = Vec::new();
        let outcome = search_items(tmp.path(), "txt", true, &cancel, 500, &mut |b| {
            found.extend(b);
        })
        .unwrap();
        assert_eq!(outcome.total, 2);
        assert!(found.iter().any(|e| e.name == "uno.txt"));
        assert!(found.iter().any(|e| e.name == "dos.txt"));

        let mut found = Vec::new();
        let outcome = search_items(tmp.path(), "txt", true, &cancel, 1, &mut |b| {
            found.extend(b);
        })
        .unwrap();
        assert_eq!(outcome.total, 1);
        assert!(outcome.truncated);
    }

    #[test]
    fn rejects_copy_into_self() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().join("dir");
        let sub = dir.join("sub");
        fs::create_dir_all(&sub).unwrap();
        let err = validate_transfer(std::slice::from_ref(&dir), &sub).unwrap_err();
        assert_eq!(err.code, ErrorCode::Unsupported);
    }

    #[cfg(windows)]
    fn ad_stream_path(path: &Path) -> PathBuf {
        let mut os = path.as_os_str().to_os_string();
        os.push(":Zone.Identifier");
        PathBuf::from(os)
    }

    #[cfg(windows)]
    #[test]
    fn copy_preserves_zone_identifier() {
        let tmp = tempdir().unwrap();
        let src = tmp.path().join("descargado.txt");
        write(&src, b"hola");
        let zone = b"[ZoneTransfer]\r\nZoneId=3\r\n";
        fs::write(ad_stream_path(&src), zone).unwrap();
        let dest = tmp.path().join("dest");
        fs::create_dir_all(&dest).unwrap();
        let cancel = CancelFlag::new();
        let mut resolver = DefaultConflictResolver {
            decision: ConflictDecision::Skip,
        };
        let summary = copy_items(
            std::slice::from_ref(&src),
            &dest,
            &cancel,
            &mut resolver,
            &mut |_| {},
        );
        assert_eq!(summary.copied, 1);
        let copied = dest.join("descargado.txt");
        assert_eq!(fs::read(ad_stream_path(&copied)).unwrap(), zone);
    }

    #[test]
    fn folder_props_counts() {
        let tmp = tempdir().unwrap();
        write(&tmp.path().join("a.txt"), b"123");
        write(&tmp.path().join("sub/b.txt"), b"12");
        let props = folder_properties(tmp.path()).unwrap();
        assert_eq!(props.item_count, 3);
        assert_eq!(props.folder_count, 1);
        assert_eq!(props.file_count, 2);
        assert_eq!(props.size_bytes, 5);
    }
}
#[cfg(test)]
mod unc_test {
    use super::*;
    use std::path::Path;
    #[test]
    fn unc_components() {
        let p = Path::new(r"\\server\share\folder");
        eprintln!(
            "is_absolute={} components={:?} segs={:?}",
            p.is_absolute(),
            p.components().collect::<Vec<_>>(),
            path_segments(p)
        );
        assert!(p.is_absolute());
        assert!(!path_segments(p).is_empty());
    }
}
