//! Folder walking: which roots are scanned, and which audio files lie below them.
//! Read-only; never follows symlinks or junctions; never opens cloud-only placeholders.
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use super::formats;

pub const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
pub const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
pub const FILE_ATTRIBUTE_OFFLINE: u32 = 0x1000;
pub const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x40000;
pub const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x400000;

#[derive(Debug, Clone)]
pub struct Found {
    pub path: PathBuf,
    pub size: u64,
    pub mtime_ms: i64,
    /// OneDrive "online-only" placeholder: opening it would download it.
    pub cloud: bool,
    /// Index into the roots list.
    pub root: usize,
}

#[cfg(windows)]
pub fn attrs(md: &std::fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes()
}
#[cfg(not(windows))]
pub fn attrs(_md: &std::fs::Metadata) -> u32 {
    0
}

pub fn is_cloud_only(attrs: u32) -> bool {
    attrs & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE) != 0
}

pub fn mtime_ms(md: &std::fs::Metadata) -> i64 {
    md.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Case-insensitive, slash-insensitive key for comparing paths.
pub fn key(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// True when `path` equals `root` or lies inside it.
pub fn is_under(root: &str, path: &str) -> bool {
    let (r, p) = (key(root), key(path));
    p == r || p.strip_prefix(&r).is_some_and(|rest| rest.starts_with('\\'))
}

/// The folders to scan: every library folder plus the downloads folder, trimmed, without
/// duplicates and without folders that lie inside another one.
pub fn effective_roots(library_folders: &[String], music_dir: &str) -> Vec<PathBuf> {
    let mut all: Vec<String> = Vec::new();
    for f in library_folders.iter().map(String::as_str).chain(std::iter::once(music_dir)) {
        let f = f.trim();
        if !f.is_empty() && !all.iter().any(|a| key(a) == key(f)) {
            all.push(f.to_string());
        }
    }
    let keep: Vec<String> = all
        .iter()
        .filter(|f| !all.iter().any(|o| key(o) != key(f) && is_under(o, f)))
        .cloned()
        .collect();
    keep.into_iter().map(PathBuf::from).collect()
}

/// Index of the root containing `path`.
pub fn root_of(roots: &[PathBuf], path: &str) -> Option<usize> {
    roots.iter().position(|r| is_under(&r.to_string_lossy(), path))
}

fn skip_dir_name(name: &str) -> bool {
    name.starts_with('.')
        || name.eq_ignore_ascii_case("$RECYCLE.BIN")
        || name.eq_ignore_ascii_case("System Volume Information")
        || name.eq_ignore_ascii_case("$Recycle.Bin")
}

/// Hidden files. Windows: none by name (hidden is a file attribute there, and only hidden
/// folders are skipped). Linux: dot-files, which is how files are hidden there; this also drops
/// macOS `._*` resource-fork files that look like audio files but aren't.
#[cfg(windows)]
fn skip_file_name(_name: &str) -> bool {
    false
}
#[cfg(not(windows))]
fn skip_file_name(name: &str) -> bool {
    name.starts_with('.')
}

/// Walk one root, calling `on_file` for each audio file. Returns false when the root itself
/// cannot be opened (unplugged drive, no permission).
pub fn walk_root(root: &Path, root_idx: usize, exclude: &[PathBuf], on_file: &mut dyn FnMut(Found)) -> bool {
    if std::fs::read_dir(root).is_err() {
        return false;
    }
    let walker = WalkDir::new(root).follow_links(false).into_iter().filter_entry(|e| {
        if e.depth() == 0 {
            return true;
        }
        let ft = e.file_type();
        if ft.is_symlink() {
            return false;
        }
        if ft.is_dir() {
            if skip_dir_name(&e.file_name().to_string_lossy()) {
                return false;
            }
            if exclude.iter().any(|x| e.path() == x.as_path() || e.path().starts_with(x)) {
                return false;
            }
            if let Ok(md) = e.metadata() {
                if attrs(&md) & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
                    return false;
                }
            }
        }
        true
    });
    for entry in walker.flatten() {
        if !entry.file_type().is_file() || !formats::is_audio(entry.path()) {
            continue;
        }
        if skip_file_name(&entry.file_name().to_string_lossy()) {
            continue;
        }
        let Ok(md) = entry.metadata() else { continue };
        on_file(Found {
            path: entry.into_path(),
            size: md.len(),
            mtime_ms: mtime_ms(&md),
            cloud: is_cloud_only(attrs(&md)),
            root: root_idx,
        });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn roots_are_deduped_and_not_nested() {
        let r = effective_roots(&s(&["C:\\Music", "c:/music/", "D:\\Music"]), "C:\\Music\\Foxtrot");
        let r: Vec<String> = r.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        assert_eq!(r, vec!["C:\\Music".to_string(), "D:\\Music".to_string()]);
        // downloads folder outside the library folders is its own root
        let r = effective_roots(&s(&["C:\\Music"]), "E:\\Dl");
        assert_eq!(r.len(), 2);
        assert!(effective_roots(&[], " ").is_empty());
    }

    #[test]
    fn under_checks() {
        assert!(is_under("C:\\Music", "c:/music/a/b.mp3"));
        assert!(!is_under("C:\\Music", "C:\\Musical\\a.mp3"));
        assert!(is_cloud_only(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS));
        assert!(is_cloud_only(FILE_ATTRIBUTE_OFFLINE | 0x20));
        assert!(!is_cloud_only(0x20));
    }

    #[test]
    fn walks_recursively_and_skips_junk() {
        let dir = std::env::temp_dir().join(format!("foxtrot-walk-{}", uuid::Uuid::new_v4().simple()));
        for d in ["a/b/c", ".hidden", "$RECYCLE.BIN", "skipme"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        for f in ["x.mp3", "a/y.FLAC", "a/b/c/z.wma", "a/cover.jpg", ".hidden/h.mp3", "$RECYCLE.BIN/r.mp3", "skipme/s.mp3"] {
            std::fs::write(dir.join(f), b"data").unwrap();
        }
        let mut got = Vec::new();
        let ok = walk_root(&dir, 0, &[dir.join("skipme")], &mut |f| {
            got.push(f.path.file_name().unwrap().to_string_lossy().into_owned())
        });
        got.sort();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(ok);
        assert_eq!(got, vec!["x.mp3", "y.FLAC", "z.wma"]);
        assert!(!walk_root(Path::new("Z:\\no\\such\\drive"), 0, &[], &mut |_| {}));
    }

    #[test]
    fn dot_files() {
        let dir = std::env::temp_dir().join(format!("foxtrot-dot-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(dir.join(".cache/deep")).unwrap();
        std::fs::create_dir_all(dir.join("Album")).unwrap();
        for f in ["Album/01 a.mp3", "Album/._01 a.mp3", ".x.flac", ".cache/deep/c.opus", "Album/.b.ogg"] {
            std::fs::write(dir.join(f), b"data").unwrap();
        }
        let mut got = Vec::new();
        walk_root(&dir, 0, &[], &mut |f| got.push(f.path.file_name().unwrap().to_string_lossy().into_owned()));
        got.sort();
        let _ = std::fs::remove_dir_all(&dir);
        // dot-folders are skipped everywhere; dot-files only where they mean "hidden"
        #[cfg(windows)]
        assert_eq!(got, vec!["._01 a.mp3", ".b.ogg", ".x.flac", "01 a.mp3"]);
        #[cfg(not(windows))]
        assert_eq!(got, vec!["01 a.mp3"]);
    }
}
