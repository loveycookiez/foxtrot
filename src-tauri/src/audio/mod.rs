//! Audio engine (OWNER: audio agent).
//!
//! Decode (symphonia + pure-Rust Opus) -> resample (rubato) -> DSP (normalization, EQ,
//! crossfade, limiter, fades) on a dedicated engine thread -> lock-free ring -> cpal callback
//! (volume/mute only). The queue lives in `queue.rs`; `PlayerHandle` is the thread-safe
//! facade used by commands, tray, settings and integrations.

pub mod decoder;
pub mod dsp;
pub mod ffdec;
mod engine;
pub mod output;
pub mod queue;
pub mod viz;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::db::Db;
use crate::error::AppResult;
use crate::models::{PlayRecord, PlayerState, PositionUpdate, RepeatMode, Settings, Track, TrackId};
use crate::state::SharedSettings;

/// Internal notifications for integrations (SMTC, Discord).
#[derive(Clone)]
pub enum PlayerEvent {
    State(Arc<PlayerState>),
    Position(PositionUpdate),
}

/// The slice of `Settings` the engine reacts to.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Cfg {
    pub normalize: bool,
    pub target_lufs: f32,
    pub eq_enabled: bool,
    pub eq_bands: Vec<f32>,
    pub eq_preamp_db: f32,
    pub crossfade_ms: u32,
    pub gapless: bool,
    pub fade_ms: u32,
    pub output_device: Option<String>,
    pub volume: f32,
    pub resume_on_start: bool,
}

impl From<&Settings> for Cfg {
    fn from(s: &Settings) -> Self {
        Cfg {
            normalize: s.normalize,
            target_lufs: s.normalize_target_lufs,
            eq_enabled: s.eq_enabled,
            eq_bands: s.eq_bands.clone(),
            eq_preamp_db: s.eq_preamp_db,
            crossfade_ms: s.crossfade_ms,
            gapless: s.gapless,
            fade_ms: s.fade_on_pause_ms,
            output_device: s.output_device.clone().filter(|d| !d.trim().is_empty()),
            volume: s.volume.clamp(0.0, 1.0),
            resume_on_start: s.resume_on_start,
        }
    }
}

/// Persisted in kv `player_session`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Session {
    pub ids: Vec<TrackId>,
    pub index: Option<usize>,
    pub position_ms: u64,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub original_ranks: Vec<usize>,
    pub history: Vec<TrackId>,
    pub context: Option<String>,
}

pub(crate) enum Cmd {
    PlayTracks { tracks: Vec<Track>, start: usize, context: Option<String> },
    QueueAdd { tracks: Vec<Track>, play_next: bool },
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Prev,
    Seek(u64),
    SetVolume(f32),
    SetMuted(bool),
    SetShuffle(bool),
    SetRepeat(RepeatMode),
    Remove(usize),
    Move(usize, usize),
    Jump(usize),
    Clear,
    Forget(Vec<TrackId>),
    Sleep { minutes: Option<u32>, end_of_track: bool },
    Settings(Box<Cfg>),
    Devices(Sender<Vec<String>>),
    Loaded { id: u64, res: Result<Box<engine::Deck>, String> },
    NextLoaded { id: u64, res: Result<Box<engine::Deck>, String> },
    Shutdown(Sender<()>),
}

/// Work that must not run on the audio thread (DB / disk).
pub(crate) enum Bg {
    Record(PlayRecord),
    SaveSettings(Box<Settings>),
    SaveSession(Box<Session>),
    ResolvePlay { ids: Vec<TrackId>, start: usize, context: Option<String> },
    ResolveAdd { ids: Vec<TrackId>, play_next: bool },
    Shutdown,
}

pub(crate) struct Shared {
    pub app: AppHandle,
    pub db: Db,
    pub settings: SharedSettings,
    pub state: RwLock<PlayerState>,
    pub subscribers: Mutex<Vec<Sender<PlayerEvent>>>,
    /// Linear output gain (volume curve * mute), read by the device callback.
    pub gain: Arc<AtomicU32>,
    pub muted: AtomicBool,
    pub volume_bits: AtomicU32,
    pub viz: viz::VizTap,
}

impl Shared {
    fn broadcast(&self, ev: PlayerEvent) {
        let mut subs = self.subscribers.lock();
        subs.retain(|s| s.send(ev.clone()).is_ok());
    }

