//! Windows System Media Transport Controls (media flyout + hardware media keys).

use std::time::{Duration, Instant};

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection,
};
use tauri::{AppHandle, Manager};

use crate::audio::PlayerHandle;
use crate::models::{PlaybackStatus, PlayerState, Settings, TrackId};
use crate::state::AppState;

const RETRY_AFTER: Duration = Duration::from_secs(10);
const DEFAULT_SEEK_MS: u64 = 10_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Playing,
    Paused,
    Stopped,
}

pub struct Media {
    app: AppHandle,
    controls: Option<MediaControls>,
    last_failure: Option<Instant>,
    last_track: Option<(Option<TrackId>, Option<String>)>,
    /// What was last reported: kind, position (ms) and when.
    last_pb: Option<(Kind, u64, Instant)>,
}

fn kind_of(s: PlaybackStatus) -> Kind {
    match s {
        PlaybackStatus::Playing | PlaybackStatus::Loading => Kind::Playing,
        PlaybackStatus::Paused => Kind::Paused,
        PlaybackStatus::Stopped => Kind::Stopped,
    }
}

/// Does the OS need a fresh timeline update? Playing: only when the real position drifts from
/// what the OS extrapolates. Paused/Stopped: only when it moved.
fn needs_update(last: Option<(Kind, u64, Instant)>, kind: Kind, pos_ms: u64, now: Instant) -> bool {
    let Some((lk, lpos, at)) = last else { return true };
    if lk != kind {
        return true;
    }
    match kind {
        Kind::Playing => {
            let expected = lpos + now.duration_since(at).as_millis() as u64;
            expected.abs_diff(pos_ms) > 1500
        }
        _ => lpos.abs_diff(pos_ms) > 500,
    }
}

impl Media {
    pub fn new(app: AppHandle) -> Self {
        Self { app, controls: None, last_failure: None, last_track: None, last_pb: None }
    }

    fn create(&mut self) -> Option<MediaControls> {
        // SMTC on Windows needs the main window's HWND. On Linux souvlaki talks MPRIS over
        // D-Bus (`dbus_name`) and needs no window.
        #[cfg(windows)]
        let hwnd: Option<*mut std::ffi::c_void> = Some(self.app.get_webview_window("main")?.hwnd().ok()?.0 as _);
        #[cfg(not(windows))]
        let hwnd: Option<*mut std::ffi::c_void> = None;
        let cfg = PlatformConfig { display_name: "Foxtrot", dbus_name: "app.foxtrot.player", hwnd };
        let mut c = MediaControls::new(cfg).map_err(|e| log::warn!("SMTC unavailable: {e:?}")).ok()?;
        let app = self.app.clone();
        c.attach(move |ev| handle_event(&app, ev)).map_err(|e| log::warn!("SMTC attach failed: {e:?}")).ok()?;
        Some(c)
    }

    pub fn sync(&mut self, st: &PlayerState, settings: &Settings) {
        if !settings.media_controls {
            self.shutdown();
            return;
        }
        if self.controls.is_none() {
            if self.last_failure.is_some_and(|t| t.elapsed() < RETRY_AFTER) {
                return;
            }
            match self.create() {
                Some(c) => {
                    self.controls = Some(c);
                    self.last_track = None;
                    self.last_pb = None;
                }
                None => {
                    self.last_failure = Some(Instant::now());
                    return;
                }
            }
        }
        let Some(c) = self.controls.as_mut() else { return };

        let key = (st.current.as_ref().map(|t| t.id), st.current.as_ref().and_then(|t| t.cover_path.clone()));
        if self.last_track.as_ref() != Some(&key) {
            self.last_track = Some(key);
            self.last_pb = None;
            let res = match &st.current {
                Some(t) => {
                    let cover = t
                        .cover_path
                        .as_deref()
                        .filter(|p| std::path::Path::new(p).exists())
                        // souvlaki (Windows) strips "file://" and hands the rest to
                        // StorageFile::GetFileFromPathAsync, so it needs a raw Windows path,
                        // not a proper file URL ("file:///C:/..." would become "/C:/...").
                        .map(|p| format!("file://{p}"));
                    let dur = if st.duration_ms > 0 { st.duration_ms } else { t.duration_ms };
                    c.set_metadata(MediaMetadata {
                        title: Some(&t.title),
                        artist: Some(&t.artist),
                        album: t.album.as_deref(),
                        cover_url: cover.as_deref(),
                        duration: (dur > 0).then(|| Duration::from_millis(dur)),
                    })
                }
                None => c.set_metadata(MediaMetadata::default()),
            };
            if let Err(e) = res {
                log::debug!("SMTC metadata failed: {e:?}");
            }
        }

        let kind = if st.current.is_none() { Kind::Stopped } else { kind_of(st.status) };
        let now = Instant::now();
        if needs_update(self.last_pb, kind, st.position_ms, now) {
            let progress = Some(MediaPosition(Duration::from_millis(st.position_ms)));
            let pb = match kind {
                Kind::Playing => MediaPlayback::Playing { progress },
                Kind::Paused => MediaPlayback::Paused { progress },
                Kind::Stopped => MediaPlayback::Stopped,
            };
            if let Err(e) = c.set_playback(pb) {
                log::debug!("SMTC playback failed: {e:?}");
            }
            self.last_pb = Some((kind, st.position_ms, now));
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(mut c) = self.controls.take() {
            let _ = c.set_playback(MediaPlayback::Stopped);
            let _ = c.detach();
        }
        self.last_track = None;
        self.last_pb = None;
    }
}

fn seek_by(p: &PlayerHandle, dir: SeekDirection, delta_ms: u64) {
    let st = p.state();
    let target = match dir {
        SeekDirection::Forward => {
            let t = st.position_ms.saturating_add(delta_ms);
            if st.duration_ms > 0 { t.min(st.duration_ms) } else { t }
        }
        SeekDirection::Backward => st.position_ms.saturating_sub(delta_ms),
    };
    p.seek(target);
}

fn handle_event(app: &AppHandle, ev: MediaControlEvent) {
    let Some(state) = app.try_state::<AppState>() else { return };
    let p = &state.player;
    match ev {
        MediaControlEvent::Play => p.play(),
        MediaControlEvent::Pause => p.pause(),
        MediaControlEvent::Toggle => p.toggle(),
        MediaControlEvent::Next => p.next(),
        MediaControlEvent::Previous => p.prev(),
        MediaControlEvent::Stop => p.stop(),
        MediaControlEvent::SetPosition(MediaPosition(d)) => p.seek(d.as_millis() as u64),
        MediaControlEvent::Seek(dir) => seek_by(p, dir, DEFAULT_SEEK_MS),
        MediaControlEvent::SeekBy(dir, d) => seek_by(p, dir, d.as_millis() as u64),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_update_rules() {
        let t0 = Instant::now();
        assert!(needs_update(None, Kind::Playing, 0, t0));
        let last = Some((Kind::Playing, 10_000, t0));
        // Natural progress: no update.
        assert!(!needs_update(last, Kind::Playing, 10_000, t0));
        // A seek forward: update.
        assert!(needs_update(last, Kind::Playing, 60_000, t0));
        // Kind change: update.
        assert!(needs_update(last, Kind::Paused, 10_000, t0));
        let paused = Some((Kind::Paused, 10_000, t0));
        assert!(!needs_update(paused, Kind::Paused, 10_200, t0));
        assert!(needs_update(paused, Kind::Paused, 12_000, t0));
    }
}
