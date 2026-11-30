//! The audio control thread: queue, decoding, mixing, DSP, timers, persistence.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::decoder::{Fill, TrackDecoder};
use super::dsp::{db_to_lin, equal_power, normalization_db, soft_limit, Equalizer, Ramp};
use super::output::{list_output_devices, Output};
use super::queue::{Queue, Removal};
use super::{Bg, Cfg, Cmd, Session, Shared};
use crate::error::now_ms;
use crate::library;
use crate::models::{PlayRecord, PlaybackStatus, PlayerState, PositionUpdate, RepeatMode, Track, TrackId};

const CHUNK_FRAMES: usize = 512;
const TARGET_FILL_MS: usize = 100;
const POSITION_INTERVAL: Duration = Duration::from_millis(250);
const SESSION_INTERVAL: Duration = Duration::from_secs(10);
const SESSION_DEBOUNCE: Duration = Duration::from_secs(2);
const SLEEP_PUBLISH_INTERVAL: Duration = Duration::from_secs(10);
const VOLUME_SAVE_DEBOUNCE: Duration = Duration::from_millis(800);
const PREFETCH_MS: u64 = 10_000;
const FALLBACK_RATE: u32 = 48_000;
const MIN_FADE_MS: u32 = 8;

// --------------------------------------------------------------------------------------
// Background IO thread (play records, settings/session persistence, id resolution)
// --------------------------------------------------------------------------------------

pub(crate) fn run_bg(db: crate::db::Db, rx: Receiver<Bg>, engine_tx: Sender<Cmd>) {
    while let Ok(job) = rx.recv() {
        match job {
            Bg::Record(rec) => {
                if let Err(e) = library::stats::record_play(&db, &rec) {
                    log::warn!("record_play failed: {e}");
                }
            }
            Bg::SaveSettings(s) => {
                if let Err(e) = library::settings::save(&db, &s) {
                    log::warn!("saving settings failed: {e}");
                }
            }
            Bg::SaveSession(s) => {
                if let Err(e) = crate::db::kv_set(&db, "player_session", &*s) {
                    log::warn!("saving player session failed: {e}");
                }
            }
            Bg::ResolvePlay { ids, start, context } => {
                let (tracks, start) = resolve(&db, &ids, start);
                if !tracks.is_empty() {
                    let _ = engine_tx.send(Cmd::PlayTracks { tracks, start, context });
                }
            }
            Bg::ResolveAdd { ids, play_next } => {
                let (tracks, _) = resolve(&db, &ids, 0);
                if !tracks.is_empty() {
                    let _ = engine_tx.send(Cmd::QueueAdd { tracks, play_next });
                }
            }
            Bg::Shutdown => break,
        }
    }
}

/// Resolve ids to tracks (keeping order and duplicates, dropping missing) and remap `start`.
fn resolve(db: &crate::db::Db, ids: &[TrackId], start: usize) -> (Vec<Track>, usize) {
    let found = match library::tracks::get_many(db, ids) {
        Ok(v) => v,
        Err(e) => {
            log::warn!("get_many failed: {e}");
            return (vec![], 0);
        }
    };
    let map: std::collections::HashMap<TrackId, Track> = found.into_iter().map(|t| (t.id, t)).collect();
    let mut out = Vec::with_capacity(ids.len());
    let mut new_start = None;
    for (i, id) in ids.iter().enumerate() {
        if let Some(t) = map.get(id) {
            if i >= start && new_start.is_none() {
                new_start = Some(out.len());
            }
            out.push(t.clone());
        }
    }
    let n = out.len();
    (out, new_start.unwrap_or(n.saturating_sub(1)))
}

// --------------------------------------------------------------------------------------
// Deck: one opened track
// --------------------------------------------------------------------------------------

pub(crate) struct Deck {
    uid: u64,
    track: Track,
    dec: TrackDecoder,
    rate: u32,
    /// Decoded stereo audio at the output rate not yet consumed.
    buf: Vec<f32>,
    buf_pos: usize,
    /// Frames consumed from the track (includes the seek offset).
    pos_frames: u64,
    listened_frames: u64,
    dur_frames: Option<u64>,
    duration_ms: u64,
    eof: bool,
    failed: Option<String>,
    started_at: i64,
    gain: f32,
    gain_target: f32,
}

impl Deck {
    fn open(track: Track, uid: u64, rate: u32, start_ms: u64, gain: f32) -> Result<Deck, String> {
        let mut dec = TrackDecoder::open(Path::new(&track.path), rate)?;
        let mut pos_frames = 0;
        if start_ms > 0 {
            match dec.seek(start_ms) {
                Ok(()) => pos_frames = start_ms * rate as u64 / 1000,
                Err(e) => log::warn!("initial seek failed: {e}"),
            }
        }
        let duration_ms = if track.duration_ms > 0 { track.duration_ms } else { dec.duration_ms.unwrap_or(0) };
        let dur_frames = (duration_ms > 0).then(|| duration_ms * rate as u64 / 1000);
        Ok(Deck {
            uid,
            track,
            dec,
            rate,
            buf: Vec::new(),
            buf_pos: 0,
            pos_frames,
            listened_frames: 0,
            dur_frames,
            duration_ms,
            eof: false,
            failed: None,
            started_at: 0,
            gain,
            gain_target: gain,
        })
    }

    fn avail(&self) -> usize {
        (self.buf.len() - self.buf_pos) / 2
    }

