use crate::tools::rgb;
use chrono::{DateTime, Datelike, FixedOffset, TimeDelta, Utc};

pub fn render(id: &str, input: &str, option: &str, mode: usize) -> Result<String, String> {
    match id {
        "science" => science(input),
        "time-convert" => time(input, option, mode),
        "braille" => braille(input),
        "http-status" => status(input),
        "meta-tags" => meta(input, option),
        "gradient" => gradient(input, option, mode),
        "palette" => palette(input, mode),
        _ => crate::text_formats::render(id, input, option, mode),
    }
}

fn science(input: &str) -> Result<String, String> {
    let input = input.trim();
    if input.is_empty() || input.len() > 1024 {
        return Err("Enter an expression up to 1024 bytes.".into());
    }
    let value =
        exmex::eval_str::<f64>(input).map_err(|err| format!("Invalid expression. {err}"))?;
    if !value.is_finite() {
        return Err("The expression did not produce a finite number.".into());
    }
    Ok(value.to_string())
}

fn utc_offset(value: &str) -> Result<FixedOffset, String> {
    let value = value.trim();
    if value == "Z" {
        return Ok(FixedOffset::east_opt(0).expect("zero UTC offset"));
    }
    let error = "Enter Z or a UTC offset such as +03:00 or -05:30.";
    let [sign @ (b'+' | b'-'), h1, h2, b':', m1, m2] = *value.as_bytes() else {
        return Err(error.into());
    };
    if ![h1, h2, m1, m2].iter().all(u8::is_ascii_digit) {
        return Err(error.into());
    }
    let hours = i32::from((h1 - b'0') * 10 + h2 - b'0');
    let minutes = i32::from((m1 - b'0') * 10 + m2 - b'0');
    if hours > 23 || minutes > 59 {
        return Err(error.into());
    }
    let seconds = hours * 3600 + minutes * 60;
    FixedOffset::east_opt(if sign == b'-' { -seconds } else { seconds }).ok_or_else(|| error.into())
}

fn parse_date(value: &str) -> Result<DateTime<Utc>, String> {
    let date = DateTime::parse_from_rfc3339(value.trim())
        .map_err(|_| "Enter an RFC 3339 date with an offset, such as 2026-01-01T12:00:00Z.")?;
    if date.timestamp_subsec_nanos() >= 1_000_000_000 {
        return Err("Use a date outside a leap second.".into());
    }
    Ok(date.to_utc())
}

fn integer_time(value: &str) -> Result<i64, String> {
    value
        .trim()
        .parse()
        .map_err(|_| "Enter a whole number within the signed 64-bit range.".into())
}

fn time(input: &str, option: &str, mode: usize) -> Result<String, String> {
    let offset = utc_offset(option)?;
    let utc = match mode {
        0 => DateTime::from_timestamp(integer_time(input)?, 0),
        1 => DateTime::from_timestamp_millis(integer_time(input)?),
        2 => Some(parse_date(input)?),
        3 => {
            let (date, delta) = input
                .split_once('|')
                .ok_or("Separate the date and whole seconds with |.")?;
            let date = parse_date(date)?;
            TimeDelta::try_seconds(integer_time(delta)?)
                .and_then(|delta| date.checked_add_signed(delta))
        }
        _ => return Err("Choose a time conversion.".into()),
    }
    .ok_or("The date falls outside the supported range.")?;
    utc.naive_utc()
        .checked_add_offset(offset)
        .filter(|local| (0..=9999).contains(&local.year()))
        .ok_or("The date with the target offset must be in years 0000–9999.")?;
    Ok(format!(
        "{}\nUnix seconds (rounded down) {}\nUnix milliseconds (rounded down) {}",
        utc.with_timezone(&offset).to_rfc3339(),
        utc.timestamp(),
        utc.timestamp_millis(),
    ))
}

