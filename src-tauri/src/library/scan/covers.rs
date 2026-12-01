//! Covers for scanned files. Embedded pictures and folder images are READ and turned into a
//! square JPEG inside the app's covers dir, named by content hash so an album shares one file.
//! Nothing is ever written into the music folders.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use sha2::{Digest, Sha256};

const MAX_FOLDER_IMAGE: u64 = 20 * 1024 * 1024;

pub struct CoverStore {
    dir: PathBuf,
    /// Folder -> stored cover path (None = no folder image), so an album folder is read once.
    folders: Mutex<HashMap<PathBuf, Option<String>>>,
}

fn is_cover_name(stem: &str) -> bool {
    let s = stem.to_ascii_lowercase();
    matches!(s.as_str(), "cover" | "folder" | "front" | "album" | "artwork") || s.starts_with("albumart")
}

fn is_image_ext(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"))
}

impl CoverStore {
    pub fn new(covers_dir: &Path) -> Self {
        Self { dir: covers_dir.to_path_buf(), folders: Mutex::new(HashMap::new()) }
    }

    /// Process `raw` image bytes and return the stored path (existing file reused).
    pub fn store(&self, raw: &[u8]) -> Option<String> {
        if raw.is_empty() {
            return None;
        }
        let hash = Sha256::digest(raw);
        let name: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
        let path = self.dir.join(format!("local-{name}.jpg"));
        if path.is_file() {
            return Some(path.to_string_lossy().into_owned());
        }
        let jpeg = match crate::download::tagging::process_cover(raw) {
            Ok(j) => j,
            Err(e) => {
                log::debug!("cover not usable: {e}");
                return None;
            }
        };
        std::fs::create_dir_all(&self.dir).ok()?;
        // Write to a private temp name first so a concurrent reader never sees half a file.
        let tmp = self.dir.join(format!("local-{name}.{}.tmp", std::process::id()));
        std::fs::write(&tmp, &jpeg).ok()?;
        if std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
            if !path.is_file() {
                return None;
            }
        }
        Some(path.to_string_lossy().into_owned())
    }

    /// Cover image sitting next to the files of `dir` (cover/folder/front/albumart*.jpg|png).
    pub fn folder_cover(&self, dir: &Path) -> Option<String> {
        if let Some(hit) = self.folders.lock().get(dir) {
            return hit.clone();
        }
        let found = self.scan_folder(dir);
        self.folders.lock().insert(dir.to_path_buf(), found.clone());
        found
    }

    fn scan_folder(&self, dir: &Path) -> Option<String> {
        let mut best: Option<(u8, PathBuf)> = None;
        for e in std::fs::read_dir(dir).ok()?.flatten() {
            let p = e.path();
            if !is_image_ext(&p) {
                continue;
            }
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
            if !is_cover_name(stem) {
                continue;
            }
            let rank = match stem.to_ascii_lowercase().as_str() {
                "cover" => 0,
                "folder" => 1,
                "front" => 2,
                _ => 3,
            };
            if best.as_ref().is_none_or(|(r, bp)| rank < *r || (rank == *r && p < *bp)) {
                best = Some((rank, p));
            }
        }
        let (_, p) = best?;
        if std::fs::metadata(&p).ok()?.len() > MAX_FOLDER_IMAGE {
            return None;
        }
        let bytes = std::fs::read(&p).ok()?;
        self.store(&bytes)
    }
}
