//! Discord Rich Presence. All IPC happens on a dedicated thread so the integration worker
//! (and the player) never block on Discord; connection is retried lazily while a presence
//! is pending and silently ignored when Discord is not running.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use discord_rich_presence::activity::{Activity, ActivityType, Assets, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};

use crate::error::now_ms;
use crate::models::{PlaybackStatus, PlayerState, Settings, TrackId};

const RECONNECT_EVERY: Duration = Duration::from_secs(15);
const DRIFT_MS: i64 = 2500;
/// Key of the app logo uploaded as an Art Asset in the Discord developer portal.
pub const LOGO_KEY: &str = "foxtrot";
const MAX_TEXT: usize = 128;

#[derive(Clone, PartialEq, Debug)]
struct Info {
    client_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    /// Remote https cover, if known.
    cover_url: Option<String>,
    /// Unix ms at which the track would have started (now - position).
    start_ms: i64,
}

enum Cmd {
    Set(Info),
    Clear,
    Shutdown,
}

/// What was last pushed to Discord.
#[derive(Clone, Debug)]
struct Sent {
    client_id: String,
    track: TrackId,
    start_ms: i64,
    cover: Option<String>,
    /// Monotonic ms (see `Presence::mono_ms`) of the send.
    at_mono: u64,
}

/// Minimum gap between two sends for a seek / clock correction (Discord allows ~5 per 20 s).
const MIN_GAP_MS: u64 = 4000;
/// Minimum gap for a track, client or cover change (those should show up quickly).
const MIN_GAP_URGENT_MS: u64 = 1500;

pub struct Presence {
    tx: Option<Sender<Cmd>>,
    worker: Option<JoinHandle<()>>,
    /// Last thing sent, or None when cleared.
    sent: Option<Sent>,
    /// Cover resolved in the background: (track id, url or None if there is none).
    resolved: Option<(TrackId, Option<String>)>,
    epoch: Instant,
}

/// Should a new activity be pushed, given what was sent last? Pure so it can be simulated.
/// Only a changed track / client / newly known cover or a seek (start time off by more than
/// DRIFT_MS) qualifies, and sends are spaced out; the caller re-evaluates on every tick, so
/// the latest state wins once the gap has passed.
fn needs_send(sent: Option<&Sent>, client_id: &str, track: TrackId, start_ms: i64, cover: Option<&str>, mono_ms: u64) -> bool {
    let Some(s) = sent else { return true };
    let since = mono_ms.saturating_sub(s.at_mono);
    let urgent = s.client_id != client_id
        || s.track != track
        // A cover appearing or changing; never resend just because it vanished.
        || cover.is_some_and(|c| s.cover.as_deref() != Some(c));
    if urgent {
        return since >= MIN_GAP_URGENT_MS;
    }
    (s.start_ms - start_ms).abs() > DRIFT_MS && since >= MIN_GAP_MS
}

fn activity_state(artist: &str) -> String {
    format!("by {artist}")
}

/// Discord wants 2..=128 characters per text field. Char-safe truncation with an ellipsis.
fn clamp_text(s: &str) -> String {
    let s = s.trim();
    let n = s.chars().count();
    if n > MAX_TEXT {
        let mut o: String = s.chars().take(MAX_TEXT - 1).collect();
        o.push('…');
        o
    } else if n == 0 {
        "Unknown".into()
    } else if n < 2 {
        format!("{s} ")
    } else {
        s.to_string()
    }
}

impl Presence {
    pub fn new() -> Self {
        Self { tx: None, worker: None, sent: None, resolved: None, epoch: Instant::now() }
    }

    fn ensure_worker(&mut self) -> Option<&Sender<Cmd>> {
        if self.tx.is_none() {
            let (tx, rx) = mpsc::channel();
            match std::thread::Builder::new().name("discord-rpc".into()).spawn(move || worker(rx)) {
                Ok(h) => {
                    self.tx = Some(tx);
                    self.worker = Some(h);
                }
                Err(e) => log::warn!("discord: cannot start worker: {e}"),
            }
        }
        self.tx.as_ref()
    }

    /// Background cover lookup finished for `track`. The next `sync` resends if it changed.
    pub fn set_cover(&mut self, track: TrackId, url: Option<String>) {
        self.resolved = Some((track, url));
    }

