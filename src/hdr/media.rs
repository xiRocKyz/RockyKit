//! Bounded metadata fallback for a player that exposes a local video path.
//! Only inspect the selected container's video track, never arbitrary byte patterns.
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::*;

const LIMIT: usize = 512 * 1024;

pub fn source(title: &str) -> Option<PathBuf> {
    let raw = title.trim();
    let decoded;
    let raw = if let Some(url) = raw.strip_prefix("file:///") {
        if url.contains(['?', '#']) {
            return None;
        }
        decoded = crate::text_tools::render("url-codec", url, "", 1).ok()?;
        &decoded
    } else {
        raw
    };
    let raw = [
        " - VLC media player",
        " - MPC-HC",
        " - MPC-BE",
        " - PotPlayer",
        " - mpv",
    ]
    .iter()
    .find_map(|suffix| raw.strip_suffix(suffix))
    .unwrap_or(raw);
    let b = raw.as_bytes();
    if !b.first()?.is_ascii_alphabetic()
        || b.get(1) != Some(&b':')
        || !matches!(b.get(2), Some(b'/' | b'\\'))
        || raw[2..].contains([':', '?', '*', '"', '<', '>', '|', '\0'])
        || raw[3..].split(['/', '\\']).any(|p| {
            let stem = p
                .split('.')
                .next()
                .unwrap_or("")
                .trim_end()
                .to_ascii_uppercase();
            p.is_empty()
                || p.ends_with(['.', ' '])
                || matches!(
                    stem.as_str(),
                    "NUL" | "AUX" | "CON" | "PRN" | "CONIN$" | "CONOUT$"
                )
                || stem
                    .strip_prefix("COM")
                    .or_else(|| stem.strip_prefix("LPT"))
                    .is_some_and(|n| {
                        matches!(
                            n,
                            "0" | "1"
                                | "2"
                                | "3"
                                | "4"
                                | "5"
                                | "6"
                                | "7"
                                | "8"
                                | "9"
                                | "¹"
                                | "²"
                                | "³"
                        )
                    })
        })
    {
        return None;
    }
    let path = Path::new(raw);
    let ext = path.extension()?.to_str()?;
    ["mkv", "webm", "mp4", "m4v", "mov"]
        .iter()
        .any(|e| ext.eq_ignore_ascii_case(e))
        .then(|| path.to_path_buf())
}

pub fn inspect(path: &Path) -> Option<bool> {
    let drive = [u16::from(*path.to_str()?.as_bytes().first()?), 58, 92, 0];
    const DRIVE_FIXED: u32 = 3;
    if unsafe { GetDriveTypeW(drive.as_ptr()) } != DRIVE_FIXED {
        return None;
    }
    // Skip links, cloud placeholders and offline files before opening.
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component);
        if current.is_absolute()
            && fs::symlink_metadata(&current).ok()?.file_attributes()
                & (FILE_ATTRIBUTE_REPARSE_POINT
                    | FILE_ATTRIBUTE_OFFLINE
                    | FILE_ATTRIBUTE_RECALL_ON_OPEN
                    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
                != 0
        {
            return None;
        }
    }
    let mut f = File::open(path).ok()?;
    let metadata = f.metadata().ok()?;
    if !metadata.is_file() {
        return None;
    }
    let mut header = [0; 8];
    f.read_exact(&mut header).ok()?;
    if header[..4] == [0x1a, 0x45, 0xdf, 0xa3] {
        matroska_header(&mut f, header, metadata.len())
    } else if &header[4..] == b"ftyp" {
        // A movie box can follow several GiB of media. Seek over it without decoding.
        let size = metadata.len();
        let mut at = 0;
        for _ in 0..64 {
            f.seek(SeekFrom::Start(at)).ok()?;
            f.read_exact(&mut header).ok()?;
            let mut length = u64::from(u32::from_be_bytes(header[..4].try_into().ok()?));
            let mut prefix = 8;
            if length == 1 {
                let mut wide = [0; 8];
                f.read_exact(&mut wide).ok()?;
                length = u64::from_be_bytes(wide);
                prefix = 16;
            }
            if length < prefix || length > size.checked_sub(at)? {
                return None;
            }
            if &header[4..] == b"moov" {
                let mut data = vec![0; (length - prefix).min(LIMIT as u64) as usize];
                f.read_exact(&mut data).ok()?;
                return movie(&data);
            }
            at += length;
        }
        None
    } else {
        None
    }
}

