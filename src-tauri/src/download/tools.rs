//! yt-dlp / ffmpeg bootstrap.
use std::io::Write;
use std::path::{Path, PathBuf};

use futures_util::StreamExt;

use super::Ctx;
use crate::error::{AppError, AppResult};
use crate::models::{ToolsProgress, ToolsStatus};
use crate::state::Paths;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// File names of the tools, in `tools_dir` and (on Linux) on `PATH`.
#[cfg(windows)]
mod names {
    pub const YTDLP: &str = "yt-dlp.exe";
    pub const FFMPEG: &str = "ffmpeg.exe";
    pub const FFPROBE: &str = "ffprobe.exe";
}
#[cfg(not(windows))]
mod names {
    pub const YTDLP: &str = "yt-dlp";
    pub const FFMPEG: &str = "ffmpeg";
    pub const FFPROBE: &str = "ffprobe";
}
pub use names::{FFMPEG as FFMPEG_EXE, FFPROBE as FFPROBE_EXE, YTDLP as YTDLP_EXE};

const YTDLP_RELEASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";
/// The yt-dlp build published for this platform (file name in the release and in SHA2-256SUMS).
#[cfg(windows)]
const YTDLP_ASSET: Option<&str> = Some("yt-dlp.exe");
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const YTDLP_ASSET: Option<&str> = Some("yt-dlp_linux");
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const YTDLP_ASSET: Option<&str> = Some("yt-dlp_linux_aarch64");
#[cfg(not(any(windows, all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))))]
const YTDLP_ASSET: Option<&str> = None;

/// (archive url, checksum url). Checksums are published next to the artifacts (same release).
#[cfg(windows)]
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
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const FFMPEG_URLS: &[(&str, &str)] = &[(
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz",
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/checksums.sha256",
)];
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const FFMPEG_URLS: &[(&str, &str)] = &[(
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linuxarm64-gpl.tar.xz",
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/checksums.sha256",
)];
#[cfg(not(any(windows, all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))))]
const FFMPEG_URLS: &[(&str, &str)] = &[];
/// Where the downloaded ffmpeg archive is kept until it is extracted.
#[cfg(windows)]
const FFMPEG_ARCHIVE_PART: &str = "ffmpeg.zip.part";
#[cfg(not(windows))]
const FFMPEG_ARCHIVE_PART: &str = "ffmpeg.tar.xz.part";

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
    ytdlp_in(&p.tools_dir)
}
pub fn ffmpeg_path(p: &Paths) -> PathBuf {
    tool_in(&p.tools_dir, FFMPEG_EXE)
}
pub fn ffprobe_path(p: &Paths) -> PathBuf {
    tool_in(&p.tools_dir, FFPROBE_EXE)
}

/// The folder for yt-dlp's `--ffmpeg-location`: where the ffmpeg we use lives (`tools_dir` on
/// Windows; on Linux possibly a `PATH` folder such as /usr/bin).
pub fn ffmpeg_dir(p: &Paths) -> PathBuf {
    ffmpeg_path(p).parent().map(Path::to_path_buf).unwrap_or_else(|| p.tools_dir.clone())
}

/// The yt-dlp to run: the app's own copy in `tools_dir` when it exists (it can update itself,
/// and YouTube breaks old versions quickly). Linux only: else the one on `PATH`. Else the own
/// path, which may not exist yet. Windows: always `<tools_dir>/yt-dlp.exe`.
pub fn ytdlp_in(tools_dir: &Path) -> PathBuf {
    ytdlp_with_path_var(tools_dir, host_path_var().as_deref())
}

fn ytdlp_with_path_var(tools_dir: &Path, _path_var: Option<&std::ffi::OsStr>) -> PathBuf {
    let own = tools_dir.join(YTDLP_EXE);
    #[cfg(not(windows))]
    if !own.is_file() {
        if let Some(system) = find_in_path_var(_path_var, YTDLP_EXE) {
            return system;
        }
    }
    own
}