    /// Copy up to `want` frames (with normalization gain) into `dst`. Returns frames written;
    /// fewer than `want` means the track ended.
    fn take(&mut self, dst: &mut [f32], want: usize) -> usize {
        while self.avail() < want && !self.eof {
            match self.dec.fill(&mut self.buf) {
                Ok(Fill::Data) => {}
                Ok(Fill::Eof) => self.eof = true,
                Err(e) => {
                    self.failed = Some(e);
                    self.eof = true;
                }
            }
        }
        let n = self.avail().min(want);
        let src = &self.buf[self.buf_pos..self.buf_pos + n * 2];
        if (self.gain - self.gain_target).abs() < 1e-5 {
            self.gain = self.gain_target;
            let g = self.gain;
            for (d, s) in dst[..n * 2].iter_mut().zip(src) {
                *d = *s * g;
            }
        } else {
            let step = (self.gain_target - self.gain) / n.max(1) as f32;
            let mut g = self.gain;
            for i in 0..n {
                g += step;
                dst[i * 2] = src[i * 2] * g;
                dst[i * 2 + 1] = src[i * 2 + 1] * g;
            }
            self.gain = self.gain_target;
        }
        self.buf_pos += n * 2;
        if self.buf_pos >= 1 << 16 {
            self.buf.drain(..self.buf_pos);
            self.buf_pos = 0;
        }
        self.pos_frames += n as u64;
        n
    }

    fn seek(&mut self, ms: u64) -> Result<(), String> {
        self.dec.seek(ms)?;
        self.buf.clear();
        self.buf_pos = 0;
        self.eof = false;
        self.failed = None;
        self.pos_frames = ms * self.rate as u64 / 1000;
        Ok(())
    }
}

