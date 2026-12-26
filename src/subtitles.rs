use std::{
    fmt::Write,
    fs::File,
    io::Read,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TIMESTAMP: u64 = 9999 * 60 * 60 * 1000;

#[derive(Clone, Copy)]
pub struct Timing {
    offset_ms: i64,
    scale: (u64, u64),
}

impl Timing {
    pub fn shift(offset_ms: i64) -> Self {
        Self {
            offset_ms,
            scale: (1, 1),
        }
    }

    pub fn new(offset_ms: i64, ratio: &str) -> Result<Self, String> {
        let invalid = "Enter a timing multiplier from 0.1 to 10, with up to six decimal places or a ratio like 1000/1001.";
        let digits = |value: &str| {
            if !value.is_empty() && value.len() <= 10 && value.bytes().all(|b| b.is_ascii_digit()) {
                value.parse::<u64>().ok().filter(|&n| n <= 1_000_000_000)
            } else {
                None
            }
        };
        let ratio = ratio.trim();
        let (numerator, denominator) = if let Some((a, b)) = ratio.split_once('/') {
            (
                digits(a.trim()).ok_or(invalid)?,
                digits(b.trim()).ok_or(invalid)?,
            )
        } else if let Some((whole, decimal)) = ratio.split_once('.') {
            if decimal.len() > 6 {
                return Err(invalid.into());
            }
            let whole = if whole.is_empty() {
                0
            } else {
                digits(whole).ok_or(invalid)?
            };
            let denominator = 10u64.pow(decimal.len() as u32);
            (
                whole * denominator + digits(decimal).ok_or(invalid)?,
                denominator,
            )
        } else {
            (digits(ratio).ok_or(invalid)?, 1)
        };
        if denominator == 0 || numerator * 10 < denominator || numerator > denominator * 10 {
            return Err(invalid.into());
        }
        Ok(Self {
            offset_ms,
            scale: (numerator, denominator),
        })
    }

    pub(crate) fn apply(self, time: u64) -> u64 {
        let (numerator, denominator) = self.scale;
        let scaled = (u128::from(time) * u128::from(numerator) + u128::from(denominator / 2))
            / u128::from(denominator);
        (scaled as i128 + i128::from(self.offset_ms)).clamp(0, i128::from(MAX_TIMESTAMP) - 1) as u64
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<String, String> {
    if let Some(data) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        return String::from_utf8(data.to_vec()).map_err(|_| "Invalid UTF-8 subtitle file.".into());
    }
    for (bom, little) in [([0xff, 0xfe], true), ([0xfe, 0xff], false)] {
        if let Some(data) = bytes.strip_prefix(&bom) {
            if data.len() % 2 != 0 {
                return Err("Invalid UTF-16 subtitle file.".into());
            }
            let units = data.chunks_exact(2).map(|pair| {
                if little {
                    u16::from_le_bytes([pair[0], pair[1]])
                } else {
                    u16::from_be_bytes([pair[0], pair[1]])
                }
            });
            return char::decode_utf16(units)
                .collect::<Result<String, _>>()
                .map_err(|_| "Invalid UTF-16 subtitle file.".into());
        }
    }
    String::from_utf8(bytes.to_vec())
        .map_err(|_| "Save the subtitles as UTF-8 or UTF-16 with a BOM.".into())
}

pub(crate) fn parse_timestamp(value: &str) -> Option<u64> {
    let (clock, fraction) = value.split_once(['.', ','])?;
    if fraction.len() != 3 || !fraction.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut fields = clock.split(':');
    let first = fields.next()?;
    let second = fields.next()?;
    let (hours, minutes, seconds) = if let Some(third) = fields.next() {
        if fields.next().is_some() || first.len() > 4 {
            return None;
        }
        (first.parse::<u64>().ok()?, second, third)
    } else {
        (0, first, second)
    };
    if minutes.len() != 2 || seconds.len() != 2 {
        return None;
    }
    let minutes = minutes.parse::<u64>().ok()?;
    let seconds = seconds.parse::<u64>().ok()?;
    if minutes >= 60 || seconds >= 60 {
        return None;
    }
    let time = ((hours * 60 + minutes) * 60 + seconds) * 1000 + fraction.parse::<u64>().ok()?;
    (time < MAX_TIMESTAMP).then_some(time)
}

pub(crate) fn timestamp(ms: u64, vtt: bool) -> String {
    let separator = if vtt { '.' } else { ',' };
    format!(
        "{:02}:{:02}:{:02}{separator}{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

fn transform(
    input: &str,
    vtt: bool,
    timing: Timing,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let normal = input.replace("\r\n", "\n").replace('\r', "\n");
    let blocks = normal.lines().collect::<Vec<_>>();
    if blocks.len() > 250_000 {
        return Err("The subtitle file has too many lines.".into());
    }
    let mut groups = blocks
        .split(|line| line.trim().is_empty())
        .filter(|lines| !lines.is_empty())
        .peekable();
    let from_vtt = groups.peek().is_some_and(|group| {
        let first = group[0];
        first == "WEBVTT" || first.starts_with("WEBVTT ") || first.starts_with("WEBVTT\t")
    });
    let mut output = String::new();
    if from_vtt {
        let header = groups.next().unwrap();
        if vtt {
            output.push_str(&header.join("\n"));
            output.push_str("\n\n");
        }
    } else if vtt {
        output.push_str("WEBVTT\n\n");
    }
    let inline = regex::Regex::new(r"<(\d{2,4}:\d{2}(?::\d{2})?\.\d{3})>").unwrap();
    let vtt_markup = regex::Regex::new(r"(?i)</?(?:v|c|lang|ruby|rt)(?:[ .][^<>]*)?>").unwrap();
    let mut count = 0;
    for (index, block) in groups.enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Export cancelled.".into());
        }
        let first = block[0];
        if from_vtt
            && (matches!(first, "NOTE" | "STYLE" | "REGION")
                || first.starts_with("NOTE ")
                || first.starts_with("NOTE\t"))
        {
            if vtt {
                output.push_str(&block.join("\n"));
                output.push_str("\n\n");
            }
            continue;
        }
        let invalid = || format!("Subtitle block {} has invalid timestamps.", index + 1);
        let timing_index = usize::from(!first.contains("-->"));
        let timing_line = block.get(timing_index).ok_or_else(invalid)?;
        let (start, tail) = timing_line.split_once("-->").ok_or_else(invalid)?;
        let end = tail.trim().split_whitespace().next().ok_or_else(invalid)?;
        let settings = tail.trim().strip_prefix(end).unwrap_or("").trim();
        let start = parse_timestamp(start.trim()).ok_or_else(invalid)?;
        let end = parse_timestamp(end).ok_or_else(invalid)?;
        if end <= start || block.len() <= timing_index + 1 {
            return Err(invalid());
        }
        let start = timing.apply(start);
        let end = timing.apply(end);
        if end <= start {
            continue;
        }
        count += 1;
        if !vtt {
            writeln!(&mut output, "{count}").unwrap();
        } else if from_vtt && timing_index == 1 {
            writeln!(&mut output, "{first}").unwrap();
        }
        write!(
            &mut output,
            "{} --> {}",
            timestamp(start, vtt),
            timestamp(end, vtt)
        )
        .unwrap();
        if vtt && from_vtt && !settings.is_empty() {
            write!(&mut output, " {settings}").unwrap();
        }
        output.push('\n');
        let mut previous_marker = start;
        for line in &block[timing_index + 1..] {
            let converted = inline.replace_all(line, |caps: &regex::Captures<'_>| {
                if !vtt {
                    return String::new();
                }
                let Some(time) = parse_timestamp(&caps[1]).map(|time| timing.apply(time)) else {
                    return caps[0].to_owned();
                };
                if time <= previous_marker || time >= end {
                    return String::new();
                }
                previous_marker = time;
                format!("<{}>", timestamp(time, true))
            });
            if vtt {
                output.push_str(&converted);
            } else {
                output.push_str(&vtt_markup.replace_all(&converted, ""));
            }
            output.push('\n');
        }
        output.push('\n');
        if output.len() > MAX_BYTES as usize * 2 {
            return Err("The converted subtitles exceed 16 MiB.".into());
        }
    }
    if count == 0 {
        return Err("No subtitle cues remain after retiming.".into());
    }
    Ok(output)
}

pub fn export(
    source: &Path,
    output: &Path,
    extension: &str,
    timing: Timing,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let vtt = match extension {
        "srt" => false,
        "vtt" => true,
        _ => return Err("Choose SRT or WebVTT.".into()),
    };
    let mut bytes = Vec::new();
    File::open(source)
        .map_err(|err| err.to_string())?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| err.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Subtitle input exceeds 8 MiB.".into());
    }
    let text = decode(&bytes)?;
    let result = transform(&text, vtt, timing, cancel)?;
    std::fs::write(output, result).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn converts_multiline_cues_and_shifts_with_clipping() {
        let cancel = AtomicBool::new(false);
        let srt = "4\r\n00:00:00,300 --> 00:00:01,200\r\nHello\r\nWorld\r\n\r\n";
        let vtt = transform(srt, true, Timing::shift(-500), &cancel).unwrap();
        assert_eq!(
            vtt,
            "WEBVTT\n\n00:00:00.000 --> 00:00:00.700\nHello\nWorld\n\n"
        );
        let shifted = transform(&vtt, false, Timing::shift(1000), &cancel).unwrap();
        assert_eq!(
            shifted,
            "1\n00:00:01,000 --> 00:00:01,700\nHello\nWorld\n\n"
        );
        assert!(transform(srt, false, Timing::shift(-2000), &cancel).is_err());
    }

    #[test]
    fn keeps_vtt_identifiers_and_moves_inline_markers() {
        let input = "WEBVTT intro\n\nNOTE example\n\nname\n00:01.000 --> 00:04.000 align:start\n<v Ada>x<00:02.000> y\n\n";
        let cancel = AtomicBool::new(false);
        let vtt = transform(input, true, Timing::shift(500), &cancel).unwrap();
        assert!(vtt.contains("name\n00:00:01.500 --> 00:00:04.500 align:start"));
        assert!(vtt.contains("<00:00:02.500>"));
        let srt = transform(input, false, Timing::shift(0), &cancel).unwrap();
        assert!(srt.ends_with("x y\n\n"));
        let utf16: Vec<_> = [0xff, 0xfe]
            .into_iter()
            .chain("é!".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(decode(&utf16).unwrap(), "é!");
    }

    #[test]
    fn scales_cue_and_inline_times_before_applying_the_offset() {
        let input = "WEBVTT\n\n00:01.001 --> 00:03.003\nBefore <00:02.002>after\n\n";
        let cancel = AtomicBool::new(false);
        let timing = Timing::new(-500, "1000/1001").unwrap();
        let output = transform(input, true, timing, &cancel).unwrap();
        assert!(output.contains("00:00:00.500 --> 00:00:02.500"));
        assert!(output.contains("<00:00:01.500>"));
        assert_eq!(Timing::new(0, ".5").unwrap().apply(501), 251);
        for invalid in ["0", "0.09", "4/0", "10000/1", "1.0000001", "1/2/3"] {
            assert!(Timing::new(0, invalid).is_err(), "{invalid}");
        }
    }
}
