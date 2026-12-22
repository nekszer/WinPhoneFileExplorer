use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use wm_core::error::AppError;
use wm_core::model::{ArchiveEntry, ArchiveListing};

const MAX_ENTRIES: usize = 3000;
const ISO_SECTOR: u64 = 2048;
const MAX_ISO_DIR_BYTES: u64 = 32 * 1024 * 1024;

pub fn list_archive(path: &Path) -> Result<ArchiveListing, AppError> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| AppError::from_io(&e, path))?;
    if !meta.is_file() {
        return Err(AppError::unsupported("La ruta no es un archivo."));
    }
    if meta.len() > 64 * 1024 * 1024 * 1024 {
        return Err(AppError::unsupported(
            "El archivo es demasiado grande para previsualizarlo.",
        ));
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "zip" => list_zip(path),
        "rar" => list_rar(path),
        "7z" => list_7z(path),
        "iso" | "img" => list_iso(path),
        _ => {
            // Detectar por firma si la extensión no es reconocida.
            let mut f = File::open(path).map_err(|e| AppError::from_io(&e, path))?;
            let mut head = [0u8; 8];
            let n = f.read(&mut head).unwrap_or(0);
            if n >= 4 && &head[..4] == b"PK\x03\x04" {
                return list_zip(path);
            }
            if n >= 4 && &head[..4] == b"Rar!" {
                return list_rar(path);
            }
            if n >= 6 && head[..6] == [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C] {
                return list_7z(path);
            }
            Err(AppError::unsupported(
                "Formato no compatible. Se pueden previsualizar ZIP, RAR, 7Z, ISO e IMG.",
            ))
        }
    }
}

pub fn is_archive_preview_extension(ext: &str) -> bool {
    matches!(
        ext.to_lowercase().as_str(),
        "zip" | "rar" | "7z" | "iso" | "img"
    )
}

fn normalize_archive_path(raw: &str) -> String {
    let replaced = raw.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in replaced.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            // No mostrar rutas que escapan de la raíz del archivo.
            return String::new();
        }
        parts.push(part);
    }
    parts.join("/")
}

fn last_component(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_to_epoch_ms(
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
) -> Option<u64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + hour * 3600 + minute * 60 + second;
    if secs < 0 {
        None
    } else {
        Some(secs as u64 * 1000)
    }
}

// ---------------------------------------------------------------------------
// ZIP
// ---------------------------------------------------------------------------

fn list_zip(path: &Path) -> Result<ArchiveListing, AppError> {
    let file = File::open(path).map_err(|e| AppError::from_io(&e, path))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        AppError::io(
            "No se pudo abrir el archivo ZIP.",
            format!("{}: {}", path.display(), e),
        )
    })?;
    let total_entries = archive.len();
    let mut entries = Vec::new();
    let mut total_bytes: u64 = 0;
    for i in 0..total_entries.min(MAX_ENTRIES) {
        let Ok(file) = archive.by_index_raw(i) else {
            continue;
        };
        let raw_name = file
            .name()
            .map(|n| n.into_owned())
            .unwrap_or_else(|_| format!("entrada-{i}"));
        let is_dir = file.is_dir() || raw_name.ends_with('/') || raw_name.ends_with('\\');
        let normalized = normalize_archive_path(&raw_name);
        if normalized.is_empty() {
            continue;
        }
        let size = if is_dir { 0 } else { file.size() };
        total_bytes = total_bytes.saturating_add(size);
        let modified_ms = file.last_modified().and_then(|dt| {
            civil_to_epoch_ms(
                dt.year() as i64,
                dt.month() as i64,
                dt.day() as i64,
                dt.hour() as i64,
                dt.minute() as i64,
                dt.second() as i64,
            )
        });
        entries.push(ArchiveEntry {
            name: last_component(&normalized),
            path: normalized,
            is_dir,
            size_bytes: size,
            modified_ms,
            encrypted: file.encrypted(),
        });
    }
    sort_entries(&mut entries);
    Ok(ArchiveListing {
        format: "ZIP".to_string(),
        entries,
        total_entries,
        total_bytes,
        truncated: total_entries > MAX_ENTRIES,
    })
}