fn braille(input: &str) -> Result<String, String> {
    const LETTERS: [char; 26] = [
        '⠁', '⠃', '⠉', '⠙', '⠑', '⠋', '⠛', '⠓', '⠊', '⠚', '⠅', '⠇', '⠍', '⠝', '⠕', '⠏', '⠟', '⠗',
        '⠎', '⠞', '⠥', '⠧', '⠺', '⠭', '⠽', '⠵',
    ];
    let mut result = String::new();
    let mut number = false;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch.is_ascii_digit() {
            if !number {
                result.push('⠼');
            }
            result.push(LETTERS[((ch as u8 - b'0' + 9) % 10) as usize]);
            number = true;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            if ch.is_ascii_uppercase() {
                result.push('⠠');
            } else if number && ch <= 'j' {
                result.push('⠰');
            }
            result.push(LETTERS[(ch.to_ascii_lowercase() as u8 - b'a') as usize]);
        } else {
            let symbol = match ch {
                '.' => '⠲',
                ',' => '⠂',
                '!' => '⠖',
                '?' => '⠦',
                ';' => '⠆',
                ':' => '⠒',
                '-' => '⠤',
                '\'' => '⠄',
                ' ' | '\t' | '\n' | '\r' => ch,
                _ => {
                    return Err(format!(
                        "Unsupported character {ch:?}. Use ASCII letters, digits or . , ! ? ; : - '."
                    ));
                }
            };
            result.push(symbol);
            if number && matches!(ch, '.' | ',') && chars.peek().is_some_and(char::is_ascii_digit) {
                continue;
            }
        }
        number = false;
    }
    Ok(result)
}

fn status(input: &str) -> Result<String, String> {
    const CODES: &str = include_str!("../assets/http-status.tsv");
    let query = input.trim().to_ascii_lowercase();
    if query.len() > 200 {
        return Err("Enter up to 200 bytes of search text.".into());
    }
    let numeric = !query.is_empty() && query.bytes().all(|b| b.is_ascii_digit());
    let rows = CODES
        .lines()
        .filter_map(|row| {
            let mut fields = row.split('\t');
            let (code, description, reference) = (fields.next()?, fields.next()?, fields.next()?);
            let matches = if numeric {
                code == query
            } else {
                description.to_ascii_lowercase().contains(&query)
            };
            matches.then(|| format!("{code} {description}\n    {reference}"))
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        return Ok("No permanent IANA status codes match.".into());
    }
    Ok(rows.join("\n\n"))
}

fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        escaped.push_str(match ch {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' => "&quot;",
            '\'' => "&#39;",
            _ => {
                escaped.push(ch);
                continue;
            }
        });
    }
    escaped
}

fn meta(title: &str, description: &str) -> Result<String, String> {
    let (title, description) = (title.trim(), description.trim());
    if title.is_empty() || title.len() > 512 {
        return Err("Enter a title up to 512 bytes.".into());
    }
    if description.is_empty() || description.encode_utf16().count() > 2048 {
        return Err("Enter a description up to 2,048 UTF-16 units.".into());
    }
    let (title, description) = (escape_html(title), escape_html(description));
    Ok(format!(
        "<title>{title}</title>\n<meta name=\"description\" content=\"{description}\">\n<meta property=\"og:title\" content=\"{title}\">\n<meta property=\"og:description\" content=\"{description}\">"
    ))
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn gradient(input: &str, angle: &str, mode: usize) -> Result<String, String> {
    let stops: Vec<_> = input
        .split(|ch: char| ch == ',' || ch.is_whitespace())
        .filter(|stop| !stop.is_empty())
        .take(9)
        .collect();
    if !(2..=8).contains(&stops.len()) {
        return Err("Enter between two and eight hex colours.".into());
    }
    let stops = stops
        .into_iter()
        .map(|stop| rgb(stop).map(hex))
        .collect::<Result<Vec<_>, _>>()?
        .join(", ");
    match mode {
        0 => {
            let angle = angle
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|angle| angle.is_finite())
                .ok_or("Enter a finite angle in degrees.")?;
            Ok(format!(
                "background: linear-gradient({}deg, {stops});",
                angle.rem_euclid(360.0)
            ))
        }
        1 => Ok(format!("background: radial-gradient(circle, {stops});")),
        _ => Err("Choose a gradient type.".into()),
    }
}