fn transfer(code: u64) -> Option<bool> {
    match code {
        16 | 18 => Some(true),
        1 | 4..=7 | 13..=15 => Some(false),
        _ => None,
    }
}

fn uint(bytes: &[u8]) -> Option<u64> {
    if bytes.is_empty() || bytes.len() > 8 {
        return None;
    }
    Some(bytes.iter().fold(0, |value, b| value << 8 | u64::from(*b)))
}

fn vint(data: &mut &[u8], id: bool) -> Option<u64> {
    let n = data.first()?.leading_zeros() as usize + 1;
    if n > 8 || id && n > 4 {
        return None;
    }
    let value = uint(data.get(..n)?)?;
    *data = &data[n..];
    Some(if id {
        value
    } else {
        value & ((1u64 << (7 * n)) - 1)
    })
}

fn element<'a>(data: &mut &'a [u8]) -> Option<(u64, &'a [u8])> {
    let id = vint(data, true)?;
    let len = usize::try_from(vint(data, false)?).ok()?;
    let n = if id == 0x18538067 {
        len.min(data.len())
    } else {
        len
    };
    let payload = data.get(..n)?;
    *data = &data[n..];
    Some((id, payload))
}

fn find(mut data: &[u8], wanted: u64) -> Option<&[u8]> {
    for _ in 0..512 {
        let (id, body) = element(&mut data)?;
        if id == wanted {
            return Some(body);
        }
    }
    None
}

fn matroska_header(reader: &mut impl Read, header: [u8; 8], length: u64) -> Option<bool> {
    // A complete Tracks element contains every track, including any that
    // would make the transfer ambiguous. Never decide on a partial element.
    let limit = length.min(LIMIT as u64) as usize;
    let mut data = Vec::with_capacity(limit.min(4096));
    data.extend_from_slice(&header);
    for size in [4096, 32768, LIMIT] {
        let start = data.len();
        data.resize(size.min(limit), 0);
        reader.read_exact(data.get_mut(start..)?).ok()?;
        if let Some(tracks) = find(&data, 0x18538067).and_then(|s| find(s, 0x1654ae6b)) {
            return track_transfer(tracks);
        }
        if data.len() == limit {
            break;
        }
    }
    None
}

fn track_transfer(mut tracks: &[u8]) -> Option<bool> {
    let mut video = None;
    while !tracks.is_empty() {
        let (id, entry) = element(&mut tracks)?;
        if id == 0xae && uint(find(entry, 0x83)?)? == 1 {
            if video.is_some() {
                return None;
            }
            video = Some(entry);
        }
    }
    let entry = video?;
    let colour = find(find(entry, 0xe0)?, 0x55b0)
        .and_then(|v| find(v, 0x55ba))
        .and_then(uint)
        .and_then(transfer);
    colour.or_else(|| {
        if find(entry, 0x86)? != b"V_MPEGH/ISO/HEVC" {
            return None;
        }
        hevc(find(entry, 0x63a2)?)
    })
}

fn atom<'a>(data: &mut &'a [u8]) -> Option<(&'a [u8], &'a [u8])> {
    let n = uint(data.get(..4)?)? as usize;
    let tag = data.get(4..8)?;
    let payload = data.get(8..n)?;
    *data = &data[n..];
    Some((tag, payload))
}

fn child<'a>(mut data: &'a [u8], wanted: &[u8]) -> Option<&'a [u8]> {
    for _ in 0..512 {
        let (tag, payload) = atom(&mut data)?;
        if tag == wanted {
            return Some(payload);
        }
    }
    None
}

fn movie(mut data: &[u8]) -> Option<bool> {
    let mut video = None;
    while !data.is_empty() {
        let (tag, track) = atom(&mut data)?;
        if tag != b"trak" {
            continue;
        }
        let media = child(track, b"mdia")?;
        if child(media, b"hdlr")?.get(8..12)? != b"vide" {
            continue;
        }
        if video.is_some() {
            return None;
        }
        video = Some(media);
    }
    let table = child(child(video?, b"minf")?, b"stbl")?;
    let desc = child(table, b"stsd")?;
    if uint(desc.get(4..8)?)? != 1 {
        return None;
    }
    let (codec, entry) = atom(&mut desc.get(8..)?)?;
    let props = entry.get(78..)?;
    if let Some(colr) = child(props, b"colr")
        && matches!(colr.get(..4)?, b"nclx" | b"nclc")
        && let Some(value) = transfer(uint(colr.get(6..8)?)?)
    {
        return Some(value);
    }
    if matches!(codec, b"hvc1" | b"hev1" | b"dvh1" | b"dvhe") {
        return hevc(child(props, b"hvcC")?);
    }
    None
}

