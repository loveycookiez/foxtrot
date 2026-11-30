//! SoundCloud: metadata through yt-dlp; audio is downloaded straight from SoundCloud.
use super::Ctx;
use crate::error::AppResult;
use crate::models::ResolvedInput;

fn upgrade_cover(u: &str) -> String {
    // ...-large.jpg / -original.jpg / -t500x500.jpg -> -t500x500.jpg (largest commonly available)
    for s in ["-large.", "-crop.", "-t300x300.", "-badge."] {
        if u.contains(s) {
            return u.replace(s, "-t500x500.");
        }
    }
    u.to_string()
}

pub async fn resolve(ctx: &Ctx, input: &str) -> AppResult<ResolvedInput> {
    let mut r = super::youtube::resolve(ctx, input, "soundcloud").await?;
    r.cover_url = r.cover_url.map(|c| upgrade_cover(&c));
    for i in &mut r.items {
        i.cover_url = i.cover_url.take().map(|c| upgrade_cover(&c));
    }
    Ok(r)
}