    pub fn publish_state(&self, st: PlayerState) {
        let arc = Arc::new(st);
        *self.state.write() = (*arc).clone();
        let _ = self.app.emit("player:state", &*arc);
        self.broadcast(PlayerEvent::State(arc));
    }

    pub fn publish_position(&self, pos: PositionUpdate) {
        {
            let mut st = self.state.write();
            st.position_ms = pos.position_ms;
            st.duration_ms = pos.duration_ms;
        }
        let _ = self.app.emit("player:position", &pos);
        self.broadcast(PlayerEvent::Position(pos));
    }

    pub fn emit_error(&self, msg: &str) {
        log::error!("player: {msg}");
        let _ = self.app.emit("player:error", msg);
    }

    pub fn apply_gain(&self) {
        let v = f32::from_bits(self.volume_bits.load(Ordering::Relaxed));
        let g = if self.muted.load(Ordering::Relaxed) { 0.0 } else { dsp::volume_to_gain(v) };
        self.gain.store(g.to_bits(), Ordering::Relaxed);
    }
}

pub struct PlayerHandle {
    tx: Sender<Cmd>,
    bg_tx: Sender<Bg>,
    shared: Arc<Shared>,
    threads: Mutex<Vec<JoinHandle<()>>>,
    shut: AtomicBool,
}

