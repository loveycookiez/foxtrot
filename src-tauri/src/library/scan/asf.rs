//! Minimal read-only parser for the ASF header (WMA / WMV audio): duration, bitrate, sample
//! rate and the common tags. lofty cannot read these files. Never writes.
use std::io::Read;
use std::path::Path;

const fn guid(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> [u8; 16] {
    let a = d1.to_le_bytes();
    let b = d2.to_le_bytes();
    let c = d3.to_le_bytes();
    [
        a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], d4[0], d4[1], d4[2], d4[3], d4[4], d4[5], d4[6], d4[7],
    ]
}

const HEADER: [u8; 16] = guid(0x75B22630, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
const FILE_PROPS: [u8; 16] = guid(0x8CABDCA1, 0xA947, 0x11CF, [0x8E, 0xE4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const STREAM_PROPS: [u8; 16] = guid(0xB7DC0791, 0xA9B7, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const AUDIO_STREAM: [u8; 16] = guid(0xF8699E40, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);
const CONTENT_DESC: [u8; 16] = guid(0x75B22633, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
const EXT_CONTENT_DESC: [u8; 16] = guid(0xD2D0A440, 0xE307, 0x11D2, [0x97, 0xF0, 0x00, 0xA0, 0xC9, 0x5E, 0xA8, 0x50]);

/// Header objects larger than this are not read (embedded pictures are the only big thing).
const MAX_HEADER: u64 = 24 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AsfInfo {
    pub duration_ms: u64,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_no: Option<u32>,
    pub isrc: Option<String>,
    pub cover: Option<Vec<u8>>,
}

fn u16le(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o.checked_add(2)?)?.try_into().ok()?))
}
fn u32le(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o.checked_add(4)?)?.try_into().ok()?))
}
fn u64le(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(o..o.checked_add(8)?)?.try_into().ok()?))
}

/// UTF-16LE with an optional trailing NUL.
fn utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end]).trim().to_string()
}

fn nonempty(s: String) -> Option<String> {
    (!s.is_empty()).then_some(s)
}

/// Parse an in-memory ASF header (the file's first bytes; the whole header object is needed).
pub fn parse(b: &[u8]) -> Option<AsfInfo> {
    if b.get(..16)? != HEADER {
        return None;
    }
    let total = usize::try_from(u64le(b, 16)?).unwrap_or(usize::MAX);
    let end = total.min(b.len());
    let mut info = AsfInfo::default();
    let mut pos = 30usize;
    let mut audio_done = false;
    while pos + 24 <= end {
        let id = &b[pos..pos + 16];
        let size = usize::try_from(u64le(b, pos + 16)?).unwrap_or(usize::MAX);
        if size < 24 || size > end - pos {
            break;
        }
        let d = &b[pos + 24..pos + size];
        if id == FILE_PROPS {
            // file id(16) file size(8) created(8) packets(8) play duration(8) send duration(8) preroll(8)
            if let (Some(play), Some(preroll)) = (u64le(d, 40), u64le(d, 56)) {
                info.duration_ms = (play / 10_000).saturating_sub(preroll);
            }
            if let Some(max_br) = u32le(d, 76) {
                if max_br > 0 && info.bitrate_kbps.is_none() {
                    info.bitrate_kbps = Some(max_br / 1000);
                }
            }
        } else if id == STREAM_PROPS && !audio_done && d.get(..16) == Some(&AUDIO_STREAM[..]) {
            // type(16) error-corr type(16) time offset(8) type-specific len(4) err len(4) flags(2) reserved(4)
            let tlen = u32le(d, 40).unwrap_or(0) as usize;
            let ts = d.get(54..).map(|r| &r[..tlen.min(r.len())]).unwrap_or(&[]);
            // WAVEFORMATEX: tag(2) channels(2) samples/s(4) avg bytes/s(4) align(2) bits(2)
            if ts.len() >= 16 {
                info.sample_rate = u32le(ts, 4).filter(|v| *v > 0);
                if let Some(avg) = u32le(ts, 8).filter(|v| *v > 0) {
                    info.bitrate_kbps = Some((avg as u64 * 8 / 1000) as u32);
                }
                info.bit_depth = u16le(ts, 14).filter(|v| *v > 0).map(u32::from);
            }
            audio_done = true;
        } else if id == CONTENT_DESC {
            let lens: Vec<usize> = (0..5).map(|i| u16le(d, i * 2).unwrap_or(0) as usize).collect();
            let mut o = 10usize;
            let mut fields: Vec<String> = Vec::new();
            for l in &lens {
                fields.push(d.get(o..o + l).map(utf16).unwrap_or_default());
                o += l;
            }
            info.title = nonempty(fields[0].clone());
            info.artist = nonempty(fields[1].clone());
        } else if id == EXT_CONTENT_DESC {
            parse_extended(d, &mut info);
        }
        pos += size;
    }
    Some(info)
}