// ---------------------------------------------------------------------------
// RAR (pure Rust, rar-reader)
// ---------------------------------------------------------------------------

fn list_rar(path: &Path) -> Result<ArchiveListing, AppError> {
    let archive =
        rar_reader::Archive::open_path(path, rar_reader::Limits::default()).map_err(|e| {
            AppError::io(
                "No se pudo abrir el archivo RAR.",
                format!("{}: {:?}", path.display(), e),
            )
        })?;
    let total_entries = archive.entries().len();
    let mut entries = Vec::new();
    let mut total_bytes: u64 = 0;
    for entry in archive.entries().iter().take(MAX_ENTRIES) {
        let is_dir = entry.is_dir();
        let normalized = normalize_archive_path(&entry.name);
        if normalized.is_empty() {
            continue;
        }
        let size = if is_dir { 0 } else { entry.size };
        total_bytes = total_bytes.saturating_add(size);
        let modified_ms = entry.modified.and_then(|dt| {
            civil_to_epoch_ms(
                dt.year as i64,
                dt.month as i64,
                dt.day as i64,
                dt.hour as i64,
                dt.minute as i64,
                dt.second as i64,
            )
        });
        entries.push(ArchiveEntry {
            name: last_component(&normalized),
            path: normalized,
            is_dir,
            size_bytes: size,
            modified_ms,
            encrypted: entry.encrypted,
        });
    }
    sort_entries(&mut entries);
    Ok(ArchiveListing {
        format: "RAR".to_string(),
        entries,
        total_entries,
        total_bytes,
        truncated: total_entries > MAX_ENTRIES,
    })
}

// ---------------------------------------------------------------------------
// 7Z
// ---------------------------------------------------------------------------

fn list_7z(path: &Path) -> Result<ArchiveListing, AppError> {
    let reader =
        sevenz_rust::SevenZReader::open(path, sevenz_rust::Password::empty()).map_err(|e| {
            AppError::io(
                "No se pudo abrir el archivo 7Z.",
                format!("{}: {}", path.display(), e),
            )
        })?;
    let archive = reader.archive();
    let total_entries = archive.files.len();
    let mut entries = Vec::new();
    let mut total_bytes: u64 = 0;
    for file in archive.files.iter().take(MAX_ENTRIES) {
        let is_dir = file.is_directory();
        let normalized = normalize_archive_path(&file.name);
        if normalized.is_empty() {
            continue;
        }
        let size = if is_dir { 0 } else { file.size() };
        total_bytes = total_bytes.saturating_add(size);
        entries.push(ArchiveEntry {
            name: last_component(&normalized),
            path: normalized,
            is_dir,
            size_bytes: size,
            modified_ms: None,
            encrypted: false,
        });
    }
    sort_entries(&mut entries);
    Ok(ArchiveListing {
        format: "7Z".to_string(),
        entries,
        total_entries,
        total_bytes,
        truncated: total_entries > MAX_ENTRIES,
    })
}

// ---------------------------------------------------------------------------
// ISO 9660 (.iso / .img con sistema ISO9660)
// ---------------------------------------------------------------------------

struct IsoRoot {
    lba: u32,
    length: u32,
}

fn parse_iso_root(buf: &[u8]) -> Option<IsoRoot> {
    if buf.len() < 190 {
        return None;
    }
    let root = &buf[156..190];
    let lba = u32::from_le_bytes([root[2], root[3], root[4], root[5]]);
    let length = u32::from_le_bytes([root[10], root[11], root[12], root[13]]);
    if lba == 0 || length == 0 {
        return None;
    }
    Some(IsoRoot { lba, length })
}

fn decode_iso_name(id: &[u8], joliet: bool) -> String {
    let raw = if joliet && id.len() >= 2 {
        let units: Vec<u16> = id
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(id).to_string()
    };
    let base = raw.split(';').next().unwrap_or(&raw).trim().to_string();
    base.trim_end_matches('.').to_string()
}

