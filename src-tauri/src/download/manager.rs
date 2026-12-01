//! Job queue + the download/processing pipeline.
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde_json::json;
use tauri::AppHandle;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::watch;

use super::matcher::{self, Decision, SourceInfo};
use super::metadata::sanitize_filename;
use super::sources::deezer;
use super::tagging::{self, TagData};
use super::tools::{self, command, ytdlp_path};
use super::{loudness, Ctx};
use crate::db::Db;
use crate::error::{now_ms, AppError, AppResult};
use crate::models::*;
use crate::state::{Paths, SharedSettings};

enum Stop {
    Cancelled,
    /// Status/error already recorded on the job (NeedsReview, Skipped, Failed with candidates).
    Handled,
    Error(String),
}

impl From<AppError> for Stop {
    fn from(e: AppError) -> Self {
        Stop::Error(e.to_string())
    }
}

struct Inner {
    ctx: Ctx,
    jobs: Mutex<HashMap<String, DownloadJob>>,
    queue: Mutex<VecDeque<String>>,
    running: Mutex<HashMap<String, watch::Sender<bool>>>,
    last_emit: Mutex<HashMap<String, Instant>>,
    installing: AtomicBool,
    tools_lock: tokio::sync::Mutex<()>,
}

#[derive(Clone)]
pub struct DownloadManager {
    inner: Arc<Inner>,
}

impl DownloadManager {
    /// Must not block. Re-queues jobs that were unfinished at last shutdown.
    pub fn new(app: AppHandle, db: Db, paths: Paths, settings: SharedSettings) -> Self {
        Self::build(Some(app), db, paths, settings)
    }

    pub fn build(app: Option<AppHandle>, db: Db, paths: Paths, settings: SharedSettings) -> Self {
        let inner = Arc::new(Inner {
            ctx: Ctx::new(app, db, paths, settings),
            jobs: Mutex::new(HashMap::new()),
            queue: Mutex::new(VecDeque::new()),
            running: Mutex::new(HashMap::new()),
            last_emit: Mutex::new(HashMap::new()),
            installing: AtomicBool::new(false),
            tools_lock: tokio::sync::Mutex::new(()),
        });
        let i2 = inner.clone();
        tauri::async_runtime::spawn(async move {
            let i3 = i2.clone();
            let _ = tokio::task::spawn_blocking(move || i3.restore()).await;
            i2.pump();
        });
        Self { inner }
    }

    pub fn ctx(&self) -> Ctx {
        self.inner.ctx.clone()
    }

    pub fn enqueue(&self, requests: Vec<DownloadRequest>) -> AppResult<Vec<String>> {
        let mut ids = Vec::new();
        for req in requests {
            let id = uuid::Uuid::new_v4().to_string();
            let now = now_ms();
            let job = DownloadJob {
                id: id.clone(),
                request: req,
                status: DownloadStatus::Queued,
                progress: 0.0,
                speed: None,
                eta: None,
                error: None,
                chosen: None,
                candidates: vec![],
                track_id: None,
                created_at: now,
                updated_at: now,
            };
            self.inner.jobs.lock().insert(id.clone(), job.clone());
            self.inner.persist(&job);
            self.inner.ctx.emit("download:job", &job);
            self.inner.queue.lock().push_back(id.clone());
            ids.push(id);
        }
        self.inner.pump();
        Ok(ids)
    }

    pub fn list(&self) -> Vec<DownloadJob> {
        let mut v: Vec<DownloadJob> = self.inner.jobs.lock().values().cloned().collect();
        v.sort_by_key(|j| j.created_at);
        v
    }

    pub fn cancel(&self, id: &str) -> AppResult<()> {
        if let Some(tx) = self.inner.running.lock().get(id) {
            let _ = tx.send(true);
            return Ok(());
        }
        self.inner.queue.lock().retain(|q| q != id);
        let status = self.inner.jobs.lock().get(id).map(|j| j.status).ok_or_else(|| AppError::NotFound(format!("job {id}")))?;
        if matches!(status, DownloadStatus::Queued | DownloadStatus::NeedsReview | DownloadStatus::Failed) {
            self.inner.update(id, |j| {
                j.status = DownloadStatus::Cancelled;
                j.speed = None;
                j.eta = None;
            });
        }
        Ok(())
    }

    pub fn retry(&self, id: &str) -> AppResult<()> {
        let job = self.inner.jobs.lock().get(id).cloned().ok_or_else(|| AppError::NotFound(format!("job {id}")))?;
        if !matches!(job.status, DownloadStatus::Failed | DownloadStatus::Cancelled | DownloadStatus::NeedsReview | DownloadStatus::Skipped) {
            return Err(AppError::Invalid("job is not retryable".into()));
        }
        let reuse = job.chosen.as_ref().map(|c| c.url.clone()).filter(|_| job.status != DownloadStatus::NeedsReview);
        self.inner.requeue(id, reuse);
        Ok(())
    }