    pub fn sync(&mut self, st: &PlayerState, settings: &Settings) {
        let client_id = settings.discord_client_id.trim().to_string();
        let enabled = settings.discord_presence && !client_id.is_empty();
        let track = st.current.as_ref().filter(|_| st.status == PlaybackStatus::Playing);
        match (enabled, track) {
            (true, Some(t)) => {
                let start_ms = now_ms() - st.position_ms as i64;
                let cover = t
                    .cover_url
                    .clone()
                    .filter(|u| !u.is_empty())
                    .or_else(|| self.resolved.as_ref().filter(|(id, _)| *id == t.id).and_then(|(_, u)| u.clone()));
                let mono = self.epoch.elapsed().as_millis() as u64;
                if !needs_send(self.sent.as_ref(), &client_id, t.id, start_ms, cover.as_deref(), mono) {
                    return;
                }
                let info = Info {
                    client_id: client_id.clone(),
                    title: t.title.clone(),
                    artist: t.artist.clone(),
                    album: t.album.clone().filter(|a| !a.trim().is_empty()),
                    cover_url: cover.clone(),
                    start_ms,
                };
                if let Some(tx) = self.ensure_worker() {
                    if tx.send(Cmd::Set(info)).is_ok() {
                        self.sent = Some(Sent { client_id, track: t.id, start_ms, cover, at_mono: mono });
                    }
                }
            }
            _ => {
                if self.sent.take().is_some() {
                    if let Some(tx) = &self.tx {
                        let _ = tx.send(Cmd::Clear);
                    }
                }
                if !enabled {
                    self.stop_worker();
                }
            }
        }
    }

    fn stop_worker(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Cmd::Shutdown);
        }
        // The worker exits on its own; do not join (a hung pipe must not block us).
        self.worker = None;
    }

    pub fn shutdown(&mut self) {
        self.sent = None;
        self.stop_worker();
    }
}

/// Read the reply to the SET_ACTIVITY command just sent. Discord answers every command
/// exactly once (in order); the READY dispatch that follows the handshake is skipped.
/// `expect_details`: the details we sent (None for a clear), used only to flag mismatches.
fn await_reply(c: &mut DiscordIpcClient, expect_details: Option<&str>) -> Result<(), String> {
    for _ in 0..4 {
        let (_, v) = c.recv().map_err(|e| format!("no reply: {e}"))?;
        if v.get("cmd").and_then(|x| x.as_str()) != Some("SET_ACTIVITY") {
            log::debug!("discord: skipping {v}");
            continue;
        }
        if v.get("evt").and_then(|e| e.as_str()) == Some("ERROR") {
            return Err(format!("rejected by Discord: {}", v.get("data").cloned().unwrap_or_default()));
        }
        let got = v.get("data").and_then(|d| d.get("details")).and_then(|d| d.as_str());
        if got != expect_details {
            log::warn!("discord: reply out of order (expected {expect_details:?}, got {got:?})");
        }
        log::debug!("discord: reply {v}");
        return Ok(());
    }
    Err("no SET_ACTIVITY reply".into())
}

fn close_client(c: &mut Option<DiscordIpcClient>) {
    if let Some(mut cl) = c.take() {
        let _ = cl.clear_activity();
        let _ = cl.close();
    }
}

