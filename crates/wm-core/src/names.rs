use crate::error::AppError;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameStyle {
    Windows,
    Unix,
}

pub fn current_style() -> NameStyle {
    if cfg!(windows) {
        NameStyle::Windows
    } else {
        NameStyle::Unix
    }
}

pub fn validate_name(name: &str, style: NameStyle) -> Result<(), AppError> {
    if name.is_empty() {
        return Err(AppError::invalid_name("El nombre no puede estar vacío."));
    }
    if name == "." || name == ".." {
        return Err(AppError::invalid_name("El nombre no puede ser . ni .."));
    }
    if name.contains('\0') {
        return Err(AppError::invalid_name(
            "El nombre contiene un carácter nulo.",
        ));
    }
    if name.contains('/') || name.contains('\\') {
        return Err(AppError::invalid_name(
            "El nombre no puede contener separadores de ruta.",
        ));
    }
    if name.chars().any(|c| (c as u32) < 0x20) {
        return Err(AppError::invalid_name(
            "El nombre contiene caracteres de control.",
        ));
    }
    match style {
        NameStyle::Windows => {
            const INVALID: &[char] = &['<', '>', ':', '"', '|', '?', '*'];
            if name.chars().any(|c| INVALID.contains(&c)) {
                return Err(AppError::invalid_name(
                    "El nombre contiene caracteres no permitidos en Windows.",
                ));
            }
            if name.ends_with(' ') || name.ends_with('.') {
                return Err(AppError::invalid_name(
                    "El nombre no puede terminar con espacio ni punto.",
                ));
            }
            if name.encode_utf16().count() > 255 {
                return Err(AppError::invalid_name("El nombre es demasiado largo."));
            }
            let base = name.split('.').next().unwrap_or(name).trim_end();
            let upper = base.to_uppercase();
            let reserved = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
                || ((upper.starts_with("COM") || upper.starts_with("LPT"))
                    && upper.len() == 4
                    && upper.as_bytes()[3].is_ascii_digit()
                    && upper.as_bytes()[3] != b'0');
            if reserved {
                return Err(AppError::invalid_name(
                    "El nombre está reservado por el sistema.",
                ));
            }
        }
        NameStyle::Unix => {
            if name.len() > 255 {
                return Err(AppError::invalid_name("El nombre es demasiado largo."));
            }
        }
    }
    Ok(())
}

/// Une un nombre validado a una carpeta padre, garantizando un solo componente.
pub fn join_child(parent: &Path, name: &str, style: NameStyle) -> Result<PathBuf, AppError> {
    validate_name(name, style)?;
    Ok(parent.join(name))
}

/// Divide nombre base y extensión (incluyendo el punto). Los dotfiles no tienen extensión.
pub fn split_stem_ext(name: &str) -> (&str, &str) {
    if let Some(idx) = name.rfind('.') {
        if idx > 0 && idx < name.len() - 1 {
            return (&name[..idx], &name[idx..]);
        }
    }
    (name, "")
}

pub fn unique_name_in(dir: &Path, original: &str, suffix_style: UniqueStyle) -> PathBuf {
    let (stem, ext) = split_stem_ext(original);
    let first = match suffix_style {
        UniqueStyle::KeepBoth => format!("{stem} (2){ext}"),
        UniqueStyle::Copy => format!("{stem} - Copia{ext}"),
    };
    let mut candidate = dir.join(&first);
    if !candidate.exists() {
        return candidate;
    }
    let lab = match suffix_style {
        UniqueStyle::KeepBoth => format!("{stem} ({{n}}){ext}"),
        UniqueStyle::Copy => format!("{stem} - Copia ({{n}}){ext}"),
    };
    let start = if matches!(suffix_style, UniqueStyle::KeepBoth) {
        3
    } else {
        2
    };
    for n in start..10_000 {
        candidate = dir.join(lab.replace("{n}", &n.to_string()));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(lab.replace("{n}", &format!("{}-2", std::process::id())))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UniqueStyle {
    KeepBoth,
    Copy,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_windows_names() {
        let bad = [
            "", ".", "..", "a/b", "a\\b", "a:b", "CON", "nul.txt", "com1", "trail ", "trail.",
            "a\u{0}b",
        ];
        for name in bad {
            assert!(
                validate_name(name, NameStyle::Windows).is_err(),
                "should reject {name:?}"
            );
        }
        let good = [
            "normal.txt",
            "CONTRATO",
            "com10",
            "a.b.c",
            "Árbol 1.txt",
            ".gitignore",
        ];
        for name in good {
            assert!(
                validate_name(name, NameStyle::Windows).is_ok(),
                "should accept {name:?}"
            );
        }
    }

    #[test]
    fn splits_extensions() {
        assert_eq!(split_stem_ext("a.tar.gz"), ("a.tar", ".gz"));
        assert_eq!(split_stem_ext("foto.jpg"), ("foto", ".jpg"));
        assert_eq!(split_stem_ext(".gitignore"), (".gitignore", ""));
        assert_eq!(split_stem_ext("sin_extension"), ("sin_extension", ""));
    }
}
