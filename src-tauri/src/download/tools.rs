//! yt-dlp / ffmpeg bootstrap.
use std::io::Write;
use std::path::{Path, PathBuf};

use futures_util::StreamExt;

use super::Ctx;
use crate::error::{AppError, AppResult};
use crate::models::{ToolsProgress, ToolsStatus};
use crate::state::Paths;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
/// (archive url, checksum url). Checksums are published next to the artifacts (same release).
const FFMPEG_URLS: &[(&str, &str)] = &[
    (
        "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
        "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/checksums.sha256",
    ),
    (
        "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
        "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip.sha256",
    ),
];
const YTDLP_SUMS_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS";

/// Find the SHA-256 for `file` in a `sha256sum`-style listing (`<hex>  name` / `<hex> *name`)
/// or a bare single-hash file.
fn find_sum(text: &str, file: &str) -> Option<String> {
    let is_hex = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let (Some(h), name) = (it.next(), it.next()) else { continue };
        if !is_hex(h) {
            continue;
        }
        match name {
            Some(n) if n.trim_start_matches('*') == file => return Some(h.to_ascii_lowercase()),
            None => return Some(h.to_ascii_lowercase()),
            _ => {}
        }
    }
    None
}

async fn expected_sum(ctx: &Ctx, sums_url: &str, file: &str) -> AppResult<String> {
    let resp = ctx.http.get(sums_url).send().await?.error_for_status()?;
    let body = super::read_limited(resp, 1024 * 1024).await?;
    find_sum(&String::from_utf8_lossy(&body), file)
        .ok_or_else(|| AppError::Other(format!("no published checksum for {file}")))
}

fn verify(actual: &str, expected: &str, dest: &Path, label: &str) -> AppResult<()> {
    if actual.eq_ignore_ascii_case(expected) {
        return Ok(());
    }
    let _ = std::fs::remove_file(dest);
    Err(AppError::Other(format!("{label}: checksum mismatch, download discarded")))
}

pub fn ytdlp_path(p: &Paths) -> PathBuf {
    p.tools_dir.join("yt-dlp.exe")
}
pub fn ffmpeg_path(p: &Paths) -> PathBuf {
    p.tools_dir.join("ffmpeg.exe")
}
pub fn ffprobe_path(p: &Paths) -> PathBuf {
    p.tools_dir.join("ffprobe.exe")
}

/// A tokio command with the console window hidden.
pub fn command(exe: &Path) -> tokio::process::Command {
    let mut c = tokio::process::Command::new(exe);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    c.kill_on_drop(true);
    c
}

pub fn tools_present(p: &Paths) -> bool {
    ytdlp_path(p).exists() && ffmpeg_path(p).exists() && ffprobe_path(p).exists()
}

async fn version_of(exe: &Path, arg: &str) -> Option<String> {
    if !exe.exists() {
        return None;
    }
    let mut cmd = command(exe);
    cmd.arg(arg);
    let out = tokio::time::timeout(std::time::Duration::from_secs(20), cmd.output())
        .await
        .ok()?
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let first = s.lines().next()?.trim().to_string();
    if first.is_empty() {
        return None;
    }
    // "ffmpeg version N-1234-gabc Copyright ..." -> "N-1234-gabc"
    if let Some(rest) = first.strip_prefix("ffmpeg version ") {
        return Some(rest.split_whitespace().next().unwrap_or(rest).to_string());
    }
    Some(first)
}

pub async fn status(p: &Paths, installing: bool) -> ToolsStatus {
    let (yp, fp) = (ytdlp_path(p), ffmpeg_path(p));
    let (y, f) = tokio::join!(version_of(&yp, "--version"), version_of(&fp, "-version"));
    ToolsStatus { yt_dlp_version: y, ffmpeg_version: f, installing }
}

fn progress(ctx: &Ctx, tool: &str, progress: f32, message: impl Into<String>) {
    ctx.emit("tools:progress", ToolsProgress { tool: tool.into(), progress, message: message.into() });
}

/// Stream a URL into `dest`, reporting progress.
async fn download_file(ctx: &Ctx, url: &str, dest: &Path, tool: &str, label: &str) -> AppResult<String> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    let resp = ctx.http_long.get(url).send().await?.error_for_status()?;
    let total = resp.content_length();
    let mut file = std::fs::File::create(dest)?;
    let mut stream = resp.bytes_stream();
    let mut done: u64 = 0;
    let mut last = std::time::Instant::now();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        file.write_all(&chunk)?;
        done += chunk.len() as u64;
        if last.elapsed().as_millis() > 200 {
            last = std::time::Instant::now();
            let frac = total.map(|t| done as f32 / t as f32).unwrap_or(0.0);
            progress(ctx, tool, frac * 0.95, format!("{label}: {:.1} MB", done as f32 / 1_048_576.0));
        }
    }
    file.flush()?;
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