fn worker(rx: Receiver<Cmd>) {
    let mut client: Option<DiscordIpcClient> = None;
    let mut client_id = String::new();
    let mut pending: Option<Info> = None;
    let mut applied = false;
    let mut last_attempt: Option<Instant> = None;

    loop {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Cmd::Set(info)) => {
                if info.client_id != client_id {
                    close_client(&mut client);
                    client_id = info.client_id.clone();
                    last_attempt = None;
                }
                pending = Some(info);
                applied = false;
            }
            Ok(Cmd::Clear) => {
                pending = None;
                applied = false;
                if let Some(c) = client.as_mut() {
                    // Read the reply too, or it would be mistaken for the next command's.
                    let res = c.clear_activity().map_err(|e| e.to_string()).and_then(|()| await_reply(c, None));
                    if let Err(e) = res {
                        log::warn!("discord: clear failed: {e}");
                        close_client(&mut client);
                    }
                }
            }
            Ok(Cmd::Shutdown) | Err(RecvTimeoutError::Disconnected) => {
                close_client(&mut client);
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        let Some(info) = pending.as_ref().filter(|_| !applied) else { continue };
        if client.is_none() {
            if last_attempt.is_some_and(|t| t.elapsed() < RECONNECT_EVERY) {
                continue;
            }
            last_attempt = Some(Instant::now());
            let mut c = DiscordIpcClient::new(&client_id);
            if let Err(e) = c.connect() {
                log::info!("discord: not reachable ({e}); retrying in {}s", RECONNECT_EVERY.as_secs());
                continue;
            }
            log::info!("discord: connected");
            client = Some(c);
        }
        let state = activity_state(&info.artist);
        let details = clamp_text(&info.title);
        let state = clamp_text(&state);
        let large_text = clamp_text(info.album.as_deref().unwrap_or(&info.title));
        let assets = match info.cover_url.as_deref() {
            Some(url) => Assets::new()
                .large_image(url)
                .large_text(large_text.as_str())
                .small_image(LOGO_KEY)
                .small_text("Foxtrot"),
            None => Assets::new().large_image(LOGO_KEY).large_text("Foxtrot"),
        };
        let act = Activity::new()
            .activity_type(ActivityType::Listening)
            .details(details.as_str())
            .state(state.as_str())
            .assets(assets)
            .timestamps(Timestamps::new().start(info.start_ms));
        let res = match client.as_mut() {
            Some(c) => c
                .set_activity(act)
                .map_err(|e| e.to_string())
                .and_then(|()| await_reply(c, Some(details.as_str()))),
            None => Err("no client".into()),
        };
        if let Err(e) = &res {
            log::warn!("discord: set_activity failed: {e}");
        }
        if res.is_ok() {
            log::info!("discord: presence set to \"{}\" {}", info.title, state);
            applied = true;
        } else {
            // Connection died (Discord closed): drop it and retry lazily.
            close_client(&mut client);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(start_ms: i64, cover: Option<&str>, at_mono: u64) -> Sent {
        Sent { client_id: "id".into(), track: 1, start_ms, cover: cover.map(String::from), at_mono }
    }

    #[test]
    fn resend_rules() {
        let s = sent(1_000_000, None, 0);
        assert!(needs_send(None, "id", 1, 0, None, 0));
        assert!(!needs_send(Some(&s), "id", 1, 1_000_900, None, 10_000)); // jitter
        assert!(needs_send(Some(&s), "id", 1, 1_010_000, None, 10_000)); // seek
        assert!(!needs_send(Some(&s), "id", 1, 1_010_000, None, 1_000)); // seek, too soon
        assert!(needs_send(Some(&s), "id", 2, 1_000_000, None, 2_000)); // track change
        assert!(!needs_send(Some(&s), "id", 2, 1_000_000, None, 500)); // too soon
        assert!(needs_send(Some(&s), "other", 1, 1_000_000, None, 2_000));
        assert!(needs_send(Some(&s), "id", 1, 1_000_000, Some("https://c"), 2_000)); // cover arrived
        let c = sent(1_000_000, Some("https://c"), 0);
        assert!(!needs_send(Some(&c), "id", 1, 1_000_000, None, 60_000)); // cover vanishing is ignored
    }

    /// Drive needs_send like Presence::sync does: wall clock + jittery position every 250 ms.
    fn simulate(seek_at_ms: Option<u64>) -> Vec<u64> {
        let wall0: i64 = 1_700_000_000_000;
        let mut sent: Option<Sent> = None;
        let mut sends = vec![];
        let mut offset: i64 = 0; // seek shifts the position
        let mut t = 0u64;
        while t <= 60_000 {
            if Some(t) == seek_at_ms {
                offset += 30_000;
            }
            let jitter = [0i64, 90, -60, 120, -110][(t / 250 % 5) as usize];
            let position = (t as i64 + offset + jitter).max(0);
            let start = wall0 + t as i64 - position;
            // The cover lookup finishes after 800 ms.
            let cover = (t >= 800).then_some("https://cover");
            if needs_send(sent.as_ref(), "id", 1, start, cover, t) {
                sends.push(t);
                sent = Some(Sent { client_id: "id".into(), track: 1, start_ms: start, cover: cover.map(String::from), at_mono: t });
            }
            t += 250;
        }
        sends
    }

    #[test]
    fn steady_playback_sends_logo_then_cover_only() {
        let sends = simulate(None);
        assert_eq!(sends.len(), 2, "{sends:?}");
        assert_eq!(sends[0], 0);
    }

    #[test]
    fn seek_resends_once() {
        let sends = simulate(Some(20_000));
        assert_eq!(sends.len(), 3, "{sends:?}");
        assert!(sends[2] >= 20_000 && sends[2] < 25_000);
    }

    #[test]
    fn truncation() {
        assert_eq!(clamp_text("hello"), "hello");
        assert_eq!(clamp_text(""), "Unknown");
        assert_eq!(clamp_text("a").chars().count(), 2);
        let long = "é".repeat(300);
        let c = clamp_text(&long);
        assert_eq!(c.chars().count(), 128);
        assert!(c.ends_with('…'));
        assert_eq!(clamp_text(&"x".repeat(128)).chars().count(), 128);
    }

    #[test]
    fn state_text() {
        assert_eq!(activity_state("Daft Punk"), "by Daft Punk");
    }
}
