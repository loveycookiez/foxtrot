//! User feedback on recommendations, persisted in kv `rec_feedback`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::names::artist_key;
use crate::db::{kv_get, kv_set, Db};
use crate::error::{AppError, AppResult};

pub const KV_KEY: &str = "rec_feedback";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feedback {
    /// Recommendation ids that must not come back (not interested / already got).
    #[serde(default)]
    pub excluded_ids: BTreeSet<String>,
    /// Normalised keys of disliked artists.
    #[serde(default)]
    pub disliked_artists: BTreeSet<String>,
    /// Ids whose "dislikeArtist" caused the artist block (so "undo" of an unrelated item
    /// does not lift it).
    #[serde(default)]
    pub dislike_ids: BTreeSet<String>,
}

impl Feedback {
    pub fn load(db: &Db) -> Feedback {
        kv_get::<Feedback>(db, KV_KEY).ok().flatten().unwrap_or_default()
    }

    pub fn save(&self, db: &Db) -> AppResult<()> {
        kv_set(db, KV_KEY, self)
    }

    pub fn blocks(&self, id: &str, artist: &str) -> bool {
        self.excluded_ids.contains(id) || self.disliked_artists.contains(&artist_key(artist))
    }

    /// Apply an action: "notInterested" | "dislikeArtist" | "got" | "undo".
    pub fn apply(&mut self, id: &str, artist: &str, action: &str) -> AppResult<()> {
        match action {
            "notInterested" | "got" => {
                self.excluded_ids.insert(id.to_string());
            }
            "dislikeArtist" => {
                let k = artist_key(artist);
                if !k.is_empty() {
                    self.disliked_artists.insert(k);
                }
                self.excluded_ids.insert(id.to_string());
                self.dislike_ids.insert(id.to_string());
            }
            "undo" => {
                self.excluded_ids.remove(id);
                if self.dislike_ids.remove(id) || !self.disliked_artists.is_empty() && self.dislike_ids.is_empty() {
                    self.disliked_artists.remove(&artist_key(artist));
                }
            }
            other => return Err(AppError::Invalid(format!("unknown feedback action: {other}"))),
        }
        Ok(())
    }
}

pub fn record(db: &Db, id: &str, artist: &str, action: &str) -> AppResult<()> {
    let mut f = Feedback::load(db);
    f.apply(id, artist, action)?;
    f.save(db)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        record(&db, "deezer:1", "The Weeknd feat. X", "dislikeArtist").unwrap();
        record(&db, "deezer:2", "Ado", "notInterested").unwrap();
        let f = Feedback::load(&db);
        assert!(f.blocks("deezer:99", "the weeknd"));
        assert!(f.blocks("deezer:2", "Someone else"));
        assert!(!f.blocks("deezer:3", "Ado"));
        record(&db, "deezer:1", "The Weeknd", "undo").unwrap();
        let f = Feedback::load(&db);
        assert!(!f.blocks("deezer:99", "The Weeknd"));
        assert!(record(&db, "x", "y", "bogus").is_err());
    }
}