fn palette(input: &str, mode: usize) -> Result<String, String> {
    let base = rgb(input)?;
    let (hue, saturation, light) = crate::text_tools::rgb_to_hsl(base);
    let shift = |degrees: f64| {
        let sector = (hue + degrees).rem_euclid(360.0) / 60.0;
        let chroma = (1.0 - (2.0 * light - 1.0).abs()) * saturation;
        let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
        let lift = light - chroma / 2.0;
        let channels = match sector as u8 {
            0 => [chroma, x, 0.0],
            1 => [x, chroma, 0.0],
            2 => [0.0, chroma, x],
            3 => [0.0, x, chroma],
            4 => [x, 0.0, chroma],
            _ => [chroma, 0.0, x],
        };
        channels.map(|channel| (255.0 * (channel + lift)).round() as u8)
    };
    let mix = |towards: u16, percent: u16| {
        base.map(|channel| {
            ((u16::from(channel) * (100 - percent) + towards * percent + 50) / 100) as u8
        })
    };
    let colours = match mode {
        0 => vec![mix(0, 50), mix(0, 25), base, mix(255, 25), mix(255, 50)],
        1 => vec![shift(-30.0), base, shift(30.0)],
        2 => vec![base, shift(180.0)],
        3 => vec![base, shift(120.0), shift(240.0)],
        4 => vec![base, shift(90.0), shift(180.0), shift(270.0)],
        _ => return Err("Choose a palette type.".into()),
    };
    Ok(colours.into_iter().map(hex).collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expressions_and_timestamps_validate_inputs() {
        assert_eq!(science("sqrt(81) + sin(PI / 2)").unwrap(), "10");
        assert!(science("1/0").is_err());
        assert!(science("2 +").is_err());
        assert!(
            time("-1", "-05:30", 1)
                .unwrap()
                .starts_with("1969-12-31T18:29:59.999-05:30")
        );
        assert!(
            time("2024-02-28T23:59:59Z | 2", "Z", 3)
                .unwrap()
                .starts_with("2024-02-29T00:00:01")
        );
        assert!(time("2024-02-30T12:00:00Z", "Z", 2).is_err());
        assert!(time("1", "+24:00", 0).is_err());
        assert!(time("9223372036854775807", "Z", 1).is_err());
    }

    #[test]
    fn text_generators_match_known_values() {
        assert_eq!(braille("A 10a 1.2!").unwrap(), "⠠⠁ ⠼⠁⠚⠰⠁ ⠼⠁⠲⠃⠖");
        assert!(braille("🥁").is_err());
        assert!(status("404").unwrap().starts_with("404 Not Found"));
        assert!(status("too many").unwrap().starts_with("429"));
        assert!(status("999").unwrap().starts_with("No permanent"));
        let tags = meta("A & B", "One \"<tag>\"").unwrap();
        assert!(tags.contains("<title>A &amp; B</title>"));
        assert!(tags.contains("content=\"One &quot;&lt;tag&gt;&quot;\""));
        assert_eq!(
            gradient("#000000, #ffffff", "-45", 0).unwrap(),
            "background: linear-gradient(315deg, #000000, #FFFFFF);"
        );
        assert_eq!(palette("#FF0000", 2).unwrap(), "#FF0000\n#00FFFF");
        assert_eq!(palette("#FF0000", 1).unwrap(), "#FF0080\n#FF0000\n#FF8000");
        assert_eq!(palette("#FF0000", 3).unwrap(), "#FF0000\n#00FF00\n#0000FF");
    }
}