async fn install_ytdlp(ctx: &Ctx) -> AppResult<()> {
    let exe = ytdlp_path(&ctx.paths);
    if exe.exists() {
        progress(ctx, "yt-dlp", 0.1, "Updating yt-dlp");
        let out = command(&exe).arg("-U").output().await;
        if let Ok(o) = &out {
            if o.status.success() {
                progress(ctx, "yt-dlp", 1.0, "yt-dlp is up to date");
                return Ok(());
            }
        }
        // fall through to a fresh download if the self-update failed
    }
    let tmp = ctx.paths.tools_dir.join("yt-dlp.exe.part");
    let expected = expected_sum(ctx, YTDLP_SUMS_URL, "yt-dlp.exe").await?;
    let actual = download_file(ctx, YTDLP_URL, &tmp, "yt-dlp", "Downloading yt-dlp").await?;
    verify(&actual, &expected, &tmp, "yt-dlp")?;
    std::fs::rename(&tmp, &exe).or_else(|_| {
        std::fs::copy(&tmp, &exe).map(|_| ()).and_then(|_| std::fs::remove_file(&tmp))
    })?;
    progress(ctx, "yt-dlp", 1.0, "yt-dlp installed");
    Ok(())
}

async fn install_ffmpeg(ctx: &Ctx) -> AppResult<()> {
    if ffmpeg_path(&ctx.paths).exists() && ffprobe_path(&ctx.paths).exists() {
        progress(ctx, "ffmpeg", 1.0, "ffmpeg already installed");
        return Ok(());
    }
    let zip_path = ctx.paths.tools_dir.join("ffmpeg.zip.part");
    let mut last_err = AppError::Other("no ffmpeg source".into());
    let mut ok = false;
    for (url, sums_url) in FFMPEG_URLS {
        let fname = url.rsplit('/').next().unwrap_or("");
        let res = async {
            let expected = expected_sum(ctx, sums_url, fname).await?;
            let actual = download_file(ctx, url, &zip_path, "ffmpeg", "Downloading ffmpeg").await?;
            verify(&actual, &expected, &zip_path, "ffmpeg")
        }
        .await;
        match res {
            Ok(()) => {
                ok = true;
                break;
            }
            Err(e) => last_err = e,
        }
    }
    if !ok {
        let _ = std::fs::remove_file(&zip_path);
        return Err(last_err);
    }
    progress(ctx, "ffmpeg", 0.96, "Extracting ffmpeg");
    let dir = ctx.paths.tools_dir.clone();
    let zp = zip_path.clone();
    let res = tokio::task::spawn_blocking(move || -> AppResult<()> {
        let f = std::fs::File::open(&zp)?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| AppError::Other(format!("zip: {e}")))?;
        let mut found = 0;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| AppError::Other(format!("zip: {e}")))?;
            let name = match entry.name() {
                Ok(n) => n.replace('\\', "/"),
                Err(_) => continue,
            };
            let file = name.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
            if (file == "ffmpeg.exe" || file == "ffprobe.exe") && name.contains("/bin/") {
                let tmp = dir.join(format!("{file}.part"));
                let mut out = std::fs::File::create(&tmp)?;
                std::io::copy(&mut entry, &mut out)?;
                drop(out);
                let _ = std::fs::remove_file(dir.join(&file));
                std::fs::rename(&tmp, dir.join(&file))?;
                found += 1;
            }
        }
        if found < 2 {
            return Err(AppError::Other("ffmpeg archive did not contain ffmpeg.exe and ffprobe.exe".into()));
        }
        Ok(())
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?;
    let _ = std::fs::remove_file(&zip_path);
    res?;
    progress(ctx, "ffmpeg", 1.0, "ffmpeg installed");
    Ok(())
}

/// Install or update everything.
pub async fn install_all(ctx: &Ctx) -> AppResult<()> {
    std::fs::create_dir_all(&ctx.paths.tools_dir)?;
    install_ytdlp(ctx).await?;
    install_ffmpeg(ctx).await?;
    Ok(())
}

/// Install only what is missing.
pub async fn ensure(ctx: &Ctx) -> AppResult<()> {
    if tools_present(&ctx.paths) {
        return Ok(());
    }
    std::fs::create_dir_all(&ctx.paths.tools_dir)?;
    if !ytdlp_path(&ctx.paths).exists() {
        install_ytdlp(ctx).await?;
    }
    install_ffmpeg(ctx).await
}

#[cfg(test)]
mod tests {
    use super::find_sum;
    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const H2: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

    #[test]
    fn parses_sums() {
        let t = format!("{H}  yt-dlp\n{H2} *yt-dlp.exe\n");
        assert_eq!(find_sum(&t, "yt-dlp.exe").as_deref(), Some(H2));
        assert_eq!(find_sum(&H.to_uppercase(), "x.zip").as_deref(), Some(H));
        assert_eq!(find_sum("nothing here", "x"), None);
        assert_eq!(find_sum(&format!("{H}  other.zip"), "x.zip"), None);
    }
}