// Read the HEVC decoder configuration record. Unknown or complicated parameter
// sets are left undecided. The video payload is never decoded.
fn hevc(config: &[u8]) -> Option<bool> {
    if *config.first()? != 1 {
        return None;
    }
    let mut data = config.get(23..)?;
    let mut result = None;
    for _ in 0..config[22] {
        let kind = data.first()? & 63;
        let count = uint(data.get(1..3)?)?;
        if count > 64 {
            return None;
        }
        data = &data[3..];
        for _ in 0..count {
            let n = uint(data.get(..2)?)? as usize;
            let nal = data.get(2..2 + n)?;
            data = &data[2 + n..];
            if kind == 33 {
                if result.is_some() || n > 4096 || (nal.first()? >> 1) & 63 != 33 {
                    return None;
                }
                result = Some(sps(nal.get(2..)?)?);
            }
        }
    }
    result
}

struct Bits {
    bytes: Vec<u8>,
    bit: usize,
}
impl Bits {
    fn read(&mut self, n: usize) -> Option<usize> {
        let mut value = 0;
        for _ in 0..n {
            value =
                value << 1 | usize::from((self.bytes.get(self.bit / 8)? >> (7 - self.bit % 8)) & 1);
            self.bit += 1;
        }
        Some(value)
    }
    fn flag(&mut self) -> Option<bool> {
        Some(self.read(1)? != 0)
    }
    fn ue(&mut self) -> Option<usize> {
        let mut zeros = 0;
        while !self.flag()? {
            zeros += 1;
            if zeros > 24 {
                return None;
            }
        }
        Some((1 << zeros) - 1 + self.read(zeros)?)
    }
    fn skip_codes(&mut self, count: usize) -> Option<()> {
        for _ in 0..count {
            self.ue()?;
        }
        Some(())
    }
}