    pub fn pick_candidate(&self, id: &str, url: &str) -> AppResult<()> {
        let job = self.inner.jobs.lock().get(id).cloned().ok_or_else(|| AppError::NotFound(format!("job {id}")))?;
        if self.inner.running.lock().contains_key(id) || matches!(job.status, DownloadStatus::Done) {
            return Err(AppError::Invalid("job cannot be changed in its current state".into()));
        }
        if url.trim().is_empty() {
            return Err(AppError::Invalid("empty url".into()));
        }
        let chosen = job.candidates.iter().find(|c| c.url == url).cloned().unwrap_or_else(|| MatchCandidate {
            url: url.to_string(),
            title: String::new(),
            channel: String::new(),
            duration_ms: None,
            thumbnail_url: None,
            score: 1.0,
            reasons: vec!["picked manually".into()],
        });
        self.inner.update(id, |j| j.chosen = Some(chosen));
        self.inner.requeue(id, Some(url.to_string()));
        Ok(())
    }

    pub fn clear_finished(&self) -> AppResult<()> {
        let ids: Vec<String> = self
            .inner
            .jobs
            .lock()
            .values()
            .filter(|j| matches!(j.status, DownloadStatus::Done | DownloadStatus::Failed | DownloadStatus::Cancelled | DownloadStatus::Skipped))
            .map(|j| j.id.clone())
            .collect();
        for id in &ids {
            self.inner.jobs.lock().remove(id);
            let _ = self.inner.ctx.db.with(|c| {
                c.execute("DELETE FROM download_jobs WHERE id = ?1", [id])?;
                Ok(())
            });
        }
        Ok(())
    }

    pub async fn tools_status(&self) -> ToolsStatus {
        tools::status(&self.inner.ctx.paths, self.inner.installing.load(Ordering::Relaxed)).await
    }

    pub async fn tools_install(&self) -> AppResult<ToolsStatus> {
        let _g = self.inner.tools_lock.lock().await;
        self.inner.installing.store(true, Ordering::Relaxed);
        let r = tools::install_all(&self.inner.ctx).await;
        self.inner.installing.store(false, Ordering::Relaxed);
        r?;
        Ok(tools::status(&self.inner.ctx.paths, false).await)
    }
}

impl Inner {
    fn persist(&self, job: &DownloadJob) {
        let data = match serde_json::to_string(job) {
            Ok(d) => d,
            Err(_) => return,
        };
        let status = serde_json::to_value(job.status).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        let _ = self.ctx.db.with(|c| {
            c.execute(
                "INSERT INTO download_jobs(id, data, status, created_at, updated_at) VALUES(?1,?2,?3,?4,?5)
                 ON CONFLICT(id) DO UPDATE SET data=excluded.data, status=excluded.status, updated_at=excluded.updated_at",
                rusqlite::params![job.id, data, status, job.created_at, job.updated_at],
            )?;
            Ok(())
        });
    }

    fn restore(&self) {
        let rows: Vec<String> = self
            .ctx
            .db
            .with(|c| {
                let mut st = c.prepare("SELECT data FROM download_jobs ORDER BY created_at")?;
                let r = st.query_map([], |r| r.get::<_, String>(0))?.filter_map(|x| x.ok()).collect();
                Ok(r)
            })
            .unwrap_or_default();
        for data in rows {
            let Ok(mut job) = serde_json::from_str::<DownloadJob>(&data) else { continue };
            if matches!(job.status, DownloadStatus::Queued | DownloadStatus::Matching | DownloadStatus::Downloading | DownloadStatus::Processing) {
                job.status = DownloadStatus::Queued;
                job.progress = 0.0;
                job.speed = None;
                job.eta = None;
                self.queue.lock().push_back(job.id.clone());
                self.persist(&job);
            }
            self.jobs.lock().insert(job.id.clone(), job);
        }
    }

    fn requeue(self: &Arc<Self>, id: &str, force_url: Option<String>) {
        self.update(id, |j| {
            j.status = DownloadStatus::Queued;
            j.progress = 0.0;
            j.error = None;
            j.speed = None;
            j.eta = None;
            if force_url.is_some() {
                j.request.force_url = force_url.clone();
            }
        });
        {
            let mut q = self.queue.lock();
            if !q.iter().any(|x| x == id) {
                q.push_back(id.to_string());
            }
        }
        self.pump();
    }

