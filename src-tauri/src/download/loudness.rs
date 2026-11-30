//! Integrated loudness (EBU R128) via ffmpeg's ebur128 filter.
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::tools::{command, ffmpeg_path};
use super::Ctx;

static INTEGRATED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"I:\s+(-?\d+(?:\.\d+)?)\s+LUFS").unwrap());

pub fn parse(stderr: &str) -> Option<f32> {
    INTEGRATED.captures_iter(stderr).last().and_then(|c| c.get(1)?.as_str().parse().ok())
}

/// Returns None if ffmpeg fails or the file is silent (-inf).
pub async fn measure(ctx: &Ctx, file: &Path) -> Option<f32> {
    let mut cmd = command(&ffmpeg_path(&ctx.paths));
    cmd.args(["-hide_banner", "-nostats", "-i"])
        .arg(file)
        .args(["-af", "ebur128=framelog=quiet", "-f", "null", "-"]);
    let out = tokio::time::timeout(std::time::Duration::from_secs(180), cmd.output()).await.ok()?.ok()?;
    parse(&String::from_utf8_lossy(&out.stderr)).filter(|l| l.is_finite() && *l > -70.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_summary() {
        let s = "[Parsed_ebur128_0 @ 000] Summary:\n\n  Integrated loudness:\n    I:         -7.4 LUFS\n    Threshold: -17.5 LUFS\n\n  Loudness range:\n    LRA:         4.2 LU\n";
        assert_eq!(super::parse(s), Some(-7.4));
    }
}