fn parse_iso_date(rec: &[u8]) -> Option<u64> {
    if rec.len() < 7 {
        return None;
    }
    let year = 1900 + rec[0] as i64;
    let month = rec[1] as i64;
    let day = rec[2] as i64;
    let hour = rec[3] as i64;
    let minute = rec[4] as i64;
    let second = rec[5] as i64;
    let offset_15min = rec[6] as i8 as i64;
    let base = civil_to_epoch_ms(year, month, day, hour, minute, second)?;
    let adjusted = (base as i64) - offset_15min * 15 * 60 * 1000;
    if adjusted < 0 {
        Some(base)
    } else {
        Some(adjusted as u64)
    }
}

fn list_iso(path: &Path) -> Result<ArchiveListing, AppError> {
    let mut file = File::open(path).map_err(|e| AppError::from_io(&e, path))?;
    let file_len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut buf = [0u8; ISO_SECTOR as usize];
    let mut primary: Option<IsoRoot> = None;
    let mut joliet: Option<IsoRoot> = None;
    let mut sector = 16u64;
    let mut found_signature = false;
    loop {
        let offset = sector * ISO_SECTOR;
        if offset + ISO_SECTOR > file_len || sector > 16 + 64 {
            break;
        }
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| AppError::from_io(&e, path))?;
        if file.read_exact(&mut buf).is_err() {
            break;
        }
        if &buf[1..6] != b"CD001" {
            if sector == 16 {
                return Err(AppError::unsupported(
                    "La imagen no contiene un sistema de archivos ISO9660 compatible.",
                ));
            }
            break;
        }
        found_signature = true;
        match buf[0] {
            1 => {
                if primary.is_none() {
                    primary = parse_iso_root(&buf);
                }
            }
            2 => {
                let esc = &buf[88..91];
                if matches!(esc, b"%/@" | b"%/C" | b"%/E") {
                    if let Some(root) = parse_iso_root(&buf) {
                        joliet = Some(root);
                    }
                }
            }
            255 => break,
            _ => {}
        }
        sector += 1;
    }
    if !found_signature {
        return Err(AppError::unsupported(
            "La imagen no contiene un sistema de archivos ISO9660 compatible.",
        ));
    }
    let use_joliet = joliet.is_some();
    let root = joliet.or(primary).ok_or_else(|| {
        AppError::unsupported("La imagen no contiene un sistema de archivos ISO9660 válido.")
    })?;
    let mut entries = Vec::new();
    let mut total_bytes: u64 = 0;
    let mut truncated = false;
    let mut visited: HashSet<(u32, u32)> = HashSet::new();
    let mut stack: Vec<(u32, u32, String, u32)> = vec![(root.lba, root.length, String::new(), 0)];
    while let Some((lba, length, prefix, depth)) = stack.pop() {
        if entries.len() >= MAX_ENTRIES {
            truncated = true;
            break;
        }
        if !visited.insert((lba, length)) {
            continue;
        }
        let length_capped = (length as u64).min(MAX_ISO_DIR_BYTES);
        let offset = lba as u64 * ISO_SECTOR;
        if offset + length_capped > file_len {
            continue;
        }
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| AppError::from_io(&e, path))?;
        let mut data = vec![0u8; length_capped as usize];
        if file.read_exact(&mut data).is_err() {
            continue;
        }
        let mut pos = 0usize;
        while pos < data.len() && entries.len() < MAX_ENTRIES {
            let rec_len = data[pos] as usize;
            if rec_len == 0 {
                let next = ((pos / ISO_SECTOR as usize) + 1) * ISO_SECTOR as usize;
                if next <= pos {
                    break;
                }
                pos = next;
                continue;
            }
            if rec_len < 34 || pos + rec_len > data.len() {
                break;
            }
            let rec = &data[pos..pos + rec_len];
            let ext_attr_len = rec[1] as usize;
            let ext_lba = u32::from_le_bytes([rec[2], rec[3], rec[4], rec[5]]);
            let data_len = u32::from_le_bytes([rec[10], rec[11], rec[12], rec[13]]);
            let flags = rec[25];
            let name_len = rec[32] as usize;
            let id_start = 33 + ext_attr_len;
            if id_start + name_len > rec.len() {
                pos += rec_len;
                continue;
            }
            let id = &rec[id_start..id_start + name_len];
            let is_dir = (flags & 0x02) != 0;
            let special = id.len() == 1 && (id[0] == 0 || id[0] == 1);
            if !special {
                let name = decode_iso_name(id, use_joliet);
                if !name.is_empty() {
                    let normalized = normalize_archive_path(&format!("{prefix}{name}"));
                    if !normalized.is_empty() {
                        let size = if is_dir { 0 } else { data_len as u64 };
                        total_bytes = total_bytes.saturating_add(size);
                        let modified_ms = parse_iso_date(&rec[18..25]);
                        entries.push(ArchiveEntry {
                            name: last_component(&normalized),
                            path: normalized.clone(),
                            is_dir,
                            size_bytes: size,
                            modified_ms,
                            encrypted: false,
                        });
                        if is_dir && depth < 16 {
                            stack.push((ext_lba, data_len, format!("{normalized}/"), depth + 1));
                        }
                    }
                }
            }
            pos += rec_len;
        }
    }
    sort_entries(&mut entries);
    let total_entries = entries.len();
    Ok(ArchiveListing {
        format: if path
            .extension()
            .map(|e| e.eq_ignore_ascii_case("img"))
            .unwrap_or(false)
        {
            "ISO9660 (IMG)".to_string()
        } else {
            "ISO9660".to_string()
        },
        entries,
        total_entries,
        total_bytes,
        truncated,
    })
}