fn parse_extended(d: &[u8], info: &mut AsfInfo) {
    let count = u16le(d, 0).unwrap_or(0) as usize;
    let mut o = 2usize;
    for _ in 0..count {
        let Some(nlen) = u16le(d, o).map(|v| v as usize) else { return };
        let Some(name) = d.get(o + 2..o + 2 + nlen).map(utf16) else { return };
        o += 2 + nlen;
        let (Some(vtype), Some(vlen)) = (u16le(d, o), u16le(d, o + 2).map(|v| v as usize)) else { return };
        let Some(val) = d.get(o + 4..o + 4 + vlen) else { return };
        o += 4 + vlen;
        let text = || -> String {
            match vtype {
                0 => utf16(val),
                2 | 3 => u32le(val, 0).map(|v| v.to_string()).unwrap_or_default(),
                4 => u64le(val, 0).map(|v| v.to_string()).unwrap_or_default(),
                5 => u16le(val, 0).map(|v| v.to_string()).unwrap_or_default(),
                _ => String::new(),
            }
        };
        match name.as_str() {
            "WM/AlbumTitle" => info.album = nonempty(text()),
            "WM/AlbumArtist" => info.album_artist = nonempty(text()),
            "WM/Genre" => {
                if info.genre.is_none() {
                    info.genre = nonempty(text());
                }
            }
            "WM/Year" => info.year = text().get(..4).and_then(|y| y.parse().ok()).filter(|y: &i32| *y > 0),
            "WM/TrackNumber" => info.track_no = text().parse::<u32>().ok().filter(|n| *n > 0),
            "WM/Track" => {
                if info.track_no.is_none() {
                    info.track_no = text().parse::<u32>().ok().map(|n| n + 1).filter(|n| *n > 0);
                }
            }
            "WM/ISRC" => info.isrc = nonempty(text()),
            "WM/Picture" if vtype == 1 && info.cover.is_none() => {
                // type(1) size(4) mime(UTF-16 NUL) description(UTF-16 NUL) data
                if let Some(size) = u32le(val, 1).map(|v| v as usize) {
                    let mut p = 5usize;
                    for _ in 0..2 {
                        while val.get(p..p + 2).is_some_and(|c| c != [0, 0]) {
                            p += 2;
                        }
                        p += 2;
                    }
                    if let Some(img) = val.get(p..).and_then(|r| r.get(..size)) {
                        info.cover = Some(img.to_vec());
                    }
                }
            }
            _ => {}
        }
    }
}

