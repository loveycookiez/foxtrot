//! Cover processing + tag writing (lofty) + audio property probing.
use std::path::Path;

use image::imageops::FilterType;
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::{Accessor, ItemKey};
use lofty::tag::Tag;

use crate::error::{AppError, AppResult};

#[derive(Default)]
pub struct TagData<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub album: Option<&'a str>,
    pub album_artist: Option<&'a str>,
    pub genre: Option<&'a str>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub isrc: Option<&'a str>,
    pub cover_jpeg: Option<&'a [u8]>,
}

fn lofty_err<E: std::fmt::Display>(e: E) -> AppError {
    AppError::Other(format!("tagging: {e}"))
}

/// Center-crop to a square, downscale to <= 1000 px, encode JPEG q90.
pub fn process_cover(bytes: &[u8]) -> AppResult<Vec<u8>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| AppError::Other(format!("cover decode: {e}")))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(10_000);
    limits.max_image_height = Some(10_000);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| AppError::Other(format!("cover decode: {e}")))?;
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    if side == 0 {
        return Err(AppError::Other("empty cover".into()));
    }
    let mut sq = img.crop_imm((w - side) / 2, (h - side) / 2, side, side);
    if side > 1000 {
        sq = sq.resize_exact(1000, 1000, FilterType::Lanczos3);
    }
    let rgb = sq.to_rgb8();
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
    rgb.write_with_encoder(enc).map_err(|e| AppError::Other(format!("cover encode: {e}")))?;
    Ok(out)
}

/// Write the metadata (and cover) into the audio file. Blocking.
pub fn write_tags(path: &Path, d: &TagData) -> AppResult<()> {
    let mut tagged = lofty::read_from_path(path).map_err(lofty_err)?;
    if tagged.primary_tag().is_none() {
        let tt = tagged.primary_tag_type();
        tagged.insert_tag(Tag::new(tt));
    }
    let tag = tagged.primary_tag_mut().ok_or_else(|| AppError::Other("no writable tag".into()))?;
    tag.set_title(d.title.to_string());
    tag.set_artist(d.artist.to_string());
    if let Some(a) = d.album {
        tag.set_album(a.to_string());
    }
    if let Some(a) = d.album_artist {
        tag.insert_text(ItemKey::AlbumArtist, a.to_string());
    }
    if let Some(g) = d.genre {
        tag.set_genre(g.to_string());
    }
    if let Some(y) = d.year {
        tag.insert_text(ItemKey::RecordingDate, y.to_string());
    }
    if let Some(n) = d.track_no {
        tag.set_track(n);
    }
    if let Some(i) = d.isrc {
        tag.insert_text(ItemKey::Isrc, i.to_string());
    }
    if let Some(c) = d.cover_jpeg {
        tag.remove_picture_type(PictureType::CoverFront);
        tag.push_picture(Picture::unchecked(c.to_vec()).pic_type(PictureType::CoverFront).mime_type(MimeType::Jpeg).build());
    }
    tagged.save_to_path(path, WriteOptions::default()).map_err(lofty_err)?;
    Ok(())
}

/// Embed unsynchronized lyrics text. Blocking.
pub fn write_lyrics(path: &Path, text: &str) -> AppResult<()> {
    let mut tagged = lofty::read_from_path(path).map_err(lofty_err)?;
    let tag = tagged.primary_tag_mut().ok_or_else(|| AppError::Other("no tag to hold lyrics".into()))?;
    tag.insert_text(ItemKey::Lyrics, text.to_string());
    tagged.save_to_path(path, WriteOptions::default()).map_err(lofty_err)?;
    Ok(())
}

/// (duration_ms, bitrate_kbps). Blocking.
pub fn probe(path: &Path) -> Option<(u64, Option<u32>)> {
    let tagged = lofty::read_from_path(path).ok()?;
    let p = tagged.properties();
    Some((p.duration().as_millis() as u64, p.audio_bitrate()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn cover_is_square_and_bounded() {
        let img = image::RgbImage::from_pixel(1600, 900, image::Rgb([200, 30, 30]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let jpg = super::process_cover(&png).unwrap();
        let out = image::load_from_memory(&jpg).unwrap();
        assert_eq!((out.width(), out.height()), (900, 900));
    }
}
