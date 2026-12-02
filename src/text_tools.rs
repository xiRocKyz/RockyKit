use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256, Sha512};
use std::fmt::Write;

pub fn render(id: &str, input: &str, secondary: &str, mode: usize) -> Result<String, String> {
    match id {
        "url-codec" => url(input, mode),
        "text-hash" => Ok(match mode {
            0 => hex(&Sha256::digest(input)),
            _ => hex(&Sha512::digest(input)),
        }),
        "regex" => regex_matches(input, secondary, mode == 1),
        "colour-convert" => colour(input),
        "units" => convert_units(input),
        "jwt-decode" => jwt(input),
        _ => crate::text_more::render(id, input, secondary, mode),
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}

fn url(input: &str, mode: usize) -> Result<String, String> {
    let form = mode >= 2;
    if mode % 2 == 0 {
        let mut output = String::new();
        for byte in input.bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                output.push(char::from(byte));
            } else if form && byte == b' ' {
                output.push('+');
            } else {
                write!(output, "%{byte:02X}").unwrap();
            }
        }
        return Ok(output);
    }

    let invalid = "Each percent escape must contain two hexadecimal digits.";
    let mut output = Vec::with_capacity(input.len());
    let mut bytes = input.bytes();
    while let Some(byte) = bytes.next() {
        match byte {
            b'%' => {
                let high = bytes
                    .next()
                    .and_then(|byte| char::from(byte).to_digit(16))
                    .ok_or(invalid)?;
                let low = bytes
                    .next()
                    .and_then(|byte| char::from(byte).to_digit(16))
                    .ok_or(invalid)?;
                output.push((high * 16 + low) as u8);
            }
            b'+' if form => output.push(b' '),
            _ => output.push(byte),
        }
    }
    String::from_utf8(output).map_err(|_| "The decoded bytes are not valid UTF-8.".into())
}

fn regex_matches(input: &str, pattern: &str, ignore_case: bool) -> Result<String, String> {
    if pattern.is_empty() {
        return Ok("Enter a regular expression.".into());
    }
    if pattern.len() > 4096 {
        return Err("The pattern exceeds 4096 bytes.".into());
    }
    let regex = regex::RegexBuilder::new(pattern)
        .case_insensitive(ignore_case)
        .size_limit(512 * 1024)
        .dfa_size_limit(1024 * 1024)
        .build()
        .map_err(|err| err.to_string())?;
    let mut rows = String::new();
    let mut count = 0;
    for found in regex.find_iter(input).take(201) {
        count += 1;
        if count > 200 {
            break;
        }
        let mut chars = found.as_str().chars();
        let sample: String = chars.by_ref().take(120).collect();
        writeln!(
            rows,
            "[{}..{}] {:?}{}",
            found.start(),
            found.end(),
            sample,
            if chars.next().is_some() { "…" } else { "" }
        )
        .unwrap();
    }
    match count {
        0 => Ok("No matches.".into()),
        201 => Ok(format!("First 200 matches · UTF-8 byte offsets\n\n{rows}")),
        _ => Ok(format!("{count} match(es) · UTF-8 byte offsets\n\n{rows}")),
    }
}

pub fn uuid() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "System randomness is unavailable.")?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let mut value = String::with_capacity(36);
    for (i, byte) in bytes.into_iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            value.push('-');
        }
        write!(value, "{byte:02x}").unwrap();
    }
    Ok(value)
}

fn jwt(token: &str) -> Result<String, String> {
    let mut segments = token.trim().split('.');
    let header = segments.next().ok_or("Missing JWT header.")?;
    let payload = segments.next().ok_or("Missing JWT payload.")?;
    if segments.next().is_none() || segments.next().is_some() {
        return Err("Enter a three-part JWT.".into());
    }
    let decode = |segment: &str| {
        let bytes = URL_SAFE_NO_PAD
            .decode(segment)
            .map_err(|_| "Invalid JWT Base64URL segment.")?;
        let json = std::str::from_utf8(&bytes).map_err(|_| "JWT data is not valid UTF-8.")?;
        crate::tools::format_json(json, false)
    };
    Ok(format!(
        "Decoded data · signature unverified\n\nHEADER\n{}\n\nPAYLOAD\n{}",
        decode(header)?,
        decode(payload)?
    ))
}

fn colour(input: &str) -> Result<String, String> {
    let input = input.trim();
    let values = if let Some(hex) = input.strip_prefix('#') {
        if hex.len() == 3 && hex.bytes().all(|c| c.is_ascii_hexdigit()) {
            let expanded = hex.chars().flat_map(|c| [c, c]).collect::<String>();
            crate::tools::rgb(&format!("#{expanded}"))?
        } else {
            crate::tools::rgb(input)?
        }
    } else {
        let channels = input
            .strip_prefix("rgb(")
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(input);
        let values = channels
            .split(',')
            .map(|s| s.trim().parse::<u8>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "Enter #RGB, #RRGGBB or RGB channels from 0 to 255.")?;
        values.try_into().map_err(|_| "Enter three RGB channels.")?
    };
    let [red, green, blue] = values;
    let (hue, saturation, light) = rgb_to_hsl(values);
    Ok(format!(
        "#{red:02X}{green:02X}{blue:02X}\nrgb({red}, {green}, {blue})\nhsl({:.1} {:.1}% {:.1}%)",
        hue,
        100.0 * saturation,
        100.0 * light
    ))
}