// ---------------------------------------------------------------------------
// Extracción puntual para abrir un elemento (solo al pedirlo el usuario)
// ---------------------------------------------------------------------------

const MAX_EXTRACT_BYTES: u64 = 512 * 1024 * 1024;

fn safe_file_name(entry_path: &str) -> String {
    let base = last_component(entry_path);
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').to_string();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "archivo".to_string()
    } else {
        trimmed
    }
}

/// Extrae una sola entrada a `dest_dir` para previsualizarla/abrirla con una app externa.
pub fn extract_archive_entry(
    path: &Path,
    entry_path: &str,
    dest_dir: &Path,
) -> Result<std::path::PathBuf, AppError> {
    let target = normalize_archive_path(entry_path);
    if target.is_empty() {
        return Err(AppError::invalid_name(
            "La entrada del archivo no es válida.",
        ));
    }
    std::fs::create_dir_all(dest_dir).map_err(|e| AppError::from_io(&e, dest_dir))?;
    let dest = dest_dir.join(safe_file_name(&target));
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "zip" => extract_zip_entry(path, &target, &dest)?,
        "rar" => extract_rar_entry(path, &target, &dest)?,
        "7z" => extract_7z_entry(path, &target, &dest)?,
        "iso" | "img" => extract_iso_entry(path, &target, &dest)?,
        _ => return Err(AppError::unsupported("Formato no compatible para extraer.")),
    }
    // Si el comprimido viene de Internet, el temporal conserva la advertencia de Windows.
    wm_core::ops::copy_zone_identifier(path, &dest);
    Ok(dest)
}

fn extract_zip_entry(path: &Path, target: &str, dest: &Path) -> Result<(), AppError> {
    let file = File::open(path).map_err(|e| AppError::from_io(&e, path))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        AppError::io(
            "No se pudo abrir el archivo ZIP.",
            format!("{}: {}", path.display(), e),
        )
    })?;
    let mut found: Option<(usize, u64, bool)> = None;
    for i in 0..archive.len() {
        if let Ok(f) = archive.by_index_raw(i) {
            let raw_name = f
                .name()
                .map(|n| n.into_owned())
                .unwrap_or_else(|_| String::new());
            if normalize_archive_path(&raw_name) == target {
                found = Some((i, f.size(), f.encrypted()));
                break;
            }
        }
    }
    let Some((idx, size, encrypted)) = found else {
        return Err(AppError::new(
            wm_core::error::ErrorCode::NotFound,
            "El elemento ya no existe dentro del archivo.",
        ));
    };
    if encrypted {
        return Err(AppError::unsupported(
            "No se pueden previsualizar elementos protegidos con contraseña.",
        ));
    }
    if size > MAX_EXTRACT_BYTES {
        return Err(AppError::unsupported(
            "El elemento es demasiado grande para extraerlo.",
        ));
    }
    let mut entry = archive.by_index(idx).map_err(|e| {
        AppError::io(
            "No se pudo leer el elemento del ZIP.",
            format!("{}: {}", target, e),
        )
    })?;
    let mut out = File::create(dest).map_err(|e| AppError::from_io(&e, dest))?;
    std::io::copy(&mut entry, &mut out).map_err(|e| AppError::from_io(&e, dest))?;
    Ok(())
}