    /// Mutate a job, persist it and emit `download:job`.
    fn update(&self, id: &str, f: impl FnOnce(&mut DownloadJob)) {
        let snapshot = {
            let mut jobs = self.jobs.lock();
            let Some(j) = jobs.get_mut(id) else { return };
            f(j);
            j.updated_at = now_ms();
            j.clone()
        };
        self.persist(&snapshot);
        self.ctx.emit("download:job", &snapshot);
    }

    /// In-memory progress update, emitted at most ~4/s, never persisted.
    fn progress(&self, id: &str, progress: f32, speed: Option<String>, eta: Option<String>) {
        let snapshot = {
            let mut jobs = self.jobs.lock();
            let Some(j) = jobs.get_mut(id) else { return };
            j.progress = progress.clamp(0.0, 1.0);
            j.speed = speed;
            j.eta = eta;
            j.updated_at = now_ms();
            j.clone()
        };
        let mut le = self.last_emit.lock();
        let due = le.get(id).map(|t| t.elapsed() >= Duration::from_millis(250)).unwrap_or(true);
        if due {
            le.insert(id.to_string(), Instant::now());
            drop(le);
            self.ctx.emit("download:job", &snapshot);
        }
    }

    fn set_status(&self, id: &str, status: DownloadStatus, progress: Option<f32>) {
        self.update(id, |j| {
            j.status = status;
            if let Some(p) = progress {
                j.progress = p;
            }
            j.speed = None;
            j.eta = None;
        });
    }

    fn prune_finished(&self) {
        let ids = {
            let jobs = self.jobs.lock();
            prune_ids(jobs.values().map(|j| (j.id.clone(), j.created_at, is_finished(j.status))).collect(), KEEP_FINISHED)
        };
        for id in &ids {
            self.jobs.lock().remove(id);
            let _ = self.ctx.db.with(|c| {
                c.execute("DELETE FROM download_jobs WHERE id = ?1", [id])?;
                Ok(())
            });
        }
    }

    fn pump(self: &Arc<Self>) {
        loop {
            let max = self.ctx.settings.read().concurrent_downloads.max(1) as usize;
            let (id, rx) = {
                let mut running = self.running.lock();
                if running.len() >= max {
                    return;
                }
                let Some(id) = self.queue.lock().pop_front() else { return };
                let is_queued = self.jobs.lock().get(&id).map(|j| j.status == DownloadStatus::Queued).unwrap_or(false);
                if !is_queued {
                    continue;
                }
                let (tx, rx) = watch::channel(false);
                running.insert(id.clone(), tx);
                (id, rx)
            };
            let me = self.clone();
            tauri::async_runtime::spawn(async move {
                me.run_job(id.clone(), rx).await;
                me.running.lock().remove(&id);
                me.last_emit.lock().remove(&id);
                me.prune_finished();
                me.pump();
            });
        }
    }

    async fn run_job(self: &Arc<Self>, id: String, mut cancel: watch::Receiver<bool>) {
        let tmp = self.ctx.paths.temp_dir.join(&id);
        let res = self.pipeline(&id, &mut cancel, &tmp).await;
        let _ = tokio::fs::remove_dir_all(&tmp).await;
        match res {
            Ok(()) | Err(Stop::Handled) => {}
            Err(Stop::Cancelled) => self.set_status(&id, DownloadStatus::Cancelled, None),
            Err(Stop::Error(msg)) => {
                log::warn!("download job {id} failed: {msg}");
                self.update(&id, |j| {
                    j.status = DownloadStatus::Failed;
                    j.error = Some(msg);
                    j.speed = None;
                    j.eta = None;
                });
            }
        }
    }

    async fn ensure_tools(&self) -> Result<(), Stop> {
        if tools::tools_present(&self.ctx.paths) {
            return Ok(());
        }
        let _g = self.tools_lock.lock().await;
        if tools::tools_present(&self.ctx.paths) {
            return Ok(());
        }
        self.installing.store(true, Ordering::Relaxed);
        let r = tools::ensure(&self.ctx).await;
        self.installing.store(false, Ordering::Relaxed);
        r.map_err(|e| Stop::Error(format!("Could not install yt-dlp/ffmpeg: {e}")))
    }

    fn job(&self, id: &str) -> Result<DownloadJob, Stop> {
        self.jobs.lock().get(id).cloned().ok_or_else(|| Stop::Error("job disappeared".into()))
    }