pub fn rgb_to_hsl(values: [u8; 3]) -> (f64, f64, f64) {
    let [r, g, b] = values.map(|v| f64::from(v) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let light = (max + min) / 2.0;
    let (hue, saturation) = if delta == 0.0 {
        (0.0, 0.0)
    } else {
        let hue = if max == r {
            (g - b) / delta
        } else if max == g {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        (
            (hue * 60.0).rem_euclid(360.0),
            delta / (1.0 - (2.0 * light - 1.0).abs()),
        )
    };
    (hue, saturation, light)
}

// Units store their family, multiplier and offset to that family's reference value.
fn unit(name: &str) -> Option<(&'static str, f64, f64)> {
    let (family, factor) = match name {
        "mm" => ("length", 0.001),
        "cm" => ("length", 0.01),
        "m" => ("length", 1.0),
        "km" => ("length", 1000.0),
        "in" => ("length", 0.0254),
        "ft" => ("length", 0.3048),
        "yd" => ("length", 0.9144),
        "mi" => ("length", 1609.344),
        "mg" => ("mass", 0.000001),
        "g" => ("mass", 0.001),
        "kg" => ("mass", 1.0),
        "oz" => ("mass", 0.028349523125),
        "lb" => ("mass", 0.45359237),
        "ml" => ("volume", 0.001),
        "l" => ("volume", 1.0),
        "usgal" => ("volume", 3.785411784),
        "m/s" => ("speed", 1.0),
        "km/h" => ("speed", 1.0 / 3.6),
        "mph" => ("speed", 0.44704),
        "s" => ("time", 1.0),
        "min" => ("time", 60.0),
        "h" => ("time", 3600.0),
        "d" => ("time", 86400.0),
        "k" => ("temperature", 1.0),
        "c" | "°c" => return Some(("temperature", 1.0, 273.15)),
        "f" | "°f" => return Some(("temperature", 5.0 / 9.0, 255.3722222222222)),
        _ => return None,
    };
    Some((family, factor, 0.0))
}

fn convert_units(input: &str) -> Result<String, String> {
    let mut parts = input.split_whitespace();
    let (Some(value), Some(from), Some("to"), Some(to), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return Err("Use a value and two units, for example 25 km to mi.".into());
    };
    let value = value.parse::<f64>().map_err(|_| "Enter a numeric value.")?;
    let units = "Try mm, cm, m, km, in, ft, yd, mi, mg, g, kg, oz, lb, ml, l, usgal, m/s, km/h, mph, s, min, h, d, C, F or K.";
    let (family, factor, shift) = unit(&from.to_ascii_lowercase()).ok_or(units)?;
    let (target_family, target_factor, target_shift) =
        unit(&to.to_ascii_lowercase()).ok_or(units)?;
    if family != target_family {
        return Err("Choose units of the same kind.".into());
    }
    let result = (value * factor + shift - target_shift) / target_factor;
    if !result.is_finite() {
        return Err("The value is outside the supported range.".into());
    }
    let rounded = format!("{result:.9e}").parse::<f64>().unwrap_or(result);
    Ok(format!("{rounded} {to}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_text_tools_handle_representative_inputs() {
        assert_eq!(url("a+ 🌋", 0).unwrap(), "a%2B%20%F0%9F%8C%8B");
        assert_eq!(url("a%2B+%F0%9F%8C%8B", 3).unwrap(), "a+ 🌋");
        assert!(url("%FF", 1).is_err());
        assert!(url("%2", 1).is_err());
        assert_eq!(
            render("text-hash", "abc", "", 0).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(render("text-hash", "abc", "", 1).unwrap().len(), 128);
        assert!(
            regex_matches("éDOG", "dog", true)
                .unwrap()
                .contains("[2..5]")
        );
        assert!(regex_matches("abc", "(", false).is_err());
        assert_eq!(
            colour("rgb(255, 0, 0)").unwrap(),
            "#FF0000\nrgb(255, 0, 0)\nhsl(0.0 100.0% 50.0%)"
        );
        assert!(colour("#xyz").is_err());
        assert_eq!(convert_units("0 C to F").unwrap(), "32 F");
        assert!(convert_units("1 kg to km").is_err());
        let token = format!(
            "{}.{}.sig",
            URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256"}"#),
            URL_SAFE_NO_PAD.encode(r#"{"sub":"sample"}"#)
        );
        assert!(jwt(&token).unwrap().contains("signature unverified"));
        assert!(jwt("bad...extra").is_err());
        let a = uuid().unwrap();
        assert_eq!(a.len(), 36);
        assert_eq!(a.as_bytes()[14], b'4');
        assert!(b"89ab".contains(&a.as_bytes()[19]));
        assert_ne!(a, uuid().unwrap());
    }
}
