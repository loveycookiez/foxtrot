//! Guess title / artist / album / track number from a file's name and folders, for files
//! whose tags are missing. Pure functions, no IO.
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Derived {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track_no: Option<u32>,
}

// "1-05 Title", "2-05 - Title" (disc-track)
static DISC_TRACK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{1,2})-(\d{2})(?:\s*[-.)]\s*|\s+)(.+)$").unwrap());
// "01 - Title", "01. Title", "01) Title", "01-Title"
static TRACK_SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{1,3})\s*[-.)]\s*(.+)$").unwrap());
// "01 Title" (exactly two digits, so "7 Rings" and "1999" stay titles)
static TRACK_SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{2})\s+(.+)$").unwrap());

fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn split_artist_title(s: &str) -> Option<(String, String)> {
    for sep in [" - ", " \u{2013} ", " \u{2014} "] {
        if let Some((a, t)) = s.split_once(sep) {
            let (a, t) = (clean(a), clean(t));
            if !a.is_empty() && !t.is_empty() {
                return Some((a, t));
            }
        }
    }
    None
}

/// `root` is the library folder the file was found in; it enables the `Artist/Album/NN Title`
/// folder layout (the artist folder must lie strictly inside `root`).
pub fn derive(path: &Path, root: Option<&Path>) -> Derived {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut stem = stem.trim().to_string();
    if !stem.contains(' ') && stem.contains('_') {
        stem = stem.replace('_', " ");
    }
    let stem = clean(&stem);

    let (track_no, rest) = if let Some(c) = DISC_TRACK.captures(&stem) {
        (c[2].parse::<u32>().ok(), c[3].to_string())
    } else if let Some(c) = TRACK_SEP.captures(&stem) {
        (c[1].parse::<u32>().ok(), c[2].to_string())
    } else if let Some(c) = TRACK_SPACE.captures(&stem) {
        (c[1].parse::<u32>().ok(), c[2].to_string())
    } else {
        (None, stem.clone())
    };
    let track_no = track_no.filter(|n| *n > 0);

    // Artist/Album/NN Title.ext
    let mut folder_artist = None;
    let mut folder_album = None;
    if track_no.is_some() {
        if let (Some(root), Some(album_dir)) = (root, path.parent()) {
            if let Some(artist_dir) = album_dir.parent() {
                if artist_dir != root && artist_dir.starts_with(root) {
                    let name = |p: &Path| p.file_name().map(|n| clean(&n.to_string_lossy())).filter(|n| !n.is_empty());
                    folder_album = name(album_dir);
                    folder_artist = name(artist_dir);
                }
            }
        }
    }

    let mut out = Derived { title: rest.clone(), artist: None, album: None, track_no };
    if folder_artist.is_some() {
        out.artist = folder_artist;
        out.album = folder_album;
    } else if let Some((a, t)) = split_artist_title(&rest) {
        out.artist = Some(a);
        out.title = t;
    }
    if out.title.is_empty() {
        out.title = stem;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(p: &str) -> Derived {
        derive(Path::new(p), None)
    }

    #[test]
    fn artist_dash_title() {
        let x = d("C:/m/Some Band - Untagged Song.mp3");
        assert_eq!((x.title.as_str(), x.artist.as_deref(), x.track_no), ("Untagged Song", Some("Some Band"), None));
    }

    #[test]
    fn track_prefixes() {
        let x = d("C:/m/01 - Title.mp3");
        assert_eq!((x.title.as_str(), x.artist, x.track_no), ("Title", None, Some(1)));
        let x = d("C:/m/01. Artist - Title.flac");
        assert_eq!((x.title.as_str(), x.artist.as_deref(), x.track_no), ("Title", Some("Artist"), Some(1)));
        let x = d("C:/m/07 Title Here.ogg");
        assert_eq!((x.title.as_str(), x.artist, x.track_no), ("Title Here", None, Some(7)));
        let x = d("C:/m/2-05 - Disc Two.mp3");
        assert_eq!((x.title.as_str(), x.track_no), ("Disc Two", Some(5)));
        let x = d("C:/m/12) Name.mp3");
        assert_eq!((x.title.as_str(), x.track_no), ("Name", Some(12)));
    }

    #[test]
    fn leaves_numeric_titles_alone() {
        let x = d("C:/m/7 Rings.mp3");
        assert_eq!((x.title.as_str(), x.track_no), ("7 Rings", None));
        let x = d("C:/m/1999.mp3");
        assert_eq!((x.title.as_str(), x.track_no), ("1999", None));
    }

    #[test]
    fn plain_and_underscores() {
        let x = d("C:/m/Just A Title.mp3");
        assert_eq!((x.title.as_str(), x.artist, x.track_no), ("Just A Title", None, None));
        let x = d("C:/m/Some_Band_-_Song_Name.mp3");
        assert_eq!((x.title.as_str(), x.artist.as_deref()), ("Song Name", Some("Some Band")));
    }

    #[test]
    fn folder_layout() {
        let root = Path::new("C:/Music");
        let x = derive(Path::new("C:/Music/Artist A/Album X/03 Song.mp3"), Some(root));
        assert_eq!(
            (x.title.as_str(), x.artist.as_deref(), x.album.as_deref(), x.track_no),
            ("Song", Some("Artist A"), Some("Album X"), Some(3))
        );
        // one level below the root: the folder could be anything, so nothing is guessed
        let x = derive(Path::new("C:/Music/Album X/03 Song.mp3"), Some(root));
        assert_eq!((x.artist, x.album), (None, None));
        // explicit name pattern without a track number wins over folders
        let x = derive(Path::new("C:/Music/A/B/Band - Song.mp3"), Some(root));
        assert_eq!((x.artist.as_deref(), x.album), (Some("Band"), None));
    }
}
