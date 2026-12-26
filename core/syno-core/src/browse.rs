//! Pastas que este aparelho mostra aos outros. Todo caminho vem de fora:
//! é relativo à raiz e nunca sai dela, nem por atalhos do sistema de arquivos.

use crate::files::is_part;
use std::io;
use std::path::{Component, Path, PathBuf};
use syno_protocol::{FileAccessError, FileEntry, FileListing};

/// Pastas maiores que isto chegam cortadas, com aviso.
const MAX_ENTRIES: usize = 5_000;

type Result<T> = std::result::Result<T, FileAccessError>;

pub(crate) fn resolve(root: Option<&Path>, path: &str) -> Result<PathBuf> {
    let root = root.ok_or(FileAccessError::NoAccess)?.canonicalize().map_err(explain)?;
    let relative = Path::new(path);
    if !relative.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(FileAccessError::Denied);
    }
    let full = root.join(relative).canonicalize().map_err(explain)?;
    if full.starts_with(&root) { Ok(full) } else { Err(FileAccessError::Denied) }
}

pub(crate) fn list(root: Option<&Path>, path: &str) -> Result<FileListing> {
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(resolve(root, path)?).map_err(explain)? {
        let Ok(entry) = entry else { continue };
        // Sem nome legível não daria para pedir de volta.
        let Ok(name) = entry.file_name().into_string() else { continue };
        if is_part(&name) {
            continue;
        }
        let Ok(metadata) = std::fs::metadata(entry.path()) else { continue };
        if !metadata.is_dir() && !metadata.is_file() {
            continue;
        }
        entries.push(FileEntry {
            name,
            is_dir: metadata.is_dir(),
            size: if metadata.is_file() { metadata.len() } else { 0 },
            modified: metadata.modified().ok().map(Into::into),
        });
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    let truncated = entries.len() > MAX_ENTRIES;
    entries.truncate(MAX_ENTRIES);
    Ok(FileListing { entries, truncated, thumbnails: cfg!(target_os = "android"), can_create: true })
}

/// Cria uma pasta dentro de `path`. Nunca mexe no que já existe.
pub(crate) fn create_folder(root: Option<&Path>, path: &str, name: &str) -> Result<()> {
    let mut parts = Path::new(name).components();
    let plain = matches!((parts.next(), parts.next()), (Some(Component::Normal(only)), None) if only == name);
    // Os sinais são os que o armazenamento do Android e cartões FAT recusam.
    if !plain || name.trim() != name || name.len() > 255 || name.contains(|c: char| c.is_control() || r#""*:<>?|\/"#.contains(c)) {
        return Err(FileAccessError::BadName);
    }
    std::fs::create_dir(resolve(root, path)?.join(name)).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => FileAccessError::Exists,
        _ => explain(e),
    })
}

/// Caminho real de um arquivo comum.
pub(crate) fn file(root: Option<&Path>, path: &str) -> Result<PathBuf> {
    let full = resolve(root, path)?;
    if std::fs::metadata(&full).map_err(explain)?.is_file() { Ok(full) } else { Err(FileAccessError::NotFound) }
}

pub(crate) fn open(root: Option<&Path>, path: &str) -> Result<(String, std::fs::File)> {
    // Só arquivo comum: um pipe travaria à espera de quem escreve.
    let full = file(root, path)?;
    let name = full.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ok((name, std::fs::File::open(&full).map_err(explain)?))
}

fn explain(e: io::Error) -> FileAccessError {
    match e.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => FileAccessError::NotFound,
        io::ErrorKind::PermissionDenied => FileAccessError::Denied,
        _ => {
            tracing::warn!("pasta não lida: {e}");
            FileAccessError::Failed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_outside_the_root_is_reachable() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("raiz");
        std::fs::create_dir_all(root.join("fotos")).unwrap();
        std::fs::write(dir.path().join("segredo"), "x").unwrap();
        std::fs::write(root.join("fotos/a.jpg"), "a").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.path(), root.join("atalho")).unwrap();

        let root = Some(root.as_path());
        for path in ["..", "../segredo", "fotos/../../segredo", "/etc", "/etc/passwd"] {
            assert_eq!(resolve(root, path), Err(FileAccessError::Denied), "{path}");
        }
        #[cfg(unix)]
        for path in ["atalho", "atalho/segredo"] {
            assert_eq!(resolve(root, path), Err(FileAccessError::Denied), "{path}");
        }
        assert!(open(root, "fotos/a.jpg").is_ok());
        assert_eq!(open(root, "fotos").unwrap_err(), FileAccessError::NotFound);
        assert_eq!(list(root, "nada").unwrap_err(), FileAccessError::NotFound);
        assert_eq!(list(None, "").unwrap_err(), FileAccessError::NoAccess);
    }

    #[test]
    fn new_folders_stay_inside_and_replace_nothing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("arquivo"), "x").unwrap();
        let root = Some(dir.path());
        assert_eq!(create_folder(root, "", "Viagem de março"), Ok(()));
        assert_eq!(create_folder(root, "Viagem de março", "dia 1"), Ok(()));
        assert!(dir.path().join("Viagem de março/dia 1").is_dir());
        for name in ["Viagem de março", "arquivo"] {
            assert_eq!(create_folder(root, "", name), Err(FileAccessError::Exists), "{name}");
        }
        for name in ["", ".", "..", "a/b", "a/", "/a", r"a\b", "a:b", " a", "a ", "a\nb"] {
            assert_eq!(create_folder(root, "", name), Err(FileAccessError::BadName), "{name}");
        }
        assert_eq!(create_folder(root, "..", "a"), Err(FileAccessError::Denied));
        assert_eq!(create_folder(root, "nada", "a"), Err(FileAccessError::NotFound));
        assert_eq!(create_folder(None, "", "a"), Err(FileAccessError::NoAccess));
    }

    #[test]
    fn folders_come_first_and_unfinished_files_are_hidden() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "oi").unwrap();
        std::fs::write(dir.path().join(".syno-1.part"), "").unwrap();
        std::fs::create_dir(dir.path().join("z")).unwrap();
        let listing = list(Some(dir.path()), "").unwrap();
        let names: Vec<_> = listing.entries.iter().map(|e| (e.name.as_str(), e.is_dir, e.size)).collect();
        assert_eq!(names, [("z", true, 0), ("a.txt", false, 2)]);
        assert!(!listing.truncated && listing.entries[1].modified.is_some());
    }
}