impl PlayerHandle {
    /// Spawn the audio thread. Must not block; must not fail if no output device exists
    /// (report status instead).
    pub fn new(app: AppHandle, db: Db, settings: SharedSettings) -> AppResult<Self> {
        {
            use tauri::Manager;
            if let Ok(dir) = app.path().app_data_dir() {
                ffdec::set_ffmpeg_path(crate::download::tools::tool_in(&dir.join("tools"), crate::download::tools::FFMPEG_EXE));
            }
        }
        let (tx, rx) = mpsc::channel::<Cmd>();
        let (bg_tx, bg_rx) = mpsc::channel::<Bg>();
        let initial = settings.read().clone();
        let cfg = Cfg::from(&initial);
        let shared = Arc::new(Shared {
            app,
            db: db.clone(),
            settings,
            state: RwLock::new(PlayerState { volume: cfg.volume, ..Default::default() }),
            subscribers: Mutex::new(Vec::new()),
            gain: Arc::new(AtomicU32::new(0)),
            muted: AtomicBool::new(false),
            volume_bits: AtomicU32::new(cfg.volume.to_bits()),
            viz: viz::VizTap::new(),
        });
        shared.apply_gain();

        let bg_handle = {
            let (db, tx) = (db, tx.clone());
            std::thread::Builder::new()
                .name("audio-bg".into())
                .spawn(move || engine::run_bg(db, bg_rx, tx))
                .map_err(|e| crate::error::AppError::Other(format!("cannot start audio worker: {e}")))?
        };
        let engine_handle = {
            let (shared, tx2, bg) = (shared.clone(), tx.clone(), bg_tx.clone());
            std::thread::Builder::new()
                .name("audio-engine".into())
                .spawn(move || engine::Engine::new(shared, cfg, rx, tx2, bg).run())
                .map_err(|e| crate::error::AppError::Other(format!("cannot start audio engine: {e}")))?
        };
        let viz_handle = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("audio-viz".into())
                .spawn(move || viz::run(shared))
                .map_err(|e| crate::error::AppError::Other(format!("cannot start visualizer: {e}")))?
        };
        Ok(Self {
            tx,
            bg_tx,
            shared,
            threads: Mutex::new(vec![engine_handle, bg_handle, viz_handle]),
            shut: AtomicBool::new(false),
        })
    }

    fn send(&self, c: Cmd) {
        if self.tx.send(c).is_err() {
            log::debug!("player command dropped (engine stopped)");
        }
    }

    /// Called by `settings_update` after settings change (EQ, crossfade, device, normalize...).
    pub fn apply_settings(&self, settings: &Settings) {
        self.send(Cmd::Settings(Box::new(Cfg::from(settings))));
    }

    pub fn state(&self) -> PlayerState {
        self.shared.state.read().clone()
    }

    /// Subscribe to state/position notifications (used by SMTC and Discord).
    pub fn subscribe(&self) -> Receiver<PlayerEvent> {
        let (tx, rx) = mpsc::channel();
        self.shared.subscribers.lock().push(tx);
        rx
    }

    /// Called on app exit: persist session (queue + position) and stop output.
    pub fn shutdown(&self) {
        if self.shut.swap(true, Ordering::SeqCst) {
            return;
        }
        self.shared.viz.stop();
        let (ack_tx, ack_rx) = mpsc::channel();
        if self.tx.send(Cmd::Shutdown(ack_tx)).is_ok() {
            let _ = ack_rx.recv_timeout(Duration::from_secs(3));
        }
        let _ = self.bg_tx.send(Bg::Shutdown);
        let handles: Vec<_> = self.threads.lock().drain(..).collect();
        // Join on a helper thread with a deadline: a thread stuck in a driver call (e.g. a
        // WASAPI stream that never returns on drop) must never keep the app from exiting.
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let joiner = std::thread::Builder::new().name("audio-join".into()).spawn(move || {
            for h in handles {
                let _ = h.join();
            }
            let _ = done_tx.send(());
        });
        if joiner.is_ok() && done_rx.recv_timeout(Duration::from_secs(2)).is_err() {
            log::warn!("audio threads did not stop within 2 s; exiting anyway");
        }
    }

    // ---- commands -------------------------------------------------------------------

    pub fn play_tracks(&self, ids: Vec<TrackId>, start: usize, context: Option<String>) {
        if self.bg_tx.send(Bg::ResolvePlay { ids, start, context }).is_err() {
            log::debug!("resolve dropped");
        }
    }
    pub fn queue_add(&self, ids: Vec<TrackId>, play_next: bool) {
        let _ = self.bg_tx.send(Bg::ResolveAdd { ids, play_next });
    }
    pub fn toggle(&self) {
        self.send(Cmd::Toggle)
    }
    pub fn play(&self) {
        self.send(Cmd::Play)
    }
    pub fn pause(&self) {
        self.send(Cmd::Pause)
    }
    pub fn stop(&self) {
        self.send(Cmd::Stop)
    }
    pub fn next(&self) {
        self.send(Cmd::Next)
    }
    pub fn prev(&self) {
        self.send(Cmd::Prev)
    }
    pub fn seek(&self, position_ms: u64) {
        self.send(Cmd::Seek(position_ms))
    }
    pub fn set_volume(&self, volume: f32) {
        let v = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.0 };
        self.shared.volume_bits.store(v.to_bits(), Ordering::Relaxed);
        self.shared.apply_gain();
        self.shared.settings.write().volume = v;
        self.send(Cmd::SetVolume(v));
    }
    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
        self.shared.apply_gain();
        self.send(Cmd::SetMuted(muted));
    }
    pub fn set_shuffle(&self, on: bool) {
        self.send(Cmd::SetShuffle(on))
    }
    pub fn set_repeat(&self, mode: RepeatMode) {
        self.send(Cmd::SetRepeat(mode))
    }
    pub fn queue_remove(&self, index: usize) {
        self.send(Cmd::Remove(index))
    }
    pub fn queue_move(&self, from: usize, to: usize) {
        self.send(Cmd::Move(from, to))
    }
    pub fn queue_jump(&self, index: usize) {
        self.send(Cmd::Jump(index))
    }
    /// Drop deleted tracks from the listening history.
    pub fn forget_tracks(&self, ids: Vec<TrackId>) {
        self.send(Cmd::Forget(ids))
    }
    pub fn queue_clear(&self) {
        self.send(Cmd::Clear)
    }
    pub fn set_sleep_timer(&self, minutes: Option<u32>, end_of_track: bool) {
        self.send(Cmd::Sleep { minutes, end_of_track })
    }

    /// Enable/disable spectrum analysis (`player:spectrum`). Off by default.
    pub fn set_visualizer(&self, enabled: bool) {
        self.shared.viz.set_enabled(enabled);
    }

    /// Output device names. Enumerated on the audio thread (COM-safe); falls back to an
    /// empty list if the engine does not answer in time.
    pub fn list_devices(&self) -> Vec<String> {
        let (tx, rx) = mpsc::channel();
        if self.tx.send(Cmd::Devices(tx)).is_err() {
            return vec![];
        }
        rx.recv_timeout(Duration::from_millis(2500)).unwrap_or_default()
    }
}
