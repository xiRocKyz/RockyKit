use crate::tools::positive_integer;
use similar::{Algorithm, ChangeTag, TextDiff};
use std::{fmt::Write, time::Duration};

pub fn render(id: &str, input: &str, option: &str, mode: usize) -> Result<String, String> {
    match id {
        "morse" => morse(input, mode == 1),
        "phonetic" => Ok(phonetic(input)),
        "text-diff" => Ok(diff(input, option)),
        "paper-sizes" => paper(input),
        "line-height" => line_height(input, option),
        "timecode" => timecode(input, option),
        _ => crate::text_next::render(id, input, option, mode),
    }
}

const MORSE: &[(char, &str)] = &[
    ('A', ".-"),
    ('B', "-..."),
    ('C', "-.-."),
    ('D', "-.."),
    ('E', "."),
    ('F', "..-."),
    ('G', "--."),
    ('H', "...."),
    ('I', ".."),
    ('J', ".---"),
    ('K', "-.-"),
    ('L', ".-.."),
    ('M', "--"),
    ('N', "-."),
    ('O', "---"),
    ('P', ".--."),
    ('Q', "--.-"),
    ('R', ".-."),
    ('S', "..."),
    ('T', "-"),
    ('U', "..-"),
    ('V', "...-"),
    ('W', ".--"),
    ('X', "-..-"),
    ('Y', "-.--"),
    ('Z', "--.."),
    ('0', "-----"),
    ('1', ".----"),
    ('2', "..---"),
    ('3', "...--"),
    ('4', "....-"),
    ('5', "....."),
    ('6', "-...."),
    ('7', "--..."),
    ('8', "---.."),
    ('9', "----."),
    ('.', ".-.-.-"),
    (',', "--..--"),
    ('?', "..--.."),
    ('\'', ".----."),
    ('!', "-.-.--"),
    ('/', "-..-."),
    ('(', "-.--."),
    (')', "-.--.-"),
    ('&', ".-..."),
    (':', "---..."),
    (';', "-.-.-."),
    ('=', "-...-"),
    ('+', ".-.-."),
    ('-', "-....-"),
    ('_', "..--.-"),
    ('"', ".-..-."),
    ('$', "...-..-"),
    ('@', ".--.-."),
];

