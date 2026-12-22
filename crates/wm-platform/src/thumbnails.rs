use base64::Engine;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use wm_core::error::{AppError, ErrorCode};

const MAX_INPUT_BYTES: u64 = 50 * 1024 * 1024;
const MAX_PIXELS: u64 = 80_000_000;
const CACHE_BUDGET_BYTES: u64 = 200 * 1024 * 1024;

fn fnv1a(key: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in key.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn epoch_ms(t: Option<SystemTime>) -> u64 {
    t.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn cache_key(path: &Path, dimension: u32) -> (String, u64, u64) {
    let meta = fs::symlink_metadata(path).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .map(Some)
        .unwrap_or(None)
        .map(|t| epoch_ms(Some(t)))
        .unwrap_or(0);
    let key = format!(
        "{}|{}|{}|{}",
        path.to_string_lossy().to_lowercase(),
        size,
        mtime,
        dimension
    );
    (format!("{:016x}.jpg", fnv1a(&key)), size, mtime)
}

fn prune_cache(cache_dir: &Path) {
    let Ok(rd) = fs::read_dir(cache_dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total: u64 = 0;
    for e in rd.flatten() {
        let p = e.path();
        let Ok(m) = e.metadata() else { continue };
        if !m.is_file() {
            continue;
        }
        if p.file_name()
            .map(|n| n.to_string_lossy().starts_with(".wm-tmp-"))
            .unwrap_or(false)
        {
            let _ = fs::remove_file(&p);
            continue;
        }
        total += m.len();
        files.push((p, m.len(), m.modified().unwrap_or(UNIX_EPOCH)));
    }
    if total <= CACHE_BUDGET_BYTES {
        return;
    }
    files.sort_by_key(|(_, _, t)| *t);
    for (p, len, _) in files {
        if total <= CACHE_BUDGET_BYTES * 9 / 10 {
            break;
        }
        if fs::remove_file(&p).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

/// Devuelve una data URL JPEG con la miniatura (y la guarda en caché LRU acotada).
pub fn thumbnail_data_url(
    path: &Path,
    dimension: u32,
    cache_dir: &Path,
) -> Result<String, AppError> {
    let dimension = dimension.clamp(32, 512);
    let meta = fs::symlink_metadata(path).map_err(|e| AppError::from_io(&e, path))?;
    if !meta.is_file() {
        return Err(AppError::unsupported(
            "Solo se generan miniaturas de archivos.",
        ));
    }
    if meta.len() > MAX_INPUT_BYTES {
        return Err(AppError::unsupported(
            "El archivo es demasiado grande para una miniatura.",
        ));
    }
    let (key, _, _) = cache_key(path, dimension);
    let _ = fs::create_dir_all(cache_dir);
    let cache_file = cache_dir.join(&key);
    if let Ok(bytes) = fs::read(&cache_file) {
        if !bytes.is_empty() {
            return Ok(format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            ));
        }
    }

    let reader = image::ImageReader::open(path)
        .map_err(|e| {
            AppError::io(
                "No se pudo abrir la imagen.",
                format!("{}: {}", path.display(), e),
            )
        })?
        .with_guessed_format()
        .map_err(|e| {
            AppError::io(
                "No se pudo leer la imagen.",
                format!("{}: {}", path.display(), e),
            )
        })?;
    let (w, h) = reader
        .into_dimensions()
        .map_err(|_| AppError::unsupported("Formato de imagen no soportado."))?;
    if (w as u64) * (h as u64) > MAX_PIXELS {
        return Err(AppError::unsupported("La imagen es demasiado grande."));
    }
    let reader = image::ImageReader::open(path)
        .map_err(|e| {
            AppError::io(
                "No se pudo abrir la imagen.",
                format!("{}: {}", path.display(), e),
            )
        })?
        .with_guessed_format()
        .map_err(|e| {
            AppError::io(
                "No se pudo leer la imagen.",
                format!("{}: {}", path.display(), e),
            )
        })?;
    let img = reader
        .decode()
        .map_err(|_| AppError::unsupported("Formato de imagen no soportado."))?;
    let thumb = img.thumbnail(dimension, dimension);
    let rgb = thumb.to_rgb8();
    let mut buf: Vec<u8> = Vec::new();
    let cursor = Cursor::new(&mut buf);
    let dynimg = image::DynamicImage::ImageRgb8(rgb);
    dynimg
        .write_to(&mut { cursor }, image::ImageFormat::Jpeg)
        .map_err(|e| AppError::io("No se pudo generar la miniatura.", e.to_string()))?;

    // Escritura atómica de caché.
    let tmp = cache_dir.join(format!(".wm-tmp-{}-{}", std::process::id(), fnv1a(&key)));
    if fs::write(&tmp, &buf).is_ok() {
        let _ = fs::rename(&tmp, &cache_file);
    }
    prune_cache(cache_dir);

    Ok(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&buf)
    ))
}

/// Convierte un archivo de icono (.ico/.png) en una data URL PNG con transparencia.
pub fn icon_data_url(path: &Path, dimension: u32) -> Result<String, AppError> {
    let dimension = dimension.clamp(16, 256);
    let meta = fs::symlink_metadata(path).map_err(|e| AppError::from_io(&e, path))?;
    if !meta.is_file() {
        return Err(AppError::unsupported("La ruta del icono no es un archivo."));
    }
    if meta.len() > 10 * 1024 * 1024 {
        return Err(AppError::unsupported(
            "El archivo de icono es demasiado grande.",
        ));
    }
    let reader = image::ImageReader::open(path)
        .map_err(|e| {
            AppError::io(
                "No se pudo abrir el icono.",
                format!("{}: {}", path.display(), e),
            )
        })?
        .with_guessed_format()
        .map_err(|_| AppError::unsupported("Formato de icono no soportado."))?;
    let (w, h) = reader
        .into_dimensions()
        .map_err(|_| AppError::unsupported("Formato de icono no soportado."))?;
    if (w as u64) * (h as u64) > MAX_PIXELS {
        return Err(AppError::unsupported("El icono es demasiado grande."));
    }
    let reader = image::ImageReader::open(path)
        .map_err(|e| {
            AppError::io(
                "No se pudo abrir el icono.",
                format!("{}: {}", path.display(), e),
            )
        })?
        .with_guessed_format()
        .map_err(|_| AppError::unsupported("Formato de icono no soportado."))?;
    let img = reader
        .decode()
        .map_err(|_| AppError::unsupported("Formato de icono no soportado."))?;
    let thumb = img.thumbnail(dimension, dimension).to_rgba8();
    let mut buf: Vec<u8> = Vec::new();
    let cursor = Cursor::new(&mut buf);
    image::DynamicImage::ImageRgba8(thumb)
        .write_to(&mut { cursor }, image::ImageFormat::Png)
        .map_err(|e| AppError::io("No se pudo generar el icono.", e.to_string()))?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&buf)
    ))
}

#[allow(dead_code)]
fn _assert_code(_c: ErrorCode) {}
