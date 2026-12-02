use std::{collections::HashSet, fmt::Write};

pub fn render(id: &str, input: &str, option: &str, mode: usize) -> Result<String, String> {
    match id {
        "typography" => typography(input, option),
        "glyph" => glyph(input, mode),
        "scratchpad" => scratchpad(input, mode),
        "large-type" => large_type(input),
        "cipher" => cipher(input, option, mode),
        "cron" => crate::cron::render(input, mode),
        _ => Err("Select a text tool.".into()),
    }
}

fn typography(input: &str, option: &str) -> Result<String, String> {
    let parse = |value: &str| {
        value
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && n.abs() <= 1_000_000.0)
    };
    let input = input.trim();
    let value = input.trim_end_matches(|ch: char| ch.is_ascii_alphabetic());
    let unit = input[value.len()..].to_ascii_lowercase();
    let amount = parse(value).ok_or("Enter a finite value with a unit, such as 18 pt.")?;
    let (element, root) = option
        .split_once(',')
        .ok_or("Enter the element and root sizes in pixels, separated by a comma.")?;
    let font_size = |value: &str| {
        parse(value)
            .filter(|&size| size >= 0.01)
            .ok_or("Enter font sizes between 0.01 and 1,000,000 pixels.")
    };
    let factors = [
        ("px", 1.0),
        ("pt", 96.0 / 72.0),
        ("pc", 16.0),
        ("in", 96.0),
        ("cm", 96.0 / 2.54),
        ("mm", 96.0 / 25.4),
        ("em", font_size(element)?),
        ("rem", font_size(root)?),
    ];
    let multiplier = factors
        .iter()
        .find(|(name, _)| *name == unit)
        .map(|(_, factor)| factor)
        .ok_or("Choose px, pt, pc, in, cm, mm, em or rem.")?;
    let pixels = amount * multiplier;
    let mut result = String::new();
    for (name, factor) in factors {
        let value = if name == unit {
            amount
        } else {
            pixels / factor
        };
        writeln!(result, "{value} {name}").unwrap();
    }
    Ok(result.trim_end().to_owned())
}

fn code_point(value: &str) -> Option<u32> {
    let value = value.trim();
    let hex = value
        .strip_prefix("U+")
        .or_else(|| value.strip_prefix("u+"))
        .or_else(|| value.strip_prefix("0x"))
        .or_else(|| value.strip_prefix("0X"))?;
    if hex.is_empty() || hex.len() > 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16)
        .ok()
        .filter(|&value| value <= 0x10FFFF)
}

fn glyph_label(ch: char) -> String {
    if ch.is_control() || ch.is_whitespace() {
        format!("{ch:?}")
    } else {
        ch.to_string()
    }
}

fn glyph_row(ch: char) -> String {
    let name = unicode_names2::name(ch).map_or_else(
        || "No formal Unicode name".to_owned(),
        |name| name.to_string(),
    );
    format!("U+{:04X}   {}   {name}", u32::from(ch), glyph_label(ch))
}

fn glyph(input: &str, mode: usize) -> Result<String, String> {
    if input.len() > 256 {
        return Err("Enter a character, code point, name or range up to 256 bytes.".into());
    }
    let mut chars = input.chars();
    let literal = chars.next().filter(|_| chars.next().is_none());
    let scalar = match mode {
        0 => literal
            .or_else(|| code_point(input).and_then(char::from_u32))
            .ok_or("Enter one Unicode scalar or a hexadecimal code point like U+1F680.")?,
        1 => unicode_names2::character(input.trim())
            .ok_or("Enter a full Unicode name, such as SNOWMAN.")?,
        2 => {
            let invalid =
                "Enter an ascending range of up to 64 code points, such as U+0041..U+005A.";
            let (first, last) = input.split_once("..").ok_or(invalid)?;
            let (first, last) = (
                code_point(first).ok_or(invalid)?,
                code_point(last).ok_or(invalid)?,
            );
            if last < first || last - first >= 64 {
                return Err(invalid.into());
            }
            return Ok((first..=last)
                .map(|value| {
                    char::from_u32(value)
                        .map_or_else(|| format!("U+{value:04X}   UTF-16 surrogate"), glyph_row)
                })
                .collect::<Vec<_>>()
                .join("\n"));
        }
        _ => return Err("Choose a Unicode lookup mode.".into()),
    };
    let mut utf8 = [0u8; 4];
    let mut utf16 = [0u16; 2];
    Ok(format!(
        "{}\nUTF-8: {}\nUTF-16: {}",
        glyph_row(scalar),
        scalar
            .encode_utf8(&mut utf8)
            .bytes()
            .map(|byte| format!("{byte:02X}"))
            .collect::<Vec<_>>()
            .join(" "),
        scalar
            .encode_utf16(&mut utf16)
            .iter()
            .map(|unit| format!("{unit:04X}"))
            .collect::<Vec<_>>()
            .join(" "),
    ))
}