fn extract_rar_entry(path: &Path, target: &str, dest: &Path) -> Result<(), AppError> {
    let mut archive =
        rar_reader::Archive::open_path(path, rar_reader::Limits::default()).map_err(|e| {
            AppError::io(
                "No se pudo abrir el archivo RAR.",
                format!("{}: {:?}", path.display(), e),
            )
        })?;
    let found = archive
        .entries()
        .iter()
        .position(|e| e.is_file() && normalize_archive_path(&e.name) == target);
    let Some(idx) = found else {
        return Err(AppError::new(
            wm_core::error::ErrorCode::NotFound,
            "El elemento ya no existe dentro del archivo.",
        ));
    };
    let entry = &archive.entries()[idx];
    if entry.encrypted {
        return Err(AppError::unsupported(
            "No se pueden previsualizar elementos protegidos con contraseña.",
        ));
    }
    if entry.size > MAX_EXTRACT_BYTES {
        return Err(AppError::unsupported(
            "El elemento es demasiado grande para extraerlo.",
        ));
    }
    let mut out = File::create(dest).map_err(|e| AppError::from_io(&e, dest))?;
    archive
        .extract(idx, &mut out)
        .map_err(|e| AppError::io("No se pudo extraer el elemento del RAR.", format!("{e:?}")))?;
    Ok(())
}

fn extract_7z_entry(path: &Path, target: &str, dest: &Path) -> Result<(), AppError> {
    let mut reader = sevenz_rust::SevenZReader::open(path, sevenz_rust::Password::empty())
        .map_err(|e| {
            AppError::io(
                "No se pudo abrir el archivo 7Z.",
                format!("{}: {}", path.display(), e),
            )
        })?;
    // Validar que exista y su tamaño antes de extraer.
    let found = reader
        .archive()
        .files
        .iter()
        .find(|f| !f.is_directory() && normalize_archive_path(&f.name) == target);
    let Some(meta) = found else {
        return Err(AppError::new(
            wm_core::error::ErrorCode::NotFound,
            "El elemento ya no existe dentro del archivo.",
        ));
    };
    if meta.size() > MAX_EXTRACT_BYTES {
        return Err(AppError::unsupported(
            "El elemento es demasiado grande para extraerlo.",
        ));
    }
    let mut extracted = false;
    let target_owned = target.to_string();
    let dest_buf = dest.to_path_buf();
    let result = reader.for_each_entries(|entry, content| {
        if !entry.is_directory() && normalize_archive_path(entry.name()) == target_owned {
            let mut out = File::create(&dest_buf)?;
            std::io::copy(content, &mut out)?;
            extracted = true;
            return Ok(false);
        }
        Ok(true)
    });
    if let Err(e) = result {
        let _ = std::fs::remove_file(dest);
        return Err(AppError::io(
            "No se pudo extraer el elemento del 7Z.",
            e.to_string(),
        ));
    }
    if !extracted {
        return Err(AppError::new(
            wm_core::error::ErrorCode::NotFound,
            "El elemento ya no existe dentro del archivo.",
        ));
    }
    Ok(())
}