fn sps(data: &[u8]) -> Option<bool> {
    let mut b = Bits {
        bytes: Vec::with_capacity(data.len()),
        bit: 0,
    };
    for (i, &byte) in data.iter().enumerate() {
        if byte != 3 || i < 2 || data[i - 2..i] != [0, 0] {
            b.bytes.push(byte);
        }
    }
    b.read(4)?;
    let layers = b.read(3)?;
    if layers > 6 {
        return None;
    }
    b.bit += 1 + 96; // temporal nesting and general profile/tier/level
    let flags = b.read(layers * 2)?;
    if layers != 0 {
        b.bit += 2 * (8 - layers)
    }
    for i in 0..layers {
        if flags & (2 << (2 * i)) != 0 {
            b.bit += 88
        }
        if flags & (1 << (2 * i)) != 0 {
            b.bit += 8
        }
    }
    b.ue()?;
    match b.ue()? {
        3 => b.bit += 1,
        0..=2 => (),
        _ => return None,
    }
    b.skip_codes(2)?;
    if b.flag()? {
        b.skip_codes(4)?;
    }
    b.skip_codes(2)?;
    let poc = b.ue()? + 4;
    if poc > 16 {
        return None;
    }
    let ordering = if b.flag()? { layers + 1 } else { 1 };
    b.skip_codes(ordering * 3 + 6)?;
    if b.flag()? && b.flag()? {
        return None;
    } // custom scaling lists
    b.bit += 2;
    if b.flag()? {
        b.bit += 8;
        b.skip_codes(2)?;
        b.bit += 1;
    }
    let sets = b.ue()?;
    if sets > 64 {
        return None;
    }
    for i in 0..sets {
        if i > 0 && b.flag()? {
            return None;
        }
        let count = b.ue()? + b.ue()?;
        if count > 32 {
            return None;
        }
        for _ in 0..count {
            b.ue()?;
            b.bit += 1;
        }
    }
    if b.flag()? {
        let long = b.ue()?;
        if long > 32 {
            return None;
        }
        b.bit += long * (poc + 1);
    }
    b.bit += 2;
    if !b.flag()? {
        return None;
    } // VUI
    if b.flag()? && b.read(8)? == 255 {
        b.bit += 32
    }
    if b.flag()? {
        b.bit += 1
    }
    if !b.flag()? {
        return None;
    }
    b.bit += 4;
    if !b.flag()? {
        return None;
    }
    b.bit += 8;
    transfer(b.read(8)? as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_explicit_local_video_sources() {
        assert_eq!(
            source("file:///D:/Example%20Film.mkv"),
            Some(PathBuf::from("D:/Example Film.mkv"))
        );
        assert!(source(r"C:\movie.mp4 - VLC media player").is_some());
        for s in [
            "https://unit.invalid/movie.mkv",
            "file://server/share/a.mkv",
            r"\\server\a.mkv",
            "file:///C:/../a.mp4",
            "C:/test.mkv:alt.mkv",
            "C:/con.mkv",
            "movie.mkv",
            "C:/a.txt",
        ] {
            assert!(source(s).is_none(), "{s}");
        }
    }
    #[test]
    fn rejects_truncation_and_reads_single_track_colour() {
        for (code, wanted) in [
            (16, Some(true)),
            (18, Some(true)),
            (1, Some(false)),
            (2, None),
        ] {
            let sample = [
                0x18, 0x53, 0x80, 0x67, 0xff, 0x16, 0x54, 0xae, 0x6b, 0x8e, 0xae, 0x8c, 0x83, 0x81,
                1, 0xe0, 0x87, 0x55, 0xb0, 0x84, 0x55, 0xba, 0x81, code,
            ];
            for n in 8..sample.len() {
                assert_eq!(
                    matroska_header(
                        &mut &sample[8..n],
                        sample[..8].try_into().unwrap(),
                        n as u64
                    ),
                    None
                );
            }
            for (padding, expected) in [(0, 4096), (4080, 32768), (32768, LIMIT)] {
                let mut bytes = sample[..4].to_vec();
                // Use a four-byte segment length so the padding is inside it.
                let segment_len = padding + 5 + (sample.len() - 5) as u32;
                bytes.extend_from_slice(&(0x10000000u32 + segment_len).to_be_bytes());
                bytes.push(0xec);
                bytes.extend_from_slice(&(0x10000000u32 + padding).to_be_bytes());
                bytes.resize(bytes.len() + padding as usize, 0);
                bytes.extend_from_slice(&sample[5..]);
                bytes.resize(LIMIT * 2, 0);
                let mut rest = &bytes[8..];
                assert_eq!(
                    matroska_header(
                        &mut rest,
                        bytes[..8].try_into().unwrap(),
                        bytes.len() as u64
                    ),
                    wanted
                );
                assert_eq!(bytes.len() - rest.len(), expected);
            }
        }
        assert_eq!(movie(&[0; 128]), None);
        assert_eq!(hevc(&[0xff; 128]), None);
    }
    #[test]
    fn reads_pq_hlg_and_sdr_from_hevc_sequence_parameters() {
        // Sequence headers from the same 320x180 x265 fixture with three different transfers.
        for (tail, expected) in [("A12201", true), ("A12241", true), ("A02020", false)] {
            let hex = format!(
                "0102200000030090000003000003003CA00A080B9F6D96566924CAF016{tail}2080000003008000000604"
            );
            let bytes: Vec<_> = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            assert_eq!(sps(&bytes), Some(expected));
            for n in 0..25 {
                assert_eq!(sps(&bytes[..n]), None);
            }
        }
    }
    #[test]
    fn real_clips() {
        if let Some(dir) = std::env::var_os("ROCKYKIT_TEST_HDR_CLIPS") {
            for (clip, hdr) in [("pq", true), ("hlg", true), ("sdr", false)] {
                let file = PathBuf::from(&dir).join(format!("{clip}.mkv"));
                assert_eq!(inspect(&file), Some(hdr), "{clip}");
                let mp4 = file.with_extension("mp4");
                if mp4.exists() {
                    assert_eq!(inspect(&mp4), Some(hdr), "{clip}.mp4");
                }
            }
        }
    }
}