    async fn pipeline(self: &Arc<Self>, id: &str, cancel: &mut watch::Receiver<bool>, tmp: &Path) -> Result<(), Stop> {
        let settings = self.ctx.settings();
        self.update(id, |j| {
            j.status = DownloadStatus::Matching;
            j.progress = 0.0;
            j.error = None;
        });
        self.ensure_tools().await?;
        let job = self.job(id)?;
        let mut track = job.request.track.clone();

        // duplicates
        if settings.skip_duplicates && job.request.force_url.is_none() {
            if let Ok(Some(existing)) =
                crate::library::tracks::find_duplicate(&self.ctx.db, &track.title, &track.artist, track.isrc.as_deref())
            {
                self.update(id, |j| {
                    j.status = DownloadStatus::Skipped;
                    j.track_id = Some(existing);
                    j.error = Some("Already in your library".into());
                });
                return Err(Stop::Handled);
            }
        }

        // enrich metadata (ISRC/album/cover/year) before matching: improves accuracy
        let before = (track.isrc.clone(), track.album.clone(), track.cover_url.clone(), track.year);
        let _ = cancellable(cancel, tokio::time::timeout(Duration::from_secs(25), deezer::enrich(&self.ctx, &mut track))).await?;
        if before != (track.isrc.clone(), track.album.clone(), track.cover_url.clone(), track.year) {
            let t2 = track.clone();
            self.update(id, move |j| j.request.track = t2);
        }

        // pick the audio URL
        let (url, chosen): (String, Option<MatchCandidate>) = if let Some(u) = job.request.force_url.clone() {
            let c = job.chosen.clone().filter(|c| c.url == u).unwrap_or_else(|| manual_candidate(&u, "chosen manually"));
            (u, Some(c))
        } else if let Some(u) = track.audio_url.clone() {
            (u.clone(), Some(manual_candidate(&u, "direct link")))
        } else {
            let src = SourceInfo {
                title: track.title.clone(),
                artist: track.artist.clone(),
                duration_ms: track.duration_ms,
                isrc: track.isrc.clone(),
            };
            let cands = cancellable(cancel, matcher::find(&self.ctx, &src, settings.prefer_youtube_music, settings.match_auto_accept)).await??;
            let top: Vec<MatchCandidate> = cands.iter().take(5).cloned().collect();
            match matcher::decide(&cands, settings.match_auto_accept, settings.match_min_score) {
                Decision::Accept => {
                    let best = cands[0].clone();
                    self.update(id, |j| {
                        j.candidates = top;
                        j.chosen = Some(best.clone());
                    });
                    (best.url.clone(), Some(best))
                }
                Decision::Review => {
                    self.update(id, |j| {
                        j.status = DownloadStatus::NeedsReview;
                        j.candidates = top;
                        j.error = Some("Not sure which version is right: please pick one.".into());
                    });
                    return Err(Stop::Handled);
                }
                Decision::Fail => {
                    let msg = match cands.first() {
                        Some(c) => format!(
                            "No confident match for \"{} - {}\" (best score {:.2} is below the minimum {:.2}). Pick a candidate manually or retry with a link.",
                            track.artist, track.title, c.score, settings.match_min_score
                        ),
                        None => format!("No results found for \"{} - {}\".", track.artist, track.title),
                    };
                    self.update(id, |j| {
                        j.status = DownloadStatus::Failed;
                        j.candidates = top;
                        j.error = Some(msg);
                    });
                    return Err(Stop::Handled);
                }
            }
        };
        if let Some(c) = &chosen {
            let c2 = c.clone();
            self.update(id, |j| j.chosen = Some(c2));
        }

        // download
        let _ = tokio::fs::remove_dir_all(tmp).await;
        tokio::fs::create_dir_all(tmp).await.map_err(AppError::from)?;
        self.set_status(id, DownloadStatus::Downloading, Some(0.0));
        let file = self.download_audio(id, &url, tmp, &settings, cancel).await?;

        // process
        self.set_status(id, DownloadStatus::Processing, Some(0.85));
        let track_id = self.finalize(id, &track, &url, chosen.as_ref(), &file, &settings, cancel).await?;
        let playlist = job.request.add_to_playlist;
        if let Some(pid) = playlist {
            if let Err(e) = crate::library::playlists::add_tracks(&self.ctx.db, pid, &[track_id]) {
                log::warn!("could not add to playlist {pid}: {e}");
            }
        }
        self.update(id, |j| {
            j.status = DownloadStatus::Done;
            j.progress = 1.0;
            j.track_id = Some(track_id);
            j.error = None;
            j.speed = None;
            j.eta = None;
        });
        self.ctx.emit("library:changed", json!({ "trackIds": [track_id] }));
        Ok(())
    }