fn scratchpad(input: &str, mode: usize) -> Result<String, String> {
    let mut lines = match mode {
        0 => return Ok(input.to_owned()),
        1 => input.lines().map(str::trim).collect::<Vec<_>>(),
        2 => {
            let mut lines = input.lines().collect::<Vec<_>>();
            lines.sort_unstable();
            lines
        }
        3 => {
            let mut seen = HashSet::new();
            input
                .lines()
                .filter(|line| seen.insert(*line))
                .collect::<Vec<_>>()
        }
        4 => return Ok(input.split_whitespace().collect::<Vec<_>>().join(" ")),
        _ => return Err("Choose a text operation.".into()),
    };
    if input.ends_with('\n') {
        lines.push("");
    }
    Ok(lines.join("\n"))
}

fn large_type(input: &str) -> Result<String, String> {
    if input.encode_utf16().count() > 512 {
        return Err("Enter up to 512 UTF-16 units for the large text preview.".into());
    }
    Ok(input.to_owned())
}

fn cipher(input: &str, shift: &str, mode: usize) -> Result<String, String> {
    let map_letters = |map: &dyn Fn(i16) -> i16| {
        input
            .chars()
            .map(|ch| {
                let base = match ch {
                    'a'..='z' => b'a',
                    'A'..='Z' => b'A',
                    _ => return ch,
                };
                char::from(base + map(i16::from(ch as u8 - base)) as u8)
            })
            .collect::<String>()
    };
    let caesar = |shift: i16| map_letters(&|index| (index - shift).rem_euclid(26));
    match mode {
        0 => {
            let shift = shift
                .trim()
                .parse::<i16>()
                .ok()
                .filter(|n| (-25..=25).contains(n))
                .ok_or("Enter a whole-number shift between −25 and 25.")?;
            Ok(caesar(shift))
        }
        1 => Ok(caesar(13)),
        2 => Ok(map_letters(&|index| 25 - index)),
        3 => {
            if input.len() > 4096 {
                return Err("All shifts accepts up to 4,096 bytes.".into());
            }
            Ok((1..26)
                .map(|shift| format!("Shift {shift}\n{}", caesar(shift)))
                .collect::<Vec<_>>()
                .join("\n\n"))
        }
        _ => Err("Choose a cipher.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_and_typography_render_encodings_and_context() {
        let rocket = glyph("U+1F680", 0).unwrap();
        assert!(rocket.contains("ROCKET"));
        assert!(rocket.contains("F0 9F 9A 80"));
        assert!(rocket.contains("D83D DE80"));
        assert!(glyph("SNOWMAN", 1).unwrap().contains("U+2603"));
        assert!(glyph("U+D800", 0).is_err());
        assert_eq!(glyph("U+0041..U+0043", 2).unwrap().lines().count(), 3);
        assert!(glyph("U+0000..U+0040", 2).is_err());
        let size = typography("18pt", "12, 16").unwrap();
        assert!(size.lines().any(|line| line == "24 px"));
        assert!(size.lines().any(|line| line == "2 em"));
        assert!(size.lines().any(|line| line == "1.5 rem"));
        assert!(typography("1.5 rem", "12,16").unwrap().starts_with("24 px"));
        assert!(typography("18pt", "0,16").is_err());
    }

    #[test]
    fn scratchpad_and_ciphers_preserve_plain_text() {
        assert_eq!(scratchpad("b\r\na\r\nb\r\n", 3).unwrap(), "b\na\n");
        assert_eq!(scratchpad("a\t\tb\nc", 4).unwrap(), "a b c");
        assert_eq!(scratchpad("x\r\n", 0).unwrap(), "x\r\n");
        assert_eq!(
            cipher("Khoor, Zruog! ☃", "3", 0).unwrap(),
            "Hello, World! ☃"
        );
        assert_eq!(cipher("Uryyb!", "", 1).unwrap(), "Hello!");
        assert_eq!(cipher("Svool!", "", 2).unwrap(), "Hello!");
        assert!(cipher("Khoor", "", 3).unwrap().contains("Shift 3\nHello"));
        assert!(large_type(&"🚀".repeat(257)).is_err());
    }
}
