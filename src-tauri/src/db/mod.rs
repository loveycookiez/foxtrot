//! SQLite access. `Db` is cheap to clone. Owned by the library agent; schema changes
//! MUST be appended as a new entry in `MIGRATIONS` (never edit an existing one).

use std::path::Path;
use std::sync::Arc;

use parking_lot::Mutex;
use rusqlite::Connection;

use crate::error::AppResult;

#[derive(Clone)]
pub struct Db(Arc<Mutex<Connection>>);

impl std::fmt::Debug for Db {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Db")
    }
}

impl Db {
    pub fn open(path: &Path) -> AppResult<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA synchronous=NORMAL;",
        )?;
        let db = Db(Arc::new(Mutex::new(conn)));
        db.migrate()?;
        Ok(db)
    }

    /// In-memory database for unit tests.
    #[cfg(test)]
    pub fn open_in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;
        let db = Db(Arc::new(Mutex::new(conn)));
        db.migrate()?;
        Ok(db)
    }

    /// Run a closure with the connection. Keep closures short; never hold across `.await`.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let conn = self.0.lock();
        f(&conn)
    }

    /// Run a closure inside a transaction (committed if the closure returns Ok).
    pub fn tx<T>(&self, f: impl FnOnce(&rusqlite::Transaction) -> AppResult<T>) -> AppResult<T> {
        let mut conn = self.0.lock();
        let tx = conn.transaction()?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }

    fn migrate(&self) -> AppResult<()> {
        self.with(|c| {
            let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            for (i, sql) in MIGRATIONS.iter().enumerate() {
                let v = i as i64 + 1;
                if v > version {
                    c.execute_batch(sql)?;
                    c.execute_batch(&format!("PRAGMA user_version = {v}"))?;
                }
            }
            Ok(())
        })
    }
}