fn extract_iso_entry(path: &Path, target: &str, dest: &Path) -> Result<(), AppError> {
    let mut file = File::open(path).map_err(|e| AppError::from_io(&e, path))?;
    let file_len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let (root, use_joliet) = open_iso_root(&mut file, path, file_len)?;
    let components: Vec<&str> = target.split('/').collect();
    let mut current = root;
    for (ci, component) in components.iter().enumerate() {
        let is_last = ci == components.len() - 1;
        let data = read_iso_directory(&mut file, path, file_len, &current, use_joliet)?;
        let mut found = None;
        for rec in data {
            if rec.name.eq_ignore_ascii_case(component) {
                found = Some(rec);
                break;
            }
        }
        let Some(rec) = found else {
            return Err(AppError::new(
                wm_core::error::ErrorCode::NotFound,
                "El elemento ya no existe dentro de la imagen.",
            ));
        };
        if is_last {
            if rec.is_dir {
                return Err(AppError::unsupported(
                    "La entrada seleccionada es una carpeta.",
                ));
            }
            if rec.size > MAX_EXTRACT_BYTES {
                return Err(AppError::unsupported(
                    "El elemento es demasiado grande para extraerlo.",
                ));
            }
            let offset = rec.lba as u64 * ISO_SECTOR;
            if offset + rec.size > file_len {
                return Err(AppError::unsupported(
                    "El elemento está fuera de los límites de la imagen.",
                ));
            }
            file.seek(SeekFrom::Start(offset))
                .map_err(|e| AppError::from_io(&e, path))?;
            let mut out = File::create(dest).map_err(|e| AppError::from_io(&e, dest))?;
            let mut remaining = rec.size;
            let mut buf = [0u8; 64 * 1024];
            while remaining > 0 {
                let to_read = remaining.min(buf.len() as u64) as usize;
                file.read_exact(&mut buf[..to_read])
                    .map_err(|e| AppError::from_io(&e, path))?;
                out.write_all(&buf[..to_read])
                    .map_err(|e| AppError::from_io(&e, dest))?;
                remaining -= to_read as u64;
            }
            return Ok(());
        }
        if !rec.is_dir {
            return Err(AppError::new(
                wm_core::error::ErrorCode::NotFound,
                "El elemento ya no existe dentro de la imagen.",
            ));
        }
        current = IsoRoot {
            lba: rec.lba,
            length: rec.data_length,
        };
    }
    Err(AppError::new(
        wm_core::error::ErrorCode::NotFound,
        "El elemento ya no existe dentro de la imagen.",
    ))
}

struct IsoRawEntry {
    name: String,
    is_dir: bool,
    lba: u32,
    data_length: u32,
    size: u64,
}

fn read_iso_directory(
    file: &mut File,
    path: &Path,
    file_len: u64,
    root: &IsoRoot,
    use_joliet: bool,
) -> Result<Vec<IsoRawEntry>, AppError> {
    let length_capped = (root.length as u64).min(MAX_ISO_DIR_BYTES);
    let offset = root.lba as u64 * ISO_SECTOR;
    if offset + length_capped > file_len {
        return Ok(Vec::new());
    }
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| AppError::from_io(&e, path))?;
    let mut data = vec![0u8; length_capped as usize];
    if file.read_exact(&mut data).is_err() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        let rec_len = data[pos] as usize;
        if rec_len == 0 {
            let next = ((pos / ISO_SECTOR as usize) + 1) * ISO_SECTOR as usize;
            if next <= pos {
                break;
            }
            pos = next;
            continue;
        }
        if rec_len < 34 || pos + rec_len > data.len() {
            break;
        }
        let rec = &data[pos..pos + rec_len];
        let ext_attr_len = rec[1] as usize;
        let ext_lba = u32::from_le_bytes([rec[2], rec[3], rec[4], rec[5]]);
        let data_len = u32::from_le_bytes([rec[10], rec[11], rec[12], rec[13]]);
        let flags = rec[25];
        let name_len = rec[32] as usize;
        let id_start = 33 + ext_attr_len;
        if id_start + name_len <= rec.len() {
            let id = &rec[id_start..id_start + name_len];
            let special = id.len() == 1 && (id[0] == 0 || id[0] == 1);
            if !special {
                let name = decode_iso_name(id, use_joliet);
                if !name.is_empty() {
                    let is_dir = (flags & 0x02) != 0;
                    out.push(IsoRawEntry {
                        name,
                        is_dir,
                        lba: ext_lba,
                        data_length: data_len,
                        size: if is_dir { 0 } else { data_len as u64 },
                    });
                }
            }
        }
        pos += rec_len;
    }
    Ok(out)
}