/// (completed, skipped): completed = listened >= 50% or >= 4 min; skipped = user skip
/// before 30 s and before 50%.
pub(crate) fn classify_play(listened_ms: u64, duration_ms: u64, user_skip: bool) -> (bool, bool) {
    let dur = duration_ms.max(1);
    let completed = listened_ms * 2 >= dur || listened_ms >= 240_000;
    let skipped = user_skip && listened_ms < 30_000 && listened_ms * 2 < dur;
    (completed, skipped)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EndReason {
    Natural,
    UserSkip,
    Stop,
    /// Internal reload (device change): no play record.
    Reload,
}

struct Xfade {
    total: u64,
    done: u64,
}

pub(crate) struct Engine {
    shared: Arc<Shared>,
    rx: Receiver<Cmd>,
    tx: Sender<Cmd>,
    bg: Sender<Bg>,
    cfg: Cfg,
    queue: Queue,
    repeat: RepeatMode,
    status: PlaybackStatus,
    want_play: bool,
    cur: Option<Deck>,
    next: Option<Deck>,
    /// (request id, uid) of an in-flight prefetch.
    next_req: Option<(u64, u64)>,
    next_failed_uid: Option<u64>,
    next_id: u64,
    load_id: u64,
    loading: bool,
    out: Option<Output>,
    eq: Equalizer,
    fade: Ramp,
    xfade: Option<Xfade>,
    mix: Vec<f32>,
    tmp_a: Vec<f32>,
    tmp_b: Vec<f32>,
    volume: f32,
    muted: bool,
    context: Option<String>,
    position_ms: u64,
    sleep_deadline: Option<Instant>,
    sleep_eot: bool,
    last_pos_emit: Instant,
    last_session_save: Instant,
    last_sleep_publish: Instant,
    session_dirty: Option<Instant>,
    volume_save_at: Option<Instant>,
    fail_streak: usize,
    done: bool,
}

impl Engine {
    pub(crate) fn new(shared: Arc<Shared>, cfg: Cfg, rx: Receiver<Cmd>, tx: Sender<Cmd>, bg: Sender<Bg>) -> Self {
        let now = Instant::now();
        let volume = cfg.volume;
        Engine {
            shared,
            rx,
            tx,
            bg,
            cfg,
            queue: Queue::new(),
            repeat: RepeatMode::Off,
            status: PlaybackStatus::Stopped,
            want_play: false,
            cur: None,
            next: None,
            next_req: None,
            next_failed_uid: None,
            next_id: 0,
            load_id: 0,
            loading: false,
            out: None,
            eq: Equalizer::new(),
            fade: Ramp::new(0.0),
            xfade: None,
            mix: Vec::new(),
            tmp_a: Vec::new(),
            tmp_b: Vec::new(),
            volume,
            muted: false,
            context: None,
            position_ms: 0,
            sleep_deadline: None,
            sleep_eot: false,
            last_pos_emit: now,
            last_session_save: now,
            last_sleep_publish: now,
            session_dirty: None,
            volume_save_at: None,
            fail_streak: 0,
            done: false,
        }
    }

    // ---------------------------------------------------------------- main loop

    pub(crate) fn run(mut self) {
        let _ = self.ensure_output(false);
        self.restore_session();
        self.publish();
        while !self.done {
            let wait = if self.needs_audio() {
                Duration::ZERO
            } else if self.producing() {
                Duration::from_millis(5)
            } else {
                // Idle (paused/stopped): commands wake us instantly; timers tolerate 50 ms.
                Duration::from_millis(50)
            };
            match self.rx.recv_timeout(wait) {
                Ok(c) => self.handle(c),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.shutdown(None);
                    break;
                }
            }
            while let Ok(c) = self.rx.try_recv() {
                self.handle(c);
                if self.done {
                    return;
                }
            }
            self.tick();
        }
    }

    fn rate(&self) -> u32 {
        self.out.as_ref().map(|o| o.rate).unwrap_or(FALLBACK_RATE)
    }

    fn ms_to_frames(&self, ms: u32) -> u32 {
        (self.rate() as u64 * ms as u64 / 1000) as u32
    }

    fn producing(&self) -> bool {
        self.out.is_some() && self.cur.is_some() && (self.want_play || self.fade.cur > 0.0001)
    }

    fn needs_audio(&self) -> bool {
        if !self.producing() {
            return false;
        }
        let Some(out) = &self.out else { return false };
        let target = out.rate as usize * 2 * TARGET_FILL_MS / 1000;
        out.ring.len() < target
    }

    // ---------------------------------------------------------------- output

    /// Make sure an output stream exists. `report`: emit `player:error` on failure.
    fn ensure_output(&mut self, report: bool) -> bool {
        if self.out.is_some() {
            return true;
        }
        match Output::open(self.cfg.output_device.as_deref(), self.shared.gain.clone()) {
            Ok(o) => {
                log::info!("audio output: {} @ {} Hz", o.device_name, o.rate);
                self.eq.configure(o.rate, self.cfg.eq_enabled, &self.cfg.eq_bands, self.cfg.eq_preamp_db);
                self.eq.reset();
                self.out = Some(o);
                true
            }
            Err(e) => {
                if report {
                    self.shared.emit_error(&e);
                } else {
                    log::warn!("{e}");
                }
                false
            }
        }
    }

    /// After (re)opening the device: decks decoded for another rate must be reopened.
    fn reload_if_rate_changed(&mut self) {
        let rate = self.rate();
        let stale = self.cur.as_ref().is_some_and(|d| d.rate != rate);
        if stale {
            if let Some(i) = self.queue.current_index() {
                let pos = self.position_ms;
                let play = self.want_play;
                self.start_track(i, pos, play, EndReason::Reload);
            }
        } else if self.next.as_ref().is_some_and(|d| d.rate != rate) {
            self.next = None;
        }
    }

    fn device_lost(&mut self) {
        self.shared.emit_error("Audio output device lost");
        self.out = None;
        if self.ensure_output(false) {
            // A new default device took over: keep playing.
            self.reload_if_rate_changed();
            self.publish();
            return;
        }
        if self.want_play {
            self.want_play = false;
            self.fade = Ramp::new(0.0);
            if self.status == PlaybackStatus::Playing || self.status == PlaybackStatus::Loading {
                self.status = PlaybackStatus::Paused;
            }
        }
        self.publish();
    }

    fn rebuild_output(&mut self) {
        self.out = None;
        let ok = self.ensure_output(true);
        if ok {
            self.reload_if_rate_changed();
        } else if self.want_play {
            self.want_play = false;
            self.status = PlaybackStatus::Paused;
        }
        self.publish();
    }

    fn flush_ring(&self) {
        if let Some(o) = &self.out {
            o.ring.flush();
        }
    }

    // ---------------------------------------------------------------- commands

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::PlayTracks { tracks, start, context } => {
                self.drop_cur(EndReason::UserSkip);
                self.drop_next();
                self.queue.set(tracks, start);
                self.context = context;
                self.fail_streak = 0;
                if let Some(i) = self.queue.current_index() {
                    self.start_track(i, 0, true, EndReason::UserSkip);
                } else {
                    self.publish();
                }
            }
            Cmd::QueueAdd { tracks, play_next } => {
                self.queue.add(tracks, play_next);
                if self.queue.current_index().is_none() && !self.queue.is_empty() && self.cur.is_none() && !self.loading {
                    self.queue.jump(0);
                }
                self.invalidate_next();
                self.after_queue_change();
            }
            Cmd::Play => self.cmd_play(),
            Cmd::Pause => self.cmd_pause(),
            Cmd::Toggle => match self.status {
                PlaybackStatus::Playing | PlaybackStatus::Loading => self.cmd_pause(),
                _ => self.cmd_play(),
            },
            Cmd::Stop => self.cmd_stop(),
            Cmd::Next => {
                if let Some(i) = self.queue.next_user(self.repeat) {
                    self.start_track(i, 0, true, EndReason::UserSkip);
                }
            }
            Cmd::Prev => {
                if self.position_ms > 3000 || !self.queue.can_go_back(self.repeat) {
                    if self.cur.is_some() {
                        self.cmd_seek(0);
                    } else if let Some(i) = self.queue.current_index() {
                        self.start_track(i, 0, self.want_play, EndReason::UserSkip);
                    }
                } else if let Some(i) = self.queue.prev_target(self.repeat) {
                    self.start_track(i, 0, true, EndReason::UserSkip);
                } else if self.cur.is_some() {
                    self.cmd_seek(0);
                }
            }
            Cmd::Seek(ms) => self.cmd_seek(ms),
            Cmd::SetVolume(v) => {
                self.volume = v;
                self.volume_save_at = Some(Instant::now() + VOLUME_SAVE_DEBOUNCE);
                self.publish();
            }
            Cmd::SetMuted(m) => {
                self.muted = m;
                self.publish();
            }
            Cmd::SetShuffle(on) => {
                self.queue.set_shuffle(on);
                self.invalidate_next();
                self.after_queue_change();
            }
            Cmd::SetRepeat(m) => {
                self.repeat = m;
                self.invalidate_next();
                self.after_queue_change();
            }
            Cmd::Remove(i) => match self.queue.remove(i) {
                Removal::OutOfRange => {}
                Removal::Other => {
                    self.invalidate_next();
                    self.after_queue_change();
                }
                Removal::Current => {
                    let play = self.want_play || self.status == PlaybackStatus::Playing;
                    self.drop_cur(EndReason::UserSkip);
                    self.drop_next();
                    self.loading = false;
                    self.load_id += 1;
                    let idx = self.queue.current_index().or_else(|| {
                        (self.repeat == RepeatMode::All && !self.queue.is_empty()).then_some(0)
                    });
                    match idx {
                        Some(i) => self.start_track(i, 0, play, EndReason::UserSkip),
                        None => {
                            self.go_stopped();
                            self.after_queue_change();
                        }
                    }
                }
            },
            Cmd::Move(a, b) => {
                if self.queue.move_item(a, b) {
                    self.invalidate_next();
                    self.after_queue_change();
                }
            }
            Cmd::Jump(i) => {
                if i < self.queue.len() {
                    self.start_track(i, 0, true, EndReason::UserSkip);
                }
            }
            Cmd::Forget(ids) => {
                self.queue.forget_tracks(&ids);
                self.mark_session_dirty();
            }
            Cmd::Clear => {
                self.queue.clear_keep_current();
                self.invalidate_next();
                self.after_queue_change();
            }
            Cmd::Sleep { minutes, end_of_track } => {
                self.sleep_deadline = minutes.filter(|m| *m > 0).map(|m| Instant::now() + Duration::from_secs(m as u64 * 60));
                self.sleep_eot = end_of_track;
                if end_of_track {
                    self.drop_next_force();
                }
                self.last_sleep_publish = Instant::now();
                self.publish();
            }
            Cmd::Settings(cfg) => self.apply_cfg(*cfg),
            Cmd::Devices(reply) => {
                let _ = reply.send(list_output_devices());
            }
            Cmd::Loaded { id, res } => self.on_loaded(id, res),
            Cmd::NextLoaded { id, res } => self.on_next_loaded(id, res),
            Cmd::Shutdown(ack) => self.shutdown(Some(ack)),
        }
    }

    fn cmd_play(&mut self) {
        match self.status {
            PlaybackStatus::Playing | PlaybackStatus::Loading => {}
            PlaybackStatus::Paused | PlaybackStatus::Stopped => {
                if self.out.is_none() && !self.ensure_output(true) {
                    return;
                }
                if self.cur.is_none() {
                    if self.loading {
                        // Restored paused track still loading: just flip the intent.
                        self.want_play = true;
                        self.status = PlaybackStatus::Loading;
                        self.publish();
                    } else if let Some(i) = self.queue.current_index() {
                        let pos = if self.status == PlaybackStatus::Paused { self.position_ms } else { 0 };
                        self.start_track(i, pos, true, EndReason::Stop);
                    }
                    return;
                }
                self.reload_if_rate_changed();
                if self.cur.as_ref().is_some_and(|d| d.rate == self.rate()) {
                    self.want_play = true;
                    let f = self.ms_to_frames(self.cfg.fade_ms.max(MIN_FADE_MS));
                    self.fade.to(1.0, f);
                    self.status = PlaybackStatus::Playing;
                    self.publish();
                }
            }
        }
    }

    fn cmd_pause(&mut self) {
        match self.status {
            PlaybackStatus::Playing => {
                self.want_play = false;
                let f = self.ms_to_frames(self.cfg.fade_ms.max(MIN_FADE_MS));
                self.fade.to(0.0, f);
                self.status = PlaybackStatus::Paused;
                self.mark_session_dirty();
                self.save_session_now();
                self.publish();
            }
            PlaybackStatus::Loading => {
                self.want_play = false;
                self.status = PlaybackStatus::Paused;
                self.publish();
            }
            _ => {}
        }
    }

    fn cmd_stop(&mut self) {
        self.drop_cur(EndReason::Stop);
        self.drop_next();
        self.loading = false;
        self.load_id += 1;
        self.go_stopped();
        self.save_session_now();
    }

    fn go_stopped(&mut self) {
        self.want_play = false;
        self.status = PlaybackStatus::Stopped;
        self.position_ms = 0;
        self.fade = Ramp::new(0.0);
        self.flush_ring();
        self.publish();
    }

    fn cmd_seek(&mut self, ms: u64) {
        let rate = self.rate();
        let had_xfade = self.xfade.take().is_some();
        let Some(cur) = self.cur.as_mut() else {
            if self.loading {
                log::debug!("seek ignored while loading");
            }
            return;
        };
        let max = cur.duration_ms.saturating_sub(50);
        let ms = if cur.duration_ms > 0 { ms.min(max) } else { ms };
        if let Err(e) = cur.seek(ms) {
            log::warn!("seek failed: {e}");
            return;
        }
        let dur = cur.duration_ms;
        if had_xfade {
            self.next = None;
        }
        self.flush_ring();
        if self.want_play {
            self.fade.cur = 0.0;
            let f = (rate as u64 * MIN_FADE_MS as u64 / 1000) as u32;
            self.fade.to(1.0, f);
        }
        self.position_ms = ms;
        self.shared.publish_position(PositionUpdate { position_ms: ms, duration_ms: dur });
        self.last_pos_emit = Instant::now();
        self.mark_session_dirty();
    }

    fn after_queue_change(&mut self) {
        self.mark_session_dirty();
        self.publish();
    }

    fn apply_cfg(&mut self, new: Cfg) {
        let old = std::mem::replace(&mut self.cfg, new);
        let c = self.cfg.clone();
        if old.eq_enabled != c.eq_enabled || old.eq_bands != c.eq_bands || old.eq_preamp_db != c.eq_preamp_db {
            self.eq.configure(self.rate(), c.eq_enabled, &c.eq_bands, c.eq_preamp_db);
        }
        if old.normalize != c.normalize || old.target_lufs != c.target_lufs {
            for d in [self.cur.as_mut(), self.next.as_mut()].into_iter().flatten() {
                d.gain_target = db_to_lin(normalization_db(c.normalize, c.target_lufs, d.track.loudness_lufs));
            }
        }
        if !c.gapless && c.crossfade_ms == 0 {
            self.drop_next_force();
        }
        let mut republish = false;
        if (old.volume - c.volume).abs() > 1e-4 && (self.volume - c.volume).abs() > 1e-4 {
            self.volume = c.volume;
            self.shared.volume_bits.store(c.volume.to_bits(), Ordering::Relaxed);
            self.shared.apply_gain();
            republish = true;
        }
        if old.output_device != c.output_device {
            self.rebuild_output();
            republish = false;
        }
        if republish {
            self.publish();
        }
    }

    // ---------------------------------------------------------------- track control

    fn norm_gain(&self, t: &Track) -> f32 {
        db_to_lin(normalization_db(self.cfg.normalize, self.cfg.target_lufs, t.loudness_lufs))
    }

    /// Begin loading queue entry `idx` (asynchronously) and play it when ready if `play`.
    fn start_track(&mut self, idx: usize, start_ms: u64, play: bool, reason: EndReason) {
        let Some(entry) = self.queue.get(idx) else { return };
        let (uid, track) = (entry.uid, entry.track.clone());
        self.drop_cur(reason);
        self.drop_next();
        self.queue.jump(idx);
        self.xfade = None;
        self.load_id += 1;
        let id = self.load_id;
        self.position_ms = start_ms;
        self.want_play = play;
        self.flush_ring();
        let have_out = self.out.is_some() || self.ensure_output(play);
        if !have_out && play {
            self.want_play = false;
            self.loading = false;
            self.status = PlaybackStatus::Paused;
            self.publish();
            return;
        }
        self.loading = true;
        self.status = if play { PlaybackStatus::Loading } else { PlaybackStatus::Paused };
        let rate = self.rate();
        let gain = self.norm_gain(&track);
        let tx = self.tx.clone();
        let spawn = std::thread::Builder::new().name("audio-open".into()).spawn(move || {
            let res = Deck::open(track, uid, rate, start_ms, gain).map(Box::new);
            let _ = tx.send(Cmd::Loaded { id, res });
        });
        if let Err(e) = spawn {
            self.loading = false;
            self.shared.emit_error(&format!("Cannot start decoder thread: {e}"));
        }
        self.mark_session_dirty();
        self.publish();
    }

    fn on_loaded(&mut self, id: u64, res: Result<Box<Deck>, String>) {
        if id != self.load_id || !self.loading {
            return;
        }
        self.loading = false;
        match res {
            Ok(deck) => {
                self.fail_streak = 0;
                self.position_ms = deck.pos_frames * 1000 / deck.rate.max(1) as u64;
                self.cur = Some(*deck);
                self.xfade = None;
                self.next_failed_uid = None;
                if self.want_play {
                    self.fade.cur = 0.0;
                    let f = self.ms_to_frames(MIN_FADE_MS);
                    self.fade.to(1.0, f);
                    self.status = PlaybackStatus::Playing;
                } else {
                    self.status = PlaybackStatus::Paused;
                }
                self.publish();
            }
            Err(e) => {
                let title = self.queue.current().map(|e| e.track.title.clone()).unwrap_or_default();
                self.fail_streak += 1;
                self.queue.discard_anchor();
                self.shared.emit_error(&format!("Can't play \"{title}\": {e}"));
                self.skip_failed();
            }
        }
    }

    /// After a track failed to open/decode: move on if the user wanted playback.
    fn skip_failed(&mut self) {
        if self.want_play && self.fail_streak <= self.queue.len() {
            if let Some(i) = self.queue.next_user(self.repeat).filter(|_| self.repeat != RepeatMode::One || self.queue.len() > 1) {
                if i != self.queue.current_index().unwrap_or(usize::MAX) {
                    self.start_track(i, 0, true, EndReason::Reload);
                    return;
                }
            }
        }
        self.go_stopped();
    }

    fn on_next_loaded(&mut self, id: u64, res: Result<Box<Deck>, String>) {
        let Some((rid, uid)) = self.next_req else { return };
        if rid != id {
            return;
        }
        self.next_req = None;
        match res {
            Ok(deck) => {
                let still_next = self
                    .queue
                    .next_auto(self.repeat)
                    .and_then(|i| self.queue.get(i))
                    .is_some_and(|e| e.uid == uid);
                if still_next && self.cur.is_some() {
                    self.next = Some(*deck);
                }
            }
            Err(e) => {
                log::warn!("prefetch failed: {e}");
                self.next_failed_uid = Some(uid);
            }
        }
    }

    fn drop_next(&mut self) {
        self.next = None;
        self.next_req = None;
        self.next_failed_uid = None;
    }

    /// Queue/repeat changed: forget a prefetched deck unless a crossfade already uses it.
    fn invalidate_next(&mut self) {
        if self.xfade.is_none() {
            self.drop_next();
        }
    }

    fn drop_next_force(&mut self) {
        if self.xfade.is_some() {
            return;
        }
        self.drop_next();
    }

    /// Retire the current deck, emitting a play record.
    fn drop_cur(&mut self, reason: EndReason) {
        if let Some(d) = self.cur.take() {
            self.retire(d, reason);
        }
        self.xfade = None;
    }

    fn retire(&mut self, d: Deck, reason: EndReason) {
        if reason == EndReason::Reload {
            return;
        }
        let rate = d.rate.max(1) as u64;
        let listened_ms = d.listened_frames * 1000 / rate;
        if listened_ms < 500 {
            return;
        }
        let (completed, skipped) = classify_play(listened_ms, d.duration_ms, reason == EndReason::UserSkip);
        let rec = PlayRecord {
            track_id: d.track.id,
            started_at: if d.started_at > 0 { d.started_at } else { now_ms() },
            listened_ms,
            completed,
            skipped,
            context: self.context.clone(),
        };
        let _ = self.bg.send(Bg::Record(rec));
    }

    // ---------------------------------------------------------------- audio production

    fn tick(&mut self) {
        // Device failure reported by the stream error callback.
        if self.out.as_ref().is_some_and(|o| o.ring.error.load(Ordering::Acquire)) {
            self.device_lost();
        }
        let now = Instant::now();

        // Sleep timer.
        if let Some(dl) = self.sleep_deadline {
            if now >= dl {
                self.sleep_deadline = None;
                self.sleep_eot = false;
                self.cmd_pause();
                self.publish();
            } else if now.duration_since(self.last_sleep_publish) >= SLEEP_PUBLISH_INTERVAL {
                self.last_sleep_publish = now;
                self.publish();
            }
        }

        self.maybe_prefetch();

        // Produce audio until the ring holds ~TARGET_FILL_MS.
        let mut budget = 8;
        while budget > 0 && self.producing() {
            budget -= 1;
            let Some(out) = &self.out else { break };
            let target = out.rate as usize * 2 * TARGET_FILL_MS / 1000;
            let fill = out.ring.len();
            if fill >= target {
                break;
            }
            let room = out.ring.free() / 2;
            let n = CHUNK_FRAMES.min(room);
            if n < 64 {
                break;
            }
            self.produce(n);
        }

        // Fully faded out after a pause: nothing more to do until play.
        // Position bookkeeping.
        if let Some(cur) = &self.cur {
            let buffered = self
                .out
                .as_ref()
                .map(|o| (o.ring.len() / 2) as u64 * 1000 / o.rate.max(1) as u64)
                .unwrap_or(0);
            let played = cur.pos_frames * 1000 / cur.rate.max(1) as u64;
            self.position_ms = played.saturating_sub(buffered);
        }
        if self.status == PlaybackStatus::Playing && now.duration_since(self.last_pos_emit) >= POSITION_INTERVAL {
            self.last_pos_emit = now;
            let dur = self.cur.as_ref().map(|d| d.duration_ms).unwrap_or(0);
            self.shared.publish_position(PositionUpdate { position_ms: self.position_ms, duration_ms: dur });
        }

        // Persistence.
        if self.status == PlaybackStatus::Playing && now.duration_since(self.last_session_save) >= SESSION_INTERVAL {
            self.save_session_now();
        } else if let Some(t) = self.session_dirty {
            if now.duration_since(t) >= SESSION_DEBOUNCE {
                self.save_session_now();
            }
        }
        if let Some(t) = self.volume_save_at {
            if now >= t {
                self.volume_save_at = None;
                let s = self.shared.settings.read().clone();
                let _ = self.bg.send(Bg::SaveSettings(Box::new(s)));
            }
        }
    }

    fn maybe_prefetch(&mut self) {
        if self.next.is_some() || self.next_req.is_some() || !self.want_play || self.sleep_eot {
            return;
        }
        if !(self.cfg.gapless || self.cfg.crossfade_ms > 0) {
            return;
        }
        let Some(cur) = &self.cur else { return };
        let Some(dur) = cur.dur_frames else { return };
        let rate = self.rate() as u64;
        let remaining_ms = dur.saturating_sub(cur.pos_frames) * 1000 / rate.max(1);
        if remaining_ms > PREFETCH_MS + self.cfg.crossfade_ms as u64 {
            return;
        }
        let Some(i) = self.queue.next_auto(self.repeat) else { return };
        let Some(entry) = self.queue.get(i) else { return };
        if self.next_failed_uid == Some(entry.uid) {
            return;
        }
        let (uid, track) = (entry.uid, entry.track.clone());
        self.next_id += 1;
        let id = self.next_id;
        self.next_req = Some((id, uid));
        let gain = self.norm_gain(&track);
        let (rate, tx) = (rate as u32, self.tx.clone());
        let spawn = std::thread::Builder::new().name("audio-prefetch".into()).spawn(move || {
            let res = Deck::open(track, uid, rate, 0, gain).map(Box::new);
            let _ = tx.send(Cmd::NextLoaded { id, res });
        });
        if spawn.is_err() {
            self.next_req = None;
            self.next_failed_uid = Some(uid);
        }
    }

    fn maybe_start_xfade(&mut self) {
        if self.xfade.is_some() || self.cfg.crossfade_ms == 0 || self.sleep_eot {
            return;
        }
        let (Some(cur), Some(_)) = (&self.cur, &self.next) else { return };
        let Some(dur) = cur.dur_frames else { return };
        let xf = self.ms_to_frames(self.cfg.crossfade_ms) as u64;
        let remaining = dur.saturating_sub(cur.pos_frames);
        if xf > 0 && remaining <= xf && remaining > 0 {
            self.xfade = Some(Xfade { total: remaining, done: 0 });
        }
    }

    /// Produce `n` frames of processed audio into the ring.
    fn produce(&mut self, n: usize) {
        let mut mix = std::mem::take(&mut self.mix);
        let mut a = std::mem::take(&mut self.tmp_a);
        let mut b = std::mem::take(&mut self.tmp_b);
        for v in [&mut mix, &mut a, &mut b] {
            v.clear();
            v.resize(n * 2, 0.0);
        }
        let mut written = 0usize;
        let mut guard = 0;
        while written < n && guard < 4 {
            guard += 1;
            self.maybe_start_xfade();
            let want = n - written;
            let Some(cur) = self.cur.as_mut() else { break };
            let got = cur.take(&mut a, want);
            cur.listened_frames += got as u64;
            if cur.started_at == 0 {
                cur.started_at = now_ms();
            }
            let eof = got < want;
            let dst = &mut mix[written * 2..(written + got) * 2];
            let mut xfade_done = false;
            if let (Some(xf), Some(nd)) = (self.xfade.as_mut(), self.next.as_mut()) {
                let m = nd.take(&mut b, got);
                nd.listened_frames += m as u64;
                if nd.started_at == 0 {
                    nd.started_at = now_ms();
                }
                for i in 0..got {
                    let t = (xf.done + i as u64) as f32 / xf.total.max(1) as f32;
                    let (go, gi) = equal_power(t);
                    for c in 0..2 {
                        let incoming = if i < m { b[i * 2 + c] } else { 0.0 };
                        dst[i * 2 + c] = a[i * 2 + c] * go + incoming * gi;
                    }
                }
                xf.done += got as u64;
                xfade_done = xf.done >= xf.total || eof;
            } else {
                dst.copy_from_slice(&a[..got * 2]);
            }
            written += got;
            if xfade_done {
                self.finish_xfade();
            } else if eof && !self.on_cur_eof() {
                break;
            }
        }

        let used = &mut mix[..written * 2];
        self.eq.process(used);
        for frame in used.chunks_exact_mut(2) {
            let g = self.fade.next();
            frame[0] = soft_limit(frame[0]) * g;
            frame[1] = soft_limit(frame[1]) * g;
        }
        if let Some(out) = &self.out {
            out.ring.push(used);
            if self.shared.viz.enabled() {
                self.shared.viz.push_stereo(used, out.rate, out.ring.len() / 2);
            }
        }
        self.mix = mix;
        self.tmp_a = a;
        self.tmp_b = b;
    }

    /// Crossfade finished: the incoming deck becomes current.
    fn finish_xfade(&mut self) {
        self.xfade = None;
        let Some(nd) = self.next.take() else { return };
        if let Some(old) = self.cur.take() {
            self.retire(old, EndReason::Natural);
        }
        if let Some(i) = self.queue.index_of_uid(nd.uid) {
            self.queue.jump(i);
        }
        self.cur = Some(nd);
        self.mark_session_dirty();
        self.publish();
    }

    /// The current deck ran out of data. Returns true if production can continue with a
    /// new current deck right away (gapless).
    fn on_cur_eof(&mut self) -> bool {
        let Some(old) = self.cur.take() else { return false };
        if let Some(err) = &old.failed {
            let msg = format!("Playback error in \"{}\": {err}", old.track.title);
            self.shared.emit_error(&msg);
        }
        self.retire(old, EndReason::Natural);
        self.xfade = None;
        let next_idx = self.queue.next_auto(self.repeat);

        if self.sleep_eot {
            self.sleep_eot = false;
            self.drop_next();
            match next_idx {
                Some(i) => {
                    self.queue.jump(i);
                    self.start_track(i, 0, false, EndReason::Natural);
                }
                None => self.go_stopped(),
            }
            self.publish();
            return false;
        }
        match next_idx {
            None => {
                self.go_stopped();
                self.save_session_now();
                false
            }
            Some(i) => {
                let ready = self
                    .next
                    .take()
                    .filter(|d| self.queue.get(i).is_some_and(|e| e.uid == d.uid));
                match ready {
                    Some(nd) => {
                        self.queue.jump(i);
                        self.cur = Some(nd);
                        self.next_req = None;
                        self.mark_session_dirty();
                        self.publish();
                        true
                    }
                    None => {
                        self.start_track(i, 0, true, EndReason::Natural);
                        false
                    }
                }
            }
        }
    }

    // ---------------------------------------------------------------- state / persistence

    fn publish(&mut self) {
        let remaining = self.sleep_deadline.map(|d| d.saturating_duration_since(Instant::now()).as_millis() as u64);
        let duration_ms = self
            .cur
            .as_ref()
            .map(|d| d.duration_ms)
            .or_else(|| self.queue.current().map(|e| e.track.duration_ms))
            .unwrap_or(0);
        let st = PlayerState {
            status: self.status,
            current: self.queue.current().map(|e| e.track.clone()),
            queue_index: self.queue.current_index(),
            can_go_back: self.queue.can_go_back(self.repeat),
            queue: self.queue.tracks(),
            position_ms: self.position_ms,
            duration_ms,
            volume: self.volume,
            muted: self.muted,
            shuffle: self.queue.is_shuffled(),
            repeat: self.repeat,
            sleep_timer_ms: remaining,
            sleep_at_end_of_track: self.sleep_eot,
            context: self.context.clone(),
            output_device: self.out.as_ref().map(|o| o.device_name.clone()),
        };
        self.shared.publish_state(st);
    }

    fn mark_session_dirty(&mut self) {
        if self.session_dirty.is_none() {
            self.session_dirty = Some(Instant::now());
        }
    }

    fn build_session(&self) -> Session {
        Session {
            ids: self.queue.items().iter().map(|e| e.track.id).collect(),
            index: self.queue.current_index(),
            position_ms: self.position_ms,
            shuffle: self.queue.is_shuffled(),
            repeat: self.repeat,
            original_ranks: self.queue.original_ranks(),
            history: self.queue.history().iter().map(|t| t.id).collect(),
            context: self.context.clone(),
        }
    }

    fn save_session_now(&mut self) {
        self.session_dirty = None;
        self.last_session_save = Instant::now();
        let s = self.build_session();
        let _ = self.bg.send(Bg::SaveSession(Box::new(s)));
    }

    fn restore_session(&mut self) {
        if !self.cfg.resume_on_start {
            return;
        }
        let sess: Session = match crate::db::kv_get(&self.shared.db, "player_session") {
            Ok(Some(s)) => s,
            Ok(None) => return,
            Err(e) => {
                log::warn!("cannot read player session: {e}");
                return;
            }
        };
        if sess.ids.is_empty() {
            return;
        }
        let found = match library::tracks::get_many(&self.shared.db, &sess.ids) {
            Ok(v) => v,
            Err(e) => {
                log::warn!("cannot restore queue: {e}");
                return;
            }
        };
        let map: std::collections::HashMap<TrackId, Track> = found.into_iter().map(|t| (t.id, t)).collect();
        let mut tracks = Vec::new();
        let mut ranks = Vec::new();
        let mut new_index = None;
        for (i, id) in sess.ids.iter().enumerate() {
            if let Some(t) = map.get(id) {
                if sess.index.is_some_and(|ix| i >= ix) && new_index.is_none() {
                    new_index = Some(tracks.len());
                }
                tracks.push(t.clone());
                if let Some(r) = sess.original_ranks.get(i) {
                    ranks.push(*r);
                }
            }
        }
        if tracks.is_empty() {
            return;
        }
        if ranks.len() != tracks.len() {
            ranks.clear();
        }
        let index = sess.index.and(new_index);
        self.repeat = sess.repeat;
        self.context = sess.context;
        self.queue.restore(tracks, index, sess.shuffle, &ranks);
        if !sess.history.is_empty() {
            if let Ok(found) = library::tracks::get_many(&self.shared.db, &sess.history) {
                let hmap: std::collections::HashMap<TrackId, Track> = found.into_iter().map(|t| (t.id, t)).collect();
                self.queue.set_history(sess.history.iter().filter_map(|id| hmap.get(id).cloned()).collect());
            }
        }
        if let Some(i) = self.queue.current_index() {
            let pos = sess.position_ms;
            self.start_track(i, pos, false, EndReason::Reload);
        }
    }

    fn shutdown(&mut self, ack: Option<Sender<()>>) {
        self.drop_cur(EndReason::Stop);
        self.drop_next();
        self.save_session_now();
        // Settings (volume) may be pending a debounced save.
        if self.volume_save_at.take().is_some() {
            let s = self.shared.settings.read().clone();
            let _ = self.bg.send(Bg::SaveSettings(Box::new(s)));
        }
        self.out = None;
        self.done = true;
        if let Some(a) = ack {
            let _ = a.send(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::classify_play;

    #[test]
    fn completed_at_half_or_four_minutes() {
        assert_eq!(classify_play(100_000, 200_000, false), (true, false));
        assert_eq!(classify_play(99_999, 200_000, false), (false, false));
        assert_eq!(classify_play(240_000, 900_000, false), (true, false));
        assert_eq!(classify_play(239_000, 900_000, false), (false, false));
    }

    #[test]
    fn skip_only_when_early_user_skip() {
        assert_eq!(classify_play(10_000, 200_000, true), (false, true));
        assert_eq!(classify_play(29_999, 200_000, true), (false, true));
        assert_eq!(classify_play(30_000, 200_000, true), (false, false));
        // Short track skipped past 50% counts as completed, not skipped.
        assert_eq!(classify_play(12_000, 20_000, true), (true, false));
        // Natural end is never a skip.
        assert_eq!(classify_play(5_000, 200_000, false), (false, false));
    }

    #[test]
    fn unknown_duration_does_not_panic() {
        assert_eq!(classify_play(1_000, 0, true), (true, false));
    }
}