pub const MIGRATIONS: &[&str] = &[
    r#"
CREATE TABLE tracks (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    title         TEXT NOT NULL,
    artist        TEXT NOT NULL,
    album         TEXT,
    album_artist  TEXT,
    genre         TEXT,
    year          INTEGER,
    track_no      INTEGER,
    duration_ms   INTEGER NOT NULL DEFAULT 0,
    path          TEXT NOT NULL UNIQUE,
    cover_path    TEXT,
    source        TEXT,
    source_url    TEXT,
    isrc          TEXT,
    loudness_lufs REAL,
    favorite      INTEGER NOT NULL DEFAULT 0,
    play_count    INTEGER NOT NULL DEFAULT 0,
    skip_count    INTEGER NOT NULL DEFAULT 0,
    last_played   INTEGER,
    added_at      INTEGER NOT NULL,
    file_size     INTEGER NOT NULL DEFAULT 0,
    format        TEXT NOT NULL DEFAULT '',
    bitrate_kbps  INTEGER
);
CREATE INDEX idx_tracks_artist ON tracks(artist COLLATE NOCASE);
CREATE INDEX idx_tracks_album  ON tracks(album COLLATE NOCASE);
CREATE INDEX idx_tracks_isrc   ON tracks(isrc);

CREATE TABLE playlists (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL,
    description TEXT,
    cover_path  TEXT,
    smart_rules TEXT,          -- JSON SmartRules, NULL for manual playlists
    pinned      INTEGER NOT NULL DEFAULT 0,
    position    INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE playlist_tracks (
    playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
    track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    added_at    INTEGER NOT NULL,
    PRIMARY KEY (playlist_id, position)
);
CREATE INDEX idx_pt_track ON playlist_tracks(track_id);

CREATE TABLE plays (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    started_at  INTEGER NOT NULL,
    listened_ms INTEGER NOT NULL,
    completed   INTEGER NOT NULL,
    skipped     INTEGER NOT NULL,
    context     TEXT
);
CREATE INDEX idx_plays_started ON plays(started_at);
CREATE INDEX idx_plays_track   ON plays(track_id);

CREATE TABLE lyrics (
    track_id     INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
    synced_lrc   TEXT,
    plain        TEXT,
    instrumental INTEGER NOT NULL DEFAULT 0,
    source       TEXT NOT NULL,
    offset_ms    INTEGER NOT NULL DEFAULT 0,
    fetched_at   INTEGER NOT NULL
);

CREATE TABLE download_jobs (
    id         TEXT PRIMARY KEY,
    data       TEXT NOT NULL,   -- JSON DownloadJob
    status     TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE kv (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL         -- JSON; keys: 'settings', 'player_session', 'spotify_token'
);
"#,
    "ALTER TABLE tracks ADD COLUMN cover_url TEXT;",
    // 3: folder scan, several files per track, online matching.
    r#"
ALTER TABLE tracks ADD COLUMN match_status   TEXT NOT NULL DEFAULT '';
-- 1 = the user edited this local track in the app (DB only); rescans keep those values.
ALTER TABLE tracks ADD COLUMN user_edited    INTEGER NOT NULL DEFAULT 0;
-- 1 = the user chose the primary file; automatic best-quality selection leaves it alone.
ALTER TABLE tracks ADD COLUMN primary_pinned INTEGER NOT NULL DEFAULT 0;

-- Every audio file of every track (the primary one included; tracks.path mirrors it).
CREATE TABLE track_files (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    track_id     INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    path         TEXT NOT NULL UNIQUE COLLATE NOCASE,
    format       TEXT NOT NULL DEFAULT '',
    bitrate_kbps INTEGER,
    sample_rate  INTEGER,
    bit_depth    INTEGER,
    duration_ms  INTEGER NOT NULL DEFAULT 0,
    file_size    INTEGER NOT NULL DEFAULT 0,
    mtime_ms     INTEGER NOT NULL DEFAULT 0,
    added_at     INTEGER NOT NULL
);
CREATE INDEX idx_tf_track ON track_files(track_id);

-- Online match applied to a local track (one row per matched/attempted track).
CREATE TABLE track_matches (
    track_id    INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
    provider_id TEXT,      -- "deezer:123" / "itunes:456"; NULL when no match was applied
    score       REAL,
    data        TEXT,      -- JSON MatchCandidate that was applied
    filled      TEXT,      -- JSON array of track columns that were filled from it
    matched_at  INTEGER NOT NULL
);

INSERT OR IGNORE INTO track_files (track_id, path, format, bitrate_kbps, duration_ms, file_size, mtime_ms, added_at)
    SELECT id, path, format, bitrate_kbps, duration_ms, file_size, 0, added_at FROM tracks;
"#,
];

/// Get a JSON value from the kv table.
pub fn kv_get<T: serde::de::DeserializeOwned>(db: &Db, key: &str) -> AppResult<Option<T>> {
    db.with(|c| {
        let mut stmt = c.prepare_cached("SELECT value FROM kv WHERE key = ?1")?;
        let mut rows = stmt.query([key])?;
        match rows.next()? {
            Some(row) => {
                let s: String = row.get(0)?;
                Ok(serde_json::from_str(&s).ok())
            }
            None => Ok(None),
        }
    })
}

/// Store a JSON value in the kv table.
pub fn kv_set<T: serde::Serialize>(db: &Db, key: &str, value: &T) -> AppResult<()> {
    let s = serde_json::to_string(value)?;
    db.with(|c| {
        c.execute(
            "INSERT INTO kv(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            rusqlite::params![key, s],
        )?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_apply_on_fresh_db() {
        let db = Db::open_in_memory().unwrap();
        let (v, has): (i64, i64) = db
            .with(|c| {
                let v = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
                let has = c.query_row("SELECT COUNT(*) FROM pragma_table_info('tracks') WHERE name='cover_url'", [], |r| r.get(0))?;
                Ok((v, has))
            })
            .unwrap();
        assert_eq!(v, MIGRATIONS.len() as i64);
        assert_eq!(has, 1);
    }
}