fn open_iso_root(file: &mut File, path: &Path, file_len: u64) -> Result<(IsoRoot, bool), AppError> {
    let mut buf = [0u8; ISO_SECTOR as usize];
    let mut primary: Option<IsoRoot> = None;
    let mut joliet: Option<IsoRoot> = None;
    let mut found_signature = false;
    for sector in 16u64..=(16 + 64) {
        let offset = sector * ISO_SECTOR;
        if offset + ISO_SECTOR > file_len {
            break;
        }
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| AppError::from_io(&e, path))?;
        if file.read_exact(&mut buf).is_err() {
            break;
        }
        if &buf[1..6] != b"CD001" {
            if sector == 16 {
                return Err(AppError::unsupported(
                    "La imagen no contiene un sistema de archivos ISO9660 compatible.",
                ));
            }
            break;
        }
        found_signature = true;
        match buf[0] {
            1 => {
                if primary.is_none() {
                    primary = parse_iso_root(&buf);
                }
            }
            2 => {
                let esc = &buf[88..91];
                if matches!(esc, b"%/@" | b"%/C" | b"%/E") {
                    if let Some(root) = parse_iso_root(&buf) {
                        joliet = Some(root);
                    }
                }
            }
            255 => break,
            _ => {}
        }
    }
    if !found_signature {
        return Err(AppError::unsupported(
            "La imagen no contiene un sistema de archivos ISO9660 compatible.",
        ));
    }
    let use_joliet = joliet.is_some();
    let root = joliet.or(primary).ok_or_else(|| {
        AppError::unsupported("La imagen no contiene un sistema de archivos ISO9660 válido.")
    })?;
    Ok((root, use_joliet))
}