fn morse(input: &str, decode: bool) -> Result<String, String> {
    if decode {
        let input = input.replace(['·', '•'], ".").replace(['−', '–', '—'], "-");
        return input
            .split('/')
            .map(|word| {
                word.split_whitespace()
                    .map(|code| {
                        MORSE
                            .iter()
                            .find_map(|(character, value)| (code == *value).then_some(*character))
                            .ok_or_else(|| format!("Unknown Morse sequence: {code}"))
                    })
                    .collect::<Result<String, _>>()
            })
            .collect::<Result<Vec<_>, _>>()
            .map(|words| words.join(" "));
    }
    input
        .split_whitespace()
        .map(|word| {
            word.chars()
                .map(|character| {
                    MORSE
                        .iter()
                        .find_map(|(letter, code)| {
                            (*letter == character.to_ascii_uppercase()).then_some(*code)
                        })
                        .ok_or_else(|| format!("No Morse mapping for {character:?}."))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|letters| letters.join(" "))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|words| words.join(" / "))
}

fn phonetic(input: &str) -> String {
    let letters = [
        "Alfa", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India",
        "Juliett", "Kilo", "Lima", "Mike", "November", "Oscar", "Papa", "Quebec", "Romeo",
        "Sierra", "Tango", "Uniform", "Victor", "Whiskey", "X-ray", "Yankee", "Zulu",
    ];
    let digits = [
        "Zero", "Wun", "Too", "Tree", "Fower", "Fife", "Six", "Seven", "Ait", "Niner",
    ];
    input
        .split_whitespace()
        .map(|word| {
            word.chars()
                .map(|ch| {
                    let upper = ch.to_ascii_uppercase();
                    if upper.is_ascii_uppercase() {
                        letters[upper as usize - 'A' as usize].to_owned()
                    } else if ch.is_ascii_digit() {
                        digits[ch as usize - '0' as usize].to_owned()
                    } else {
                        ch.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

fn diff(before: &str, after: &str) -> String {
    if before == after {
        return "The texts are identical.".into();
    }
    let delta = TextDiff::configure()
        .algorithm(Algorithm::Patience)
        .timeout(Duration::from_millis(100))
        .diff_lines(before, after);
    let mut output = String::new();
    let mut omitted = 0;
    for change in delta.iter_all_changes() {
        if output.len() > 160_000 {
            output.push_str("\n[Output limited to 160,000 bytes]\n");
            break;
        }
        if change.tag() == ChangeTag::Equal {
            omitted += 1;
            continue;
        }
        if omitted > 0 {
            writeln!(&mut output, "  … {omitted} unchanged line(s)").unwrap();
            omitted = 0;
        }
        let mark = if change.tag() == ChangeTag::Insert {
            "+"
        } else {
            "−"
        };
        let value = change.value().trim_end_matches(['\n', '\r']);
        writeln!(&mut output, "{mark} {value}").unwrap();
        if change.missing_newline() {
            output.push_str("  [No newline at end]\n");
        }
    }
    if omitted > 0 {
        writeln!(&mut output, "  … {omitted} unchanged line(s)").unwrap();
    }
    output
}

pub fn password(length: &str, symbols: bool) -> Result<String, String> {
    let length = positive_integer(length, 128, "Password length")?;
    if length < 12 {
        return Err("Choose at least 12 characters.".into());
    }
    let pool: &[u8] = if symbols {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!@#$%&*+-=?"
    } else {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
    };
    let accepted = 256 - 256 % pool.len();
    let mut value = String::with_capacity(length as usize);
    while value.len() < length as usize {
        let mut bytes = [0_u8; 128];
        getrandom::fill(&mut bytes).map_err(|_| "System randomness is unavailable.")?;
        for byte in bytes {
            if (byte as usize) < accepted {
                value.push(pool[byte as usize % pool.len()] as char);
                if value.len() == length as usize {
                    break;
                }
            }
        }
    }
    Ok(value)
}

fn number(value: &str, label: &str) -> Result<f64, String> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(|| format!("{label} must be greater than zero."))
}

fn line_height(size: &str, factor: &str) -> Result<String, String> {
    let size = number(size, "Font size")?;
    let factor = number(factor, "Line-height multiplier")?;
    let pixels = size * factor;
    if !pixels.is_finite() || pixels > 1_000_000.0 {
        return Err("Line height exceeds the supported range.".into());
    }
    let rounded = format!("{pixels:.9e}").parse::<f64>().unwrap_or(pixels);
    Ok(format!(
        "{rounded} px\n\nfont-size: {size}px;\nline-height: {factor};"
    ))
}

fn paper(name: &str) -> Result<String, String> {
    let name = name.trim().to_ascii_uppercase();
    let series = [
        (841.0, 1189.0),
        (594.0, 841.0),
        (420.0, 594.0),
        (297.0, 420.0),
        (210.0, 297.0),
        (148.0, 210.0),
        (105.0, 148.0),
        (74.0, 105.0),
        (52.0, 74.0),
        (37.0, 52.0),
        (26.0, 37.0),
    ];
    let (width, height) = match name.as_str() {
        "LETTER" | "US LETTER" => (215.9, 279.4),
        "LEGAL" | "US LEGAL" => (215.9, 355.6),
        "TABLOID" => (279.4, 431.8),
        "LEDGER" => (431.8, 279.4),
        _ => name
            .strip_prefix('A')
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| series.get(n))
            .copied()
            .ok_or("Choose A0–A10, Letter, Legal, Tabloid or Ledger.")?,
    };
    Ok(format!(
        "{name}\n{width} × {height} mm\n{:.2} × {:.2} in",
        width / 25.4,
        height / 25.4
    ))
}

fn tc_frames(value: &str, fps: i64) -> Result<i64, String> {
    let digits = value
        .split(':')
        .map(str::parse::<i64>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Use hours:minutes:seconds:frames.")?;
    let &[hour, minute, second, frame] = digits.as_slice() else {
        return Err("Use hours:minutes:seconds:frames.".into());
    };
    if !(0..=9999).contains(&hour)
        || !(0..60).contains(&minute)
        || !(0..60).contains(&second)
        || !(0..fps).contains(&frame)
    {
        return Err("A timecode field is out of range for this frame rate.".into());
    }
    Ok(((hour * 60 + minute) * 60 + second) * fps + frame)
}

fn timecode(input: &str, fps: &str) -> Result<String, String> {
    let fps = i64::from(positive_integer(fps, 120, "Frame rate")?);
    let (left, right, sign) = if let Some((a, b)) = input.split_once('+') {
        (a, b, 1)
    } else if let Some((a, b)) = input.split_once(['-', '−']) {
        (a, b, -1)
    } else {
        return Err("Enter two timecodes separated by + or − (hyphen).".into());
    };
    let result = tc_frames(left.trim(), fps)? + sign * tc_frames(right.trim(), fps)?;
    let frames = result.abs();
    let secs = frames / fps;
    let sign = if result < 0 { "-" } else { "" };
    Ok(format!(
        "{sign}{:02}:{:02}:{:02}:{:02}\n{result} frame(s) at {fps} fps",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        frames % fps
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_new_text_operations() {
        assert_eq!(
            morse("SOS @ 2", false).unwrap(),
            "... --- ... / .--.-. / ..---"
        );
        assert_eq!(
            morse("… .-.", true).unwrap_err(),
            "Unknown Morse sequence: …"
        );
        assert_eq!(morse("··· --- ··· / ..---", true).unwrap(), "SOS 2");
        assert_eq!(phonetic("AX 39"), "Alfa X-ray / Tree Niner");
        assert!(diff("first line\nold\n", "first line\nnew\n").contains("− old\n+ new"));
        assert_eq!(diff("é", "é"), "The texts are identical.");
        let secret = password("24", true).unwrap();
        assert_eq!(secret.len(), 24);
        assert!(password("2", true).is_err());
        assert!(paper("a4").unwrap().contains("210 × 297 mm"));
        assert!(line_height("16", "1.5").unwrap().starts_with("24 px"));
        assert!(
            timecode("00:00:59:29 + 00:00:00:01", "30")
                .unwrap()
                .starts_with("00:01:00:00")
        );
        assert!(timecode("00:00:00:30 + 00:00:01:00", "30").is_err());
    }
}
