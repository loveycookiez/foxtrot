//! ffmpeg fallback decoder: used when symphonia cannot open/decode a file (WMA, APE, WavPack,
//! HE-AAC, AC3, ...). ffmpeg writes f32le stereo at the output rate to stdout; a helper thread
//! reads it into a bounded channel so the audio thread never blocks on the pipe.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Bytes per chunk read from ffmpeg's stdout.
const CHUNK_BYTES: usize = 64 * 1024;
/// Bounded queue depth (chunks): ~1 MB, a few seconds of audio.
const QUEUE_CHUNKS: usize = 16;
const PROBE_TIMEOUT: Duration = Duration::from_secs(20);
/// Give up if ffmpeg produces nothing for this long.
const STALL_LIMIT: Duration = Duration::from_secs(15);

static FFMPEG: OnceLock<PathBuf> = OnceLock::new();

/// Set once at startup (`<app_data>/tools/ffmpeg.exe`; on Linux the `ffmpeg` on `PATH` if any).
pub fn set_ffmpeg_path(p: PathBuf) {
    let _ = FFMPEG.set(p);
}

pub fn ffmpeg_exe() -> Option<PathBuf> {
    FFMPEG.get().filter(|p| p.is_file()).cloned()
}

pub fn missing_msg(path: &Path) -> String {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("Playing .{} files needs ffmpeg. Install it from the Downloads page.", ext.to_ascii_lowercase()),
        None => "Playing this file needs ffmpeg. Install it from the Downloads page.".to_string(),
    }
}

fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    for (k, v) in crate::download::tools::host_env() {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    c.stdin(Stdio::null());
    c
}

/// Parse `Duration: HH:MM:SS.xx` from ffmpeg's banner output.
pub fn parse_duration_ms(text: &str) -> Option<u64> {
    let i = text.find("Duration:")?;
    let rest = text[i + 9..].trim_start();
    let end = rest.find(|c: char| c == ',' || c.is_whitespace()).unwrap_or(rest.len());
    let mut it = rest[..end].split(':');
    let h: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let s: f64 = it.next()?.parse().ok()?;
    Some(((h * 3600.0 + m * 60.0 + s) * 1000.0) as u64)
}