    async fn download_audio(
        self: &Arc<Self>,
        id: &str,
        url: &str,
        dir: &Path,
        s: &Settings,
        cancel: &mut watch::Receiver<bool>,
    ) -> Result<PathBuf, Stop> {
        let (fmt, selector) = match s.download_format {
            AudioFormat::Opus => ("opus", "bestaudio[acodec=opus]/bestaudio/best"),
            AudioFormat::M4a => ("m4a", "bestaudio[ext=m4a]/bestaudio/best"),
            AudioFormat::Mp3 => ("mp3", "bestaudio/best"),
            AudioFormat::Flac => ("flac", "bestaudio/best"),
        };
        if !crate::download::is_http_url(url) {
            return Err(Stop::Error("refusing to download a non-http(s) URL".into()));
        }
        let mut cmd = command(&ytdlp_path(&self.ctx.paths));
        cmd.args(["--ignore-config", "--no-warnings", "--no-playlist", "--newline", "--no-mtime", "--no-cache-dir"])
            .args(["--retries", "5", "--fragment-retries", "5", "--socket-timeout", "30", "--concurrent-fragments", "4"])
            .args(["-f", selector, "-x", "--audio-format", fmt])
            .args(["--progress-template", "download:RSPROG|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s"])
            .arg("--ffmpeg-location")
            .arg(tools::ffmpeg_dir(&self.ctx.paths))
            .arg("-P")
            .arg(dir)
            .args(["-o", "%(id)s.%(ext)s"]);
        if s.download_format == AudioFormat::Mp3 {
            cmd.args(["--audio-quality", &format!("{}K", s.mp3_bitrate.clamp(64, 320))]);
        }
        // `--` ends option parsing: a hostile URL can never be read as a yt-dlp option.
        cmd.arg("--").arg(url).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
        own_process_group(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| Stop::Error(format!("could not start yt-dlp: {e}")))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let me = self.clone();
        let jid = id.to_string();
        let out_task = tokio::spawn(async move {
            if let Some(so) = stdout {
                let mut lines = BufReader::new(so).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if let Some(rest) = line.strip_prefix("RSPROG|") {
                        let mut p = rest.split('|');
                        let pct = p.next().unwrap_or("").trim().trim_end_matches('%').trim().parse::<f32>().ok();
                        let speed = p.next().map(|x| x.trim().to_string()).filter(|x| !x.is_empty() && !x.contains("Unknown") && x != "N/A" && x != "NA");
                        let eta = p.next().map(|x| x.trim().to_string()).filter(|x| !x.is_empty() && !x.contains("Unknown") && x != "N/A" && x != "NA");
                        if let Some(pct) = pct {
                            me.progress(&jid, pct / 100.0 * 0.8, speed, eta);
                        }
                    }
                }
            }
        });
        let err_task = tokio::spawn(async move {
            let mut tail: Vec<String> = Vec::new();
            if let Some(se) = stderr {
                let mut lines = BufReader::new(se).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if line.contains("ERROR") {
                        tail.push(line);
                    }
                    if tail.len() > 6 {
                        tail.remove(0);
                    }
                }
            }
            tail
        });

        let status = tokio::select! {
            r = child.wait() => r.map_err(|e| Stop::Error(format!("yt-dlp: {e}")))?,
            _ = cancelled(cancel) => {
                kill_tree(&mut child).await;
                return Err(Stop::Cancelled);
            }
        };
        let _ = out_task.await;
        let errs = err_task.await.unwrap_or_default();
        if !status.success() {
            let msg = errs.last().cloned().unwrap_or_else(|| format!("yt-dlp exited with {status}"));
            return Err(Stop::Error(format!("Download failed: {}", msg.trim_start_matches("ERROR: ").trim())));
        }
        find_audio_file(dir).ok_or_else(|| Stop::Error("yt-dlp finished but produced no audio file".into()))
    }

    #[allow(clippy::too_many_arguments)]
    async fn finalize(
        self: &Arc<Self>,
        id: &str,
        t: &ResolvedTrack,
        url: &str,
        chosen: Option<&MatchCandidate>,
        file: &Path,
        s: &Settings,
        cancel: &mut watch::Receiver<bool>,
    ) -> Result<TrackId, Stop> {
        let ctx = &self.ctx;
        // cover
        let cover_url = t.cover_url.clone().or_else(|| chosen.and_then(|c| c.thumbnail_url.clone()));
        let mut cover_jpeg: Option<Vec<u8>> = None;
        let mut cover_path: Option<String> = None;
        let mut used_cover_url: Option<String> = None;
        if let Some(cu) = cover_url {
            let got = cancellable(cancel, async {
                if !crate::download::is_public_http_url(&cu) {
                    return Err(AppError::Invalid("cover url not allowed".into()));
                }
                let bytes = crate::download::read_limited(ctx.http.get(&cu).send().await?.error_for_status()?, crate::download::MAX_IMAGE_BYTES).await?;
                let b = bytes;
                tokio::task::spawn_blocking(move || tagging::process_cover(&b)).await.map_err(|e| AppError::Other(e.to_string()))?
            })
            .await?;
            match got {
                Ok(jpg) => {
                    let p = ctx.paths.covers_dir.join(format!("{}.jpg", uuid::Uuid::new_v4()));
                    let _ = tokio::fs::create_dir_all(&ctx.paths.covers_dir).await;
                    if tokio::fs::write(&p, &jpg).await.is_ok() {
                        cover_path = Some(p.to_string_lossy().into_owned());
                    }
                    cover_jpeg = Some(jpg);
                    if cu.starts_with("https://") {
                        used_cover_url = Some(cu.clone());
                    }
                }
                Err(e) => log::warn!("cover failed for {}: {e}", t.title),
            }
        }
        self.progress(id, 0.88, None, None);

        // loudness
        let lufs = cancellable(cancel, loudness::measure(ctx, file)).await?;
        self.progress(id, 0.93, None, None);

        // tags
        {
            let f = file.to_path_buf();
            let (title, artist, album, aa, genre, isrc) =
                (t.title.clone(), t.artist.clone(), t.album.clone(), t.album_artist.clone(), t.genre.clone(), t.isrc.clone());
            let (year, track_no) = (t.year, t.track_no);
            let cj = if s.embed_cover { cover_jpeg.clone() } else { None };
            let r = tokio::task::spawn_blocking(move || {
                tagging::write_tags(
                    &f,
                    &TagData {
                        title: &title,
                        artist: &artist,
                        album: album.as_deref(),
                        album_artist: aa.as_deref(),
                        genre: genre.as_deref(),
                        year,
                        track_no,
                        isrc: isrc.as_deref(),
                        cover_jpeg: cj.as_deref(),
                    },
                )
            })
            .await
            .map_err(|e| Stop::Error(e.to_string()))?;
            if let Err(e) = r {
                log::warn!("tag writing failed for {}: {e}", t.title);
            }
        }

        // properties
        let fp = file.to_path_buf();
        let props = tokio::task::spawn_blocking(move || tagging::probe(&fp)).await.ok().flatten();

        // move into the library
        let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("opus").to_ascii_lowercase();
        let dest = unique_destination(&s.music_dir, &s.filename_template, t, &ext);
        if let Some(parent) = dest.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(AppError::from)?;
        }
        if tokio::fs::rename(file, &dest).await.is_err() {
            tokio::fs::copy(file, &dest).await.map_err(AppError::from)?;
            let _ = tokio::fs::remove_file(file).await;
        }
        let size = tokio::fs::metadata(&dest).await.map(|m| m.len()).unwrap_or(0);

        let source = if t.origin == "spotify" {
            "spotify"
        } else if url.contains("soundcloud.com") {
            "soundcloud"
        } else {
            "youtube"
        };
        let (dur, br) = props.unwrap_or((t.duration_ms.unwrap_or(0), None));
        let nt = NewTrack {
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            album_artist: t.album_artist.clone(),
            genre: t.genre.clone(),
            year: t.year,
            track_no: t.track_no,
            duration_ms: dur,
            path: dest.to_string_lossy().into_owned(),
            cover_path,
            cover_url: used_cover_url,
            source: Some(source.into()),
            source_url: Some(url.to_string()),
            isrc: t.isrc.clone(),
            loudness_lufs: lufs,
            file_size: size,
            format: ext,
            bitrate_kbps: br,
        };
        let track_id = crate::library::tracks::insert(&ctx.db, &nt)?;

        // lyrics (best effort; needs the library row for caching)
        if s.embed_lyrics {
            if let Ok(lib_track) = crate::library::tracks::get(&ctx.db, track_id) {
                let fetched = tokio::time::timeout(Duration::from_secs(15), crate::library::lyrics::get_or_fetch(&ctx.db, &lib_track, false)).await;
                if let Ok(Ok(Some(l))) = fetched {
                    let text = if l.instrumental {
                        None
                    } else if let Some(p) = l.plain.filter(|p| !p.trim().is_empty()) {
                        Some(p)
                    } else {
                        l.synced.map(|v| v.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join("\n")).filter(|p| !p.trim().is_empty())
                    };
                    if let Some(text) = text {
                        let d = dest.clone();
                        let r = tokio::task::spawn_blocking(move || tagging::write_lyrics(&d, &text)).await;
                        match r {
                            Ok(Err(e)) => log::warn!("lyrics embedding failed: {e}"),
                            Err(e) => log::warn!("lyrics embedding failed: {e}"),
                            Ok(Ok(())) => {}
                        }
                    }
                }
            }
        }
        Ok(track_id)
    }
}