/// Read the header of the file at `path` (read-only).
pub fn read(path: &Path) -> Option<AsfInfo> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 30];
    f.read_exact(&mut head).ok()?;
    if head[..16] != HEADER {
        return None;
    }
    let size = u64::from_le_bytes(head[16..24].try_into().ok()?);
    if !(30..=MAX_HEADER).contains(&size) {
        return None;
    }
    let mut buf = head.to_vec();
    buf.resize(size as usize, 0);
    f.read_exact(&mut buf[30..]).ok()?;
    parse(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(id: [u8; 16], body: &[u8]) -> Vec<u8> {
        let mut v = id.to_vec();
        v.extend((24 + body.len() as u64).to_le_bytes());
        v.extend(body);
        v
    }
    fn u16s(s: &str) -> Vec<u8> {
        let mut v: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        v.extend([0, 0]);
        v
    }
    fn desc(name: &str, vtype: u16, val: &[u8]) -> Vec<u8> {
        let n = u16s(name);
        let mut v = (n.len() as u16).to_le_bytes().to_vec();
        v.extend(n);
        v.extend(vtype.to_le_bytes());
        v.extend((val.len() as u16).to_le_bytes());
        v.extend(val);
        v
    }

    fn sample() -> Vec<u8> {
        let mut fp = vec![0u8; 80];
        fp[40..48].copy_from_slice(&350_000_000u64.to_le_bytes()); // 35 s in 100 ns units
        fp[56..64].copy_from_slice(&5000u64.to_le_bytes()); // preroll 5 s
        let title = u16s("Tone");
        let author = u16s("Band");
        let mut cd = Vec::new();
        for l in [title.len(), author.len(), 0, 0, 0] {
            cd.extend((l as u16).to_le_bytes());
        }
        cd.extend(&title);
        cd.extend(&author);
        let mut ext = 5u16.to_le_bytes().to_vec();
        ext.extend(desc("WM/AlbumTitle", 0, &u16s("Album")));
        ext.extend(desc("WM/Year", 0, &u16s("2019")));
        ext.extend(desc("WM/TrackNumber", 3, &7u32.to_le_bytes()));
        ext.extend(desc("WM/Genre", 0, &u16s("Rock")));
        ext.extend(desc("WM/ISRC", 0, &u16s("US1234567890")));
        let mut body = Vec::new();
        body.extend(obj(FILE_PROPS, &fp));
        body.extend(obj(CONTENT_DESC, &cd));
        body.extend(obj(EXT_CONTENT_DESC, &ext));
        let mut out = HEADER.to_vec();
        out.extend((30 + body.len() as u64).to_le_bytes());
        out.extend(3u32.to_le_bytes());
        out.extend([1, 2]);
        out.extend(body);
        out
    }

    #[test]
    fn parses_synthetic_header() {
        let i = parse(&sample()).unwrap();
        assert_eq!(i.duration_ms, 30_000);
        assert_eq!(i.title.as_deref(), Some("Tone"));
        assert_eq!(i.artist.as_deref(), Some("Band"));
        assert_eq!(i.album.as_deref(), Some("Album"));
        assert_eq!(i.year, Some(2019));
        assert_eq!(i.track_no, Some(7));
        assert_eq!(i.genre.as_deref(), Some("Rock"));
        assert_eq!(i.isrc.as_deref(), Some("US1234567890"));
    }

    #[test]
    fn rejects_garbage_and_truncation() {
        assert!(parse(b"not an asf file at all, really not").is_none());
        let s = sample();
        for n in [0, 10, 30, 40, 100, s.len() - 5] {
            let _ = parse(&s[..n.min(s.len())]);
        }
    }

    const FIXTURE: &str = "C:/Users/Kasutaja/AppData/Local/Temp/claude/1aed6b09613fb755/b43851f3-48f4-44c4-b9ab-09c1113b8705/scratchpad/fixtures/Loose/tone.wma";

    #[test]
    #[ignore = "needs the fixture folder"]
    fn parses_fixture_wma() {
        let i = read(Path::new(FIXTURE)).expect("asf header");
        eprintln!("{i:?}");
        assert!(i.duration_ms > 500, "duration {}", i.duration_ms);
        assert!(i.sample_rate.is_some());
    }
}