fn to_f32(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

pub struct FfDecoder {
    exe: PathBuf,
    path: PathBuf,
    out_rate: u32,
    child: Option<Child>,
    rx: Option<Receiver<Vec<f32>>>,
    stderr: Arc<Mutex<String>>,
    /// Frames received since the last (re)start.
    frames: u64,
    done: bool,
    last_data: Instant,
    pub duration_ms: Option<u64>,
}

impl FfDecoder {
    pub fn open(path: &Path, out_rate: u32, start_ms: u64) -> Result<Self, String> {
        let exe = ffmpeg_exe().ok_or_else(|| missing_msg(path))?;
        let (duration_ms, has_audio) = Self::probe(&exe, path)?;
        if !has_audio {
            return Err("unsupported or corrupt file: no audio stream".into());
        }
        let mut me = Self {
            exe,
            path: path.to_path_buf(),
            out_rate: out_rate.max(1),
            child: None,
            rx: None,
            stderr: Arc::new(Mutex::new(String::new())),
            frames: 0,
            done: false,
            last_data: Instant::now(),
            duration_ms,
        };
        me.start(start_ms)?;
        Ok(me)
    }

    /// Run `ffmpeg -i file` (no output): prints stream info and the duration to stderr.
    fn probe(exe: &Path, path: &Path) -> Result<(Option<u64>, bool), String> {
        let mut child = command(exe)
            .args(["-hide_banner", "-nostdin", "-i"])
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start ffmpeg: {e}"))?;
        let mut err = child.stderr.take();
        let (tx, rx) = sync_channel::<String>(1);
        std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(e) = err.as_mut() {
                let _ = e.take(1 << 20).read_to_end(&mut s);
            }
            let _ = tx.send(String::from_utf8_lossy(&s).into_owned());
        });
        let text = match rx.recv_timeout(PROBE_TIMEOUT) {
            Ok(t) => t,
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("ffmpeg timed out reading the file".into());
            }
        };
        let _ = child.wait();
        Ok((parse_duration_ms(&text).filter(|d| *d > 0), text.contains("Audio:")))
    }

    fn stop(&mut self) {
        self.rx = None; // unblocks a reader stuck on a full channel
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    fn start(&mut self, pos_ms: u64) -> Result<(), String> {
        self.stop();
        let mut cmd = command(&self.exe);
        cmd.args(["-nostdin", "-v", "error"]);
        if pos_ms > 0 {
            cmd.arg("-ss").arg(format!("{:.3}", pos_ms as f64 / 1000.0));
        }
        cmd.arg("-i")
            .arg(&self.path)
            .args(["-vn", "-sn", "-dn", "-f", "f32le", "-ac", "2", "-ar"])
            .arg(self.out_rate.to_string())
            .arg("-")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| format!("cannot start ffmpeg: {e}"))?;
        let mut out = child.stdout.take().ok_or("ffmpeg stdout unavailable")?;
        let mut err = child.stderr.take();
        self.stderr = Arc::new(Mutex::new(String::new()));
        let errbuf = self.stderr.clone();
        std::thread::Builder::new()
            .name("ffmpeg-stderr".into())
            .spawn(move || {
                let mut s = Vec::new();
                if let Some(e) = err.as_mut() {
                    let _ = e.take(64 * 1024).read_to_end(&mut s);
                }
                if let Ok(mut g) = errbuf.lock() {
                    *g = String::from_utf8_lossy(&s).into_owned();
                }
            })
            .map_err(|e| format!("cannot start reader: {e}"))?;
        let (tx, rx) = sync_channel::<Vec<f32>>(QUEUE_CHUNKS);
        std::thread::Builder::new()
            .name("ffmpeg-read".into())
            .spawn(move || {
                let mut buf = vec![0u8; CHUNK_BYTES];
                let mut have = 0usize;
                loop {
                    match out.read(&mut buf[have..]) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => have += n,
                    }
                    let usable = have & !7; // whole stereo f32 frames
                    if have == buf.len() {
                        if tx.send(to_f32(&buf[..usable])).is_err() {
                            return;
                        }
                        buf.copy_within(usable..have, 0);
                        have -= usable;
                    }
                }
                let usable = have & !7;
                if usable > 0 {
                    let _ = tx.send(to_f32(&buf[..usable]));
                }
            })
            .map_err(|e| format!("cannot start reader: {e}"))?;
        self.child = Some(child);
        self.rx = Some(rx);
        self.frames = 0;
        self.done = false;
        self.last_data = Instant::now();
        Ok(())
    }

    /// Append stereo f32 at the output rate to `out`. Ok(true): more may follow (possibly
    /// nothing yet); Ok(false): end of stream.
    pub fn fill(&mut self, out: &mut Vec<f32>) -> Result<bool, String> {
        if self.done {
            return Ok(false);
        }
        let Some(rx) = self.rx.as_ref() else { return Ok(false) };
        let got = match rx.try_recv() {
            Ok(v) => Some(v),
            Err(TryRecvError::Empty) => match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(v) => Some(v),
                Err(RecvTimeoutError::Timeout) => {
                    if self.last_data.elapsed() > STALL_LIMIT {
                        return Err("ffmpeg stopped producing audio".into());
                    }
                    return Ok(true);
                }
                Err(RecvTimeoutError::Disconnected) => None,
            },
            Err(TryRecvError::Disconnected) => None,
        };
        match got {
            Some(v) => {
                self.last_data = Instant::now();
                self.frames += (v.len() / 2) as u64;
                out.extend_from_slice(&v);
                Ok(true)
            }
            None => {
                self.done = true;
                let status = self.child.as_mut().and_then(|c| c.wait().ok());
                if self.frames == 0 && status.is_some_and(|s| !s.success()) {
                    std::thread::sleep(Duration::from_millis(50)); // let the stderr thread finish
                    let msg = self.stderr.lock().map(|g| g.trim().to_string()).unwrap_or_default();
                    let msg = msg.lines().last().unwrap_or("").to_string();
                    return Err(format!("ffmpeg could not decode the file: {msg}"));
                }
                Ok(false)
            }
        }
    }

    pub fn seek(&mut self, ms: u64) -> Result<(), String> {
        self.start(ms)
    }
}

impl Drop for FfDecoder {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_duration() {
        assert_eq!(parse_duration_ms("  Duration: 00:03:25.50, start: 0.0, bitrate: 128 kb/s"), Some(205_500));
        assert_eq!(parse_duration_ms("Duration: N/A, bitrate: N/A"), None);
    }

    #[test]
    fn missing_message() {
        assert_eq!(
            missing_msg(Path::new("a/b.WMA")),
            "Playing .wma files needs ffmpeg. Install it from the Downloads page."
        );
    }
}