fn manual_candidate(url: &str, why: &str) -> MatchCandidate {
    MatchCandidate {
        url: url.to_string(),
        title: String::new(),
        channel: String::new(),
        duration_ms: None,
        thumbnail_url: None,
        score: 1.0,
        reasons: vec![why.to_string()],
    }
}

async fn cancelled(rx: &mut watch::Receiver<bool>) {
    let _ = rx.wait_for(|v| *v).await;
}

async fn cancellable<T>(rx: &mut watch::Receiver<bool>, fut: impl std::future::Future<Output = T>) -> Result<T, Stop> {
    if *rx.borrow() {
        return Err(Stop::Cancelled);
    }
    tokio::select! {
        r = fut => Ok(r),
        _ = cancelled(rx) => Err(Stop::Cancelled),
    }
}

fn find_audio_file(dir: &Path) -> Option<PathBuf> {
    const EXTS: [&str; 9] = ["opus", "m4a", "mp3", "flac", "ogg", "aac", "wav", "webm", "mp4"];
    let mut best: Option<(u64, PathBuf)> = None;
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        if EXTS.contains(&ext.as_str()) {
            let len = e.metadata().map(|m| m.len()).unwrap_or(0);
            if best.as_ref().map(|(l, _)| len > *l).unwrap_or(true) {
                best = Some((len, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Apply the filename template ({artist} {title} {album} {year} {track}); "/" in the template makes sub-folders.
pub fn render_template(template: &str, t: &ResolvedTrack) -> Vec<String> {
    let tmpl = if template.trim().is_empty() { "{artist} - {title}" } else { template };
    let mut parts = Vec::new();
    for comp in tmpl.replace('\\', "/").split('/') {
        let mut s = comp.to_string();
        let track = t.track_no.map(|n| format!("{n:02}")).unwrap_or_default();
        for (k, v) in [
            ("{artist}", t.artist.as_str()),
            ("{title}", t.title.as_str()),
            ("{album}", t.album.as_deref().unwrap_or("")),
            ("{year}", &t.year.map(|y| y.to_string()).unwrap_or_default()),
            ("{track}", track.as_str()),
        ] {
            s = s.replace(k, &sanitize_filename_part(v));
        }
        // tidy separators left behind by empty placeholders
        let s = s.replace("()", "").replace("[]", "").replace(" - - ", " - ");
        let s = s.trim_matches(|c: char| c == '-' || c == ' ' || c == '.' || c == '_').to_string();
        let s = sanitize_filename(&s);
        if !s.is_empty() {
            parts.push(s);
        }
    }
    if parts.is_empty() {
        parts.push(sanitize_filename(&format!("{} - {}", t.artist, t.title)));
    }
    parts
}

fn sanitize_filename_part(s: &str) -> String {
    let c = sanitize_filename(s);
    if c == "track" && s.trim().is_empty() {
        String::new()
    } else {
        c
    }
}

fn unique_destination(music_dir: &str, template: &str, t: &ResolvedTrack, ext: &str) -> PathBuf {
    let mut dir = PathBuf::from(music_dir);
    let parts = render_template(template, t);
    let (last, folders) = parts.split_last().expect("at least one part");
    for f in folders {
        dir.push(f);
    }
    let mut candidate = dir.join(format!("{last}.{ext}"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{last} ({n}).{ext}"));
        n += 1;
    }
    candidate
}


/// Finished jobs kept in memory and in `download_jobs` (newest win); older ones are pruned.
const KEEP_FINISHED: usize = 300;

fn is_finished(s: DownloadStatus) -> bool {
    matches!(s, DownloadStatus::Done | DownloadStatus::Failed | DownloadStatus::Cancelled | DownloadStatus::Skipped)
}

/// Ids of the oldest finished jobs beyond `keep`. Input: (id, created_at, finished).
fn prune_ids(mut jobs: Vec<(String, i64, bool)>, keep: usize) -> Vec<String> {
    jobs.retain(|j| j.2);
    if jobs.len() <= keep {
        return vec![];
    }
    jobs.sort_by_key(|j| j.1);
    let extra = jobs.len() - keep;
    jobs.into_iter().take(extra).map(|j| j.0).collect()
}

/// Unix: start the child as the leader of a new process group, so `kill_tree` can stop the
/// ffmpeg processes yt-dlp spawns. Windows: nothing to do (`taskkill /T` follows the tree).
fn own_process_group(_cmd: &mut tokio::process::Command) {
    #[cfg(unix)]
    _cmd.process_group(0);
}

/// Kill yt-dlp and the ffmpeg children it spawned (a plain kill leaves them running).
/// The child must have been started with `own_process_group`.
async fn kill_tree(child: &mut tokio::process::Child) {
    #[cfg(windows)]
    if let Some(pid) = child.id() {
        let mut c = tokio::process::Command::new("taskkill");
        c.args(["/PID", &pid.to_string(), "/T", "/F"]).creation_flags(tools::CREATE_NO_WINDOW);
        let _ = c.output().await;
    }
    #[cfg(unix)]
    if let Some(pid) = child.id().and_then(|p| i32::try_from(p).ok()).filter(|p| *p > 1) {
        // The child is still unreaped (we hold it), so its pid, which is also the group id,
        // cannot have been reused. A negative pid signals the whole group.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    let _ = child.kill().await;
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Stopping a download must also stop what yt-dlp started (ffmpeg), not just yt-dlp.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn kill_tree_stops_grandchildren() {
        let mut cmd = tokio::process::Command::new("sh");
        // The grandchild ignores SIGTERM/SIGINT like a busy ffmpeg might; only SIGKILL works.
        cmd.args(["-c", "sh -c 'trap \"\" TERM INT; exec sleep 30' & echo $!; wait"]).stdout(Stdio::piped()).kill_on_drop(true);
        own_process_group(&mut cmd);
        let mut child = cmd.spawn().unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let grandchild: i32 = lines.next_line().await.unwrap().unwrap().trim().parse().unwrap();
        let alive = |pid: i32| {
            // gone, or a zombie waiting for init to reap it
            std::fs::read_to_string(format!("/proc/{pid}/stat"))
                .map(|s| s.rsplit(')').next().map(|r| r.trim_start().starts_with('Z')) != Some(true))
                .unwrap_or(false)
        };
        assert!(alive(grandchild));
        kill_tree(&mut child).await;
        let t = Instant::now();
        while alive(grandchild) && t.elapsed() < Duration::from_secs(5) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(!alive(grandchild), "grandchild {grandchild} survived kill_tree");
    }

    #[test]
    fn prune_keeps_newest_finished_and_all_active() {
        let jobs = vec![("a".into(), 1, true), ("b".into(), 2, true), ("c".into(), 3, true), ("d".into(), 0, false)];
        assert_eq!(prune_ids(jobs.clone(), 2), vec!["a".to_string()]);
        assert!(prune_ids(jobs, 3).is_empty());
    }

    #[test]
    fn template_rendering() {
        let t = ResolvedTrack { title: "Who Made Who?".into(), artist: "AC/DC".into(), album: Some("Who Made Who".into()), year: Some(1986), track_no: Some(3), ..Default::default() };
        assert_eq!(render_template("{artist} - {title}", &t), vec!["AC_DC - Who Made Who"]);
        assert_eq!(render_template("{artist}/{album}/{track} {title}", &t), vec!["AC_DC", "Who Made Who", "03 Who Made Who"]);
        let t2 = ResolvedTrack { title: "X".into(), artist: "Y".into(), ..Default::default() };
        assert_eq!(render_template("{artist} - {title} ({year})", &t2), vec!["Y - X"]);
    }

    #[test]
    fn hostile_names_cannot_escape_or_hit_devices() {
        let evil = ResolvedTrack { title: r"..\..\evil".into(), artist: r"C:\Windows/../..".into(), album: Some("NUL".into()), ..Default::default() };
        for tmpl in ["{artist}/{album}/{title}", "../../{title}", "C:/x/{title}", "{artist} - {title}", "..", ""] {
            for part in render_template(tmpl, &evil) {
                assert!(!part.contains(['/', '\\', ':']), "{part}");
                assert!(part != ".." && part != "." && !part.ends_with('.') && !part.ends_with(' '), "{part}");
                assert!(part.chars().count() <= 120);
            }
        }
        let dest = unique_destination(r"C:\Music", "../../{title}", &evil, "opus");
        assert!(dest.starts_with(r"C:\Music"), "{dest:?}");
        for n in ["NUL", "con", "COM1", "lpt9", "nul.x", "Aux ."] {
            let s = sanitize_filename(n);
            assert!(s.starts_with('_'), "{n} -> {s}");
        }
        let long = "a".repeat(500) + ".";
        assert_eq!(sanitize_filename(&long).len(), 120);
    }
}