/// ffmpeg / ffprobe to run. Windows: always `<tools_dir>/<name>`. Linux: the copy on `PATH`
/// when there is one (distro packages), else `<tools_dir>/<name>` (which may not exist yet).
pub fn tool_in(tools_dir: &Path, name: &str) -> PathBuf {
    #[cfg(not(windows))]
    if let Some(p) = find_in_path_var(host_path_var().as_deref(), name) {
        return p;
    }
    tools_dir.join(name)
}

/// The first executable regular file called `name` in a `PATH`-style list. Relative entries
/// (such as `.`) are ignored, so the working directory never decides which binary runs.
#[cfg(not(windows))]
fn find_in_path_var(path_var: Option<&std::ffi::OsStr>, name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(path_var?)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(name))
        .find(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// Downloaded binaries need the executable bit on Unix.
fn make_executable(_p: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(_p, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// A tokio command with the console window hidden (Windows) and the host environment (Linux
/// AppImage, see `host_env`).
pub fn command(exe: &Path) -> tokio::process::Command {
    let mut c = tokio::process::Command::new(exe);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    for (k, v) in host_env() {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    c.kill_on_drop(true);
    c
}

/// Environment changes for the programs Foxtrot starts (yt-dlp, ffmpeg, ffprobe).
///
/// Linux AppImage: its launcher points PYTHONHOME, PYTHONPATH, LD_LIBRARY_PATH, PATH, GST_*,
/// GTK_* and others into the AppImage's mount ($APPDIR), which only Foxtrot itself (and its
/// WebKit helper processes) should see. A system yt-dlp is a Python script that dies with those
/// ("Fatal Python error ... <no Python frame>"), and bundled libraries can break ffmpeg. So for
/// child processes every entry under $APPDIR is dropped. Empty everywhere else (Windows, a .deb
/// install, `tauri dev`), so nothing changes there.
pub fn host_env() -> &'static [(std::ffi::OsString, Option<std::ffi::OsString>)] {
    static FIXES: std::sync::OnceLock<Vec<(std::ffi::OsString, Option<std::ffi::OsString>)>> = std::sync::OnceLock::new();
    FIXES.get_or_init(|| {
        #[cfg(target_os = "linux")]
        if std::env::var_os("APPIMAGE").is_some() {
            if let Some(appdir) = std::env::var_os("APPDIR").filter(|d| !d.is_empty()) {
                return env_without_appdir(std::env::vars_os(), Path::new(&appdir));
            }
        }
        Vec::new()
    })
}

/// `PATH` as a child process sees it (without AppImage entries).
fn host_path_var() -> Option<std::ffi::OsString> {
    match host_env().iter().find(|(k, _)| k == "PATH") {
        Some((_, v)) => v.clone(),
        None => std::env::var_os("PATH"),
    }
}

/// For each variable with entries under `appdir` (single paths or `:`-separated lists): the
/// value without them, or None (unset) when nothing is left. Other variables are untouched.
#[cfg(target_os = "linux")]
fn env_without_appdir(
    vars: impl Iterator<Item = (std::ffi::OsString, std::ffi::OsString)>,
    appdir: &Path,
) -> Vec<(std::ffi::OsString, Option<std::ffi::OsString>)> {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let mut out = Vec::new();
    for (k, v) in vars {
        let parts: Vec<&[u8]> = v.as_bytes().split(|b| *b == b':').collect();
        let inside = |p: &&[u8]| Path::new(std::ffi::OsStr::from_bytes(p)).starts_with(appdir);
        if !parts.iter().any(inside) {
            continue;
        }
        let kept: Vec<&[u8]> = parts.into_iter().filter(|p| !p.is_empty() && !inside(p)).collect();
        let value = (!kept.is_empty()).then(|| std::ffi::OsString::from_vec(kept.join(&b':')));
        out.push((k, value));
    }
    out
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

/// Install or update the app's own yt-dlp. Never touches a system yt-dlp (Linux): when only that
/// one exists, this downloads the own copy, which is then preferred (see `ytdlp_in`).
async fn install_ytdlp(ctx: &Ctx) -> AppResult<()> {
    let exe = ctx.paths.tools_dir.join(YTDLP_EXE);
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
    let Some(asset) = YTDLP_ASSET else {
        return Err(AppError::Other("No yt-dlp build for this system. Install yt-dlp with your package manager.".into()));
    };
    let tmp = ctx.paths.tools_dir.join(format!("{YTDLP_EXE}.part"));
    let expected = expected_sum(ctx, YTDLP_SUMS_URL, asset).await?;
    let url = format!("{YTDLP_RELEASE}/{asset}");
    let actual = download_file(ctx, &url, &tmp, "yt-dlp", "Downloading yt-dlp").await?;
    verify(&actual, &expected, &tmp, "yt-dlp")?;
    make_executable(&tmp)?;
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
    let zip_path = ctx.paths.tools_dir.join(FFMPEG_ARCHIVE_PART);
    let mut last_err = AppError::Other("No ffmpeg build for this system. Install ffmpeg with your package manager.".into());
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
    let res = tokio::task::spawn_blocking(move || extract_ffmpeg(&zp, &dir))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?;
    let _ = std::fs::remove_file(&zip_path);
    res?;
    progress(ctx, "ffmpeg", 1.0, "ffmpeg installed");
    Ok(())
}

/// For an archive entry path, the tool file it should be extracted as (`ffmpeg` / `ffprobe`
/// in a `bin/` folder), or None.
fn ffmpeg_entry_target(entry_path: &str) -> Option<String> {
    let name = entry_path.replace('\\', "/");
    let file = name.rsplit('/').next().unwrap_or("");
    #[cfg(windows)]
    let file = file.to_ascii_lowercase();
    ((file == FFMPEG_EXE || file == FFPROBE_EXE) && name.contains("/bin/")).then(|| file.to_string())
}

/// Write one extracted tool into `dir` (via a `.part` file, so a half-written binary is never
/// picked up) and make it executable.
fn write_tool(dir: &Path, file: &str, src: &mut dyn std::io::Read) -> AppResult<()> {
    let tmp = dir.join(format!("{file}.part"));
    let mut out = std::fs::File::create(&tmp)?;
    std::io::copy(src, &mut out)?;
    drop(out);
    make_executable(&tmp)?;
    let _ = std::fs::remove_file(dir.join(file));
    std::fs::rename(&tmp, dir.join(file))?;
    Ok(())
}

fn missing_tools_err() -> AppError {
    AppError::Other(format!("ffmpeg archive did not contain {FFMPEG_EXE} and {FFPROBE_EXE}"))
}

/// Windows builds are zip files.
#[cfg(windows)]
fn extract_ffmpeg(archive: &Path, dir: &Path) -> AppResult<()> {
    let f = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| AppError::Other(format!("zip: {e}")))?;
    let mut found = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| AppError::Other(format!("zip: {e}")))?;
        let Some(file) = entry.name().ok().and_then(|n| ffmpeg_entry_target(&n)) else { continue };
        write_tool(dir, &file, &mut entry)?;
        found += 1;
    }
    if found < 2 {
        return Err(missing_tools_err());
    }
    Ok(())
}

/// Linux builds are `.tar.xz` files. Only regular files are taken, and they are written under
/// fixed names, so entry paths and links in the archive never decide where anything goes.
#[cfg(target_os = "linux")]
fn extract_ffmpeg(archive: &Path, dir: &Path) -> AppResult<()> {
    let f = std::io::BufReader::new(std::fs::File::open(archive)?);
    extract_ffmpeg_tar(lzma_rust2::XzReader::new(f, true), dir)
}
#[cfg(not(any(windows, target_os = "linux")))]
fn extract_ffmpeg(_archive: &Path, _dir: &Path) -> AppResult<()> {
    Err(missing_tools_err())
}

#[cfg(target_os = "linux")]
fn extract_ffmpeg_tar(reader: impl std::io::Read, dir: &Path) -> AppResult<()> {
    let mut tar = tar::Archive::new(reader);
    let mut found = std::collections::HashSet::new();
    for entry in tar.entries().map_err(|e| AppError::Other(format!("tar: {e}")))? {
        let mut entry = entry.map_err(|e| AppError::Other(format!("tar: {e}")))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let Some(file) = ffmpeg_entry_target(&path) else { continue };
        write_tool(dir, &file, &mut entry)?;
        found.insert(file);
    }
    if found.len() < 2 {
        return Err(missing_tools_err());
    }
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
        // Linux asset names in the real yt-dlp listing must not match each other's prefixes.
        let t = format!("{H}  yt-dlp_linux_aarch64\n{H2}  yt-dlp_linux\n");
        assert_eq!(find_sum(&t, "yt-dlp_linux").as_deref(), Some(H2));
    }

    #[test]
    fn ffmpeg_entries() {
        use super::ffmpeg_entry_target as t;
        #[cfg(windows)]
        {
            assert_eq!(t("ffmpeg-master-latest-win64-gpl/bin/ffmpeg.exe").as_deref(), Some("ffmpeg.exe"));
            assert_eq!(t("ffmpeg-7.1-essentials_build\\bin\\FFPROBE.EXE").as_deref(), Some("ffprobe.exe"));
        }
        #[cfg(not(windows))]
        {
            assert_eq!(t("ffmpeg-master-latest-linux64-gpl/bin/ffmpeg").as_deref(), Some("ffmpeg"));
            assert_eq!(t("./ffmpeg-master-latest-linux64-gpl/bin/ffprobe").as_deref(), Some("ffprobe"));
            assert_eq!(t("ffmpeg-master-latest-linux64-gpl/bin/ffmpeg.exe"), None);
        }
        assert_eq!(t("ffmpeg-master-latest-linux64-gpl/bin/ffplay"), None);
        assert_eq!(t("ffmpeg-master-latest-linux64-gpl/doc/ffmpeg"), None);
        assert_eq!(t("ffmpeg"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn appimage_env_is_not_passed_on() {
        use std::ffi::OsString;
        let dir = "/tmp/.mount_FoxtroABC";
        let vars = [
            ("PYTHONHOME", "/tmp/.mount_FoxtroABC/usr/"),
            ("PYTHONPATH", "/tmp/.mount_FoxtroABC/usr/share/pyshared/:"),
            ("PATH", "/tmp/.mount_FoxtroABC/usr/bin/:/tmp/.mount_FoxtroABC/bin/:/home/u/.local/bin:/usr/bin"),
            ("LD_LIBRARY_PATH", "/tmp/.mount_FoxtroABC/usr/lib/:/opt/mine/lib"),
            ("GST_PLUGIN_SYSTEM_PATH_1_0", "/tmp/.mount_FoxtroABC//usr/lib/gstreamer-1.0:"),
            ("APPDIR", "/tmp/.mount_FoxtroABC"),
            ("GTK_THEME", "Adwaita:dark"),
            ("HOME", "/home/u"),
            ("APPIMAGE", "/home/u/Applications/Foxtrot.AppImage"),
            // a different mount that merely shares the prefix is not ours
            ("OTHER", "/tmp/.mount_FoxtroABCD/x"),
        ];
        let it = vars.iter().map(|(k, v)| (OsString::from(k), OsString::from(v)));
        let mut got = super::env_without_appdir(it, std::path::Path::new(dir));
        got.sort();
        let s = |v: &str| Some(OsString::from(v));
        let mut want = vec![
            (OsString::from("APPDIR"), None),
            (OsString::from("GST_PLUGIN_SYSTEM_PATH_1_0"), None),
            (OsString::from("LD_LIBRARY_PATH"), s("/opt/mine/lib")),
            (OsString::from("PATH"), s("/home/u/.local/bin:/usr/bin")),
            (OsString::from("PYTHONHOME"), None),
            (OsString::from("PYTHONPATH"), None),
        ];
        want.sort();
        assert_eq!(got, want);
    }

    /// yt-dlp: own copy first, the system one only as a fallback.
    #[cfg(not(windows))]
    #[test]
    fn ytdlp_prefers_own_copy() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("foxtrot-ytdlp-{}", uuid::Uuid::new_v4().simple()));
        let (tools, bin) = (base.join("tools"), base.join("bin"));
        std::fs::create_dir_all(&tools).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("yt-dlp"), b"x").unwrap();
        std::fs::set_permissions(bin.join("yt-dlp"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let var = std::env::join_paths([&bin]).unwrap();
        let only_system = super::ytdlp_with_path_var(&tools, Some(&var));
        let neither = super::ytdlp_with_path_var(&tools, None);
        std::fs::write(tools.join("yt-dlp"), b"x").unwrap();
        let both = super::ytdlp_with_path_var(&tools, Some(&var));
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(only_system, bin.join("yt-dlp"));
        assert_eq!(neither, tools.join("yt-dlp"));
        assert_eq!(both, tools.join("yt-dlp"));
    }

    #[cfg(not(windows))]
    #[test]
    fn path_lookup_prefers_first_executable() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("foxtrot-path-{}", uuid::Uuid::new_v4().simple()));
        let (a, b, c) = (base.join("a"), base.join("b"), base.join("c"));
        for d in [&a, &b, &c] {
            std::fs::create_dir_all(d).unwrap();
        }
        // a: not executable, b: a folder with the tool's name, c: the real one
        std::fs::write(a.join("yt-dlp"), b"x").unwrap();
        std::fs::set_permissions(a.join("yt-dlp"), std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::create_dir_all(b.join("yt-dlp")).unwrap();
        std::fs::write(c.join("yt-dlp"), b"x").unwrap();
        std::fs::set_permissions(c.join("yt-dlp"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let var = std::env::join_paths([&a, &b, std::path::Path::new("relative"), &c]).unwrap();
        let found = super::find_in_path_var(Some(&var), "yt-dlp");
        let missing = super::find_in_path_var(Some(&var), "ffprobe");
        let none = super::find_in_path_var(None, "yt-dlp");
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(found, Some(c.join("yt-dlp")));
        assert_eq!(missing, None);
        assert_eq!(none, None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn extracts_ffmpeg_from_tar() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("foxtrot-tar-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let add = |b: &mut tar::Builder<Vec<u8>>, path: &str, data: &[u8], kind: tar::EntryType| {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(kind);
            h.set_size(if kind.is_file() { data.len() as u64 } else { 0 });
            h.set_mode(0o644);
            if !kind.is_file() {
                h.set_link_name("/etc/passwd").unwrap();
            }
            h.set_cksum();
            b.append_data(&mut h, path, if kind.is_file() { data } else { &[][..] }).unwrap();
        };
        let mut b = tar::Builder::new(Vec::new());
        add(&mut b, "ff/bin/ffplay", b"play", tar::EntryType::Regular);
        add(&mut b, "ff/bin/ffmpeg", b"evil", tar::EntryType::Symlink);
        add(&mut b, "ff/bin/ffmpeg", b"mpeg", tar::EntryType::Regular);
        add(&mut b, "ff/bin/ffprobe", b"probe", tar::EntryType::Regular);
        let bytes = b.into_inner().unwrap();
        let res = super::extract_ffmpeg_tar(&bytes[..], &dir);
        let read = |n: &str| std::fs::read(dir.join(n)).ok();
        let (ffmpeg, ffprobe) = (read("ffmpeg"), read("ffprobe"));
        let mode = std::fs::metadata(dir.join("ffmpeg")).map(|m| m.permissions().mode() & 0o777).ok();
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();

        // an archive without ffprobe is rejected
        let mut b = tar::Builder::new(Vec::new());
        add(&mut b, "ff/bin/ffmpeg", b"mpeg", tar::EntryType::Regular);
        let only_ffmpeg = super::extract_ffmpeg_tar(&b.into_inner().unwrap()[..], &dir);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(res.is_ok(), "{res:?}");
        assert_eq!(ffmpeg.as_deref(), Some(&b"mpeg"[..]));
        assert_eq!(ffprobe.as_deref(), Some(&b"probe"[..]));
        assert_eq!(mode, Some(0o755));
        assert_eq!(names.len(), 2, "only ffmpeg and ffprobe are written: {names:?}");
        assert!(only_ffmpeg.is_err());
    }
}
