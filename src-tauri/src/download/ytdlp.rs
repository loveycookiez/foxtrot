//! Thin yt-dlp wrapper: JSON metadata/search + entry parsing.
use std::time::Duration;

use serde_json::Value;

use super::tools::{command, ytdlp_path};
use super::Ctx;
use crate::error::{AppError, AppResult};

/// Run yt-dlp with `args` and parse stdout as a single JSON document.
pub async fn run_json(ctx: &Ctx, args: &[&str], timeout_s: u64) -> AppResult<Value> {
    let exe = ytdlp_path(&ctx.paths);
    if !exe.exists() {
        return Err(AppError::Other("yt-dlp is not installed".into()));
    }
    let mut cmd = command(&exe);
    cmd.arg("--no-warnings")
        .arg("--ignore-config")
        .arg("--socket-timeout")
        .arg("20")
        .arg("--ffmpeg-location")
        .arg(&ctx.paths.tools_dir)
        .args(args);
    let out = tokio::time::timeout(Duration::from_secs(timeout_s), cmd.output())
        .await
        .map_err(|_| AppError::Other("yt-dlp timed out".into()))??;
    if out.stdout.is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err
            .lines()
            .rev()
            .find(|l| l.contains("ERROR"))
            .unwrap_or(err.lines().last().unwrap_or(""));
        return Err(AppError::Other(format!("yt-dlp failed: {}", line.trim())));
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// A (flat) entry from yt-dlp.
#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel: String,
    pub duration_ms: Option<u64>,
    pub thumbnail: Option<String>,
    pub view_count: Option<u64>,
}

pub fn jstr(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty())
}

pub fn parse_entry(e: &Value) -> Option<Entry> {
    let title = jstr(e, "title")?;
    let id = jstr(e, "id").unwrap_or_default();
    let mut url = jstr(e, "webpage_url").or_else(|| jstr(e, "url")).unwrap_or_default();
    if !url.starts_with("http") {
        if !id.is_empty() {
            url = format!("https://www.youtube.com/watch?v={id}");
        } else {
            return None;
        }
    }
    let channel = jstr(e, "channel")
        .or_else(|| jstr(e, "uploader"))
        .or_else(|| {
            e.get("artists")
                .and_then(|a| a.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "))
                .filter(|x| !x.is_empty())
        })
        .unwrap_or_default();
    let duration_ms = e.get("duration").and_then(|d| d.as_f64()).map(|d| (d * 1000.0) as u64);
    let thumbnail = jstr(e, "thumbnail").or_else(|| {
        e.get("thumbnails")
            .and_then(|t| t.as_array())
            .and_then(|t| t.last())
            .and_then(|t| jstr(t, "url"))
    });
    Some(Entry {
        id,
        url,
        title,
        channel,
        duration_ms,
        thumbnail,
        view_count: e.get("view_count").and_then(|v| v.as_u64()),
    })
}

pub fn parse_entries(v: &Value) -> Vec<Entry> {
    v.get("entries")
        .and_then(|e| e.as_array())
        .map(|a| a.iter().filter_map(parse_entry).collect())
        .unwrap_or_default()
}

/// Flat search or playlist listing for any yt-dlp "URL" (incl. ytsearchN:, scsearchN:).
pub async fn flat(ctx: &Ctx, target: &str, timeout_s: u64) -> AppResult<Value> {
    run_json(ctx, &["-J", "--flat-playlist", "--", target], timeout_s).await
}

pub fn ytm_search_url(query: &str) -> String {
    let q: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    format!("https://music.youtube.com/search?q={q}#songs")
}