fn sort_entries(entries: &mut [ArchiveEntry]) {
    entries.sort_by(|a, b| {
        a.path
            .to_lowercase()
            .cmp(&b.path.to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn lists_zip_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("prueba.zip");
        {
            let file = File::create(&path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            writer.add_directory("carpeta/", opts).unwrap();
            writer.start_file("carpeta/hola.txt", opts).unwrap();
            writer.write_all(b"hola mundo").unwrap();
            writer.start_file("raiz.txt", opts).unwrap();
            writer.write_all(b"abc").unwrap();
            writer.finish().unwrap();
        }
        let listing = list_archive(&path).unwrap();
        assert_eq!(listing.format, "ZIP");
        assert_eq!(listing.entries.len(), 3);
        assert!(listing
            .entries
            .iter()
            .any(|e| e.path == "carpeta/hola.txt" && e.size_bytes == 10));
        assert!(listing
            .entries
            .iter()
            .any(|e| e.path == "carpeta" && e.is_dir));
        assert_eq!(listing.total_bytes, 13);
    }

    #[cfg(windows)]
    #[test]
    fn propagates_zone_identifier_to_extracted_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("descargado.zip");
        {
            let file = File::create(&path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();
            writer.start_file("hola.txt", opts).unwrap();
            writer.write_all(b"hola").unwrap();
            writer.finish().unwrap();
        }
        let zone = b"[ZoneTransfer]\r\nZoneId=3\r\n";
        let mut zone_src = path.as_os_str().to_os_string();
        zone_src.push(":Zone.Identifier");
        std::fs::write(std::path::PathBuf::from(zone_src), zone).unwrap();

        let out_dir = tmp.path().join("out");
        let dest = extract_archive_entry(&path, "hola.txt", &out_dir).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"hola");
        let mut zone_dst = dest.as_os_str().to_os_string();
        zone_dst.push(":Zone.Identifier");
        assert_eq!(
            std::fs::read(std::path::PathBuf::from(zone_dst)).unwrap(),
            zone
        );
    }

    #[test]
    fn lists_7z_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("origen");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("uno.txt"), b"hola").unwrap();
        std::fs::write(src.join("sub/dos.txt"), b"mundo").unwrap();
        let path = tmp.path().join("prueba.7z");
        let mut writer = sevenz_rust::SevenZWriter::create(&path).unwrap();
        writer.push_source_path(&src, |_| true).unwrap();
        writer.finish().unwrap();
        let listing = list_archive(&path).unwrap();
        assert_eq!(listing.format, "7Z");
        assert!(listing
            .entries
            .iter()
            .any(|e| e.path.ends_with("uno.txt") && e.size_bytes == 4));
        assert!(listing
            .entries
            .iter()
            .any(|e| e.path.ends_with("sub/dos.txt")));
    }

    #[test]
    fn rejects_non_iso_img() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("malo.img");
        std::fs::write(&path, b"esto no es iso").unwrap();
        let err = list_archive(&path).unwrap_err();
        assert_eq!(err.code, wm_core::error::ErrorCode::Unsupported);
    }

    fn write_dir_record(
        buf: &mut [u8],
        pos: usize,
        lba: u32,
        len: u32,
        is_dir: bool,
        id: &[u8],
    ) -> usize {
        let base_len = 33 + id.len();
        let rec_len = base_len + (base_len % 2);
        let r = &mut buf[pos..pos + rec_len];
        r.fill(0);
        r[0] = rec_len as u8;
        r[2..6].copy_from_slice(&lba.to_le_bytes());
        r[6..10].copy_from_slice(&lba.to_be_bytes());
        r[10..14].copy_from_slice(&len.to_le_bytes());
        r[14..18].copy_from_slice(&len.to_be_bytes());
        r[18..25].copy_from_slice(&[126, 1, 2, 3, 4, 5, 0]);
        r[25] = if is_dir { 0x02 } else { 0 };
        r[28..30].copy_from_slice(&1u16.to_le_bytes());
        r[30..32].copy_from_slice(&1u16.to_be_bytes());
        r[32] = id.len() as u8;
        r[33..33 + id.len()].copy_from_slice(id);
        pos + rec_len
    }

    #[test]
    fn lists_iso_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("prueba.iso");
        let sectors = 24usize;
        let mut img = vec![0u8; sectors * ISO_SECTOR as usize];
        // PVD at sector 16.
        let pvd = 16 * ISO_SECTOR as usize;
        img[pvd] = 1;
        img[pvd + 1..pvd + 6].copy_from_slice(b"CD001");
        img[pvd + 6] = 1;
        // Root record at offset 156.
        write_dir_record(&mut img, pvd + 156, 20, ISO_SECTOR as u32, true, &[0]);
        // Terminator at sector 17.
        let term = 17 * ISO_SECTOR as usize;
        img[term] = 255;
        img[term + 1..term + 6].copy_from_slice(b"CD001");
        // Root directory at sector 20.
        let root = 20 * ISO_SECTOR as usize;
        let mut pos = root;
        pos = write_dir_record(&mut img, pos, 20, ISO_SECTOR as u32, true, &[0]);
        pos = write_dir_record(&mut img, pos, 20, ISO_SECTOR as u32, true, &[1]);
        pos = write_dir_record(&mut img, pos, 21, 5, false, b"HOLA.TXT;1");
        pos = write_dir_record(&mut img, pos, 22, ISO_SECTOR as u32, true, b"CARPETA");
        let _ = pos;
        // Subdirectory at sector 22.
        let sub = 22 * ISO_SECTOR as usize;
        let mut pos = sub;
        pos = write_dir_record(&mut img, pos, 22, ISO_SECTOR as u32, true, &[0]);
        pos = write_dir_record(&mut img, pos, 20, ISO_SECTOR as u32, true, &[1]);
        let _ = write_dir_record(&mut img, pos, 21, 5, false, b"INTERIOR.TXT;1");
        // File data at sector 21.
        img[21 * ISO_SECTOR as usize..21 * ISO_SECTOR as usize + 5].copy_from_slice(b"hola\n");
        std::fs::write(&path, &img).unwrap();

        let listing = list_archive(&path).unwrap();
        assert_eq!(listing.format, "ISO9660");
        assert!(listing
            .entries
            .iter()
            .any(|e| e.path == "HOLA.TXT" && e.size_bytes == 5));
        assert!(listing
            .entries
            .iter()
            .any(|e| e.path == "CARPETA" && e.is_dir));
        assert!(listing
            .entries
            .iter()
            .any(|e| e.path == "CARPETA/INTERIOR.TXT"));
    }
}
