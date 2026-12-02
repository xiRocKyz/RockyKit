use std::{collections::BTreeSet, fmt::Write};

const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];
const WEEKDAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];

struct Field {
    label: &'static str,
    min: u8,
    max: u8,
    aliases: &'static [&'static str],
}

const FIELDS: [Field; 5] = [
    Field {
        label: "Minute",
        min: 0,
        max: 59,
        aliases: &[],
    },
    Field {
        label: "Hour",
        min: 0,
        max: 23,
        aliases: &[],
    },
    Field {
        label: "Day of month",
        min: 1,
        max: 31,
        aliases: &[],
    },
    Field {
        label: "Month",
        min: 1,
        max: 12,
        aliases: &MONTHS,
    },
    Field {
        label: "Day of week",
        min: 0,
        max: 7,
        aliases: &WEEKDAYS,
    },
];

fn number(token: &str) -> Option<u8> {
    if token.is_empty() || !token.bytes().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    token.parse::<u8>().ok()
}

impl Field {
    fn endpoint(&self, value: &str) -> Option<u8> {
        number(value)
            .filter(|n| (self.min..=self.max).contains(n))
            .or_else(|| {
                self.aliases
                    .iter()
                    .position(|&alias| alias == value)
                    .map(|n| self.min + n as u8)
            })
    }

    fn expand(&self, token: &str) -> Result<BTreeSet<u8>, String> {
        let error = || {
            format!(
                "{} must use values from {} to {}, lists, ranges or steps.",
                self.label, self.min, self.max
            )
        };
        let mut values = BTreeSet::new();
        for part in token.split(',') {
            let (range, step) = part.split_once('/').unwrap_or((part, "1"));
            let step = number(step).filter(|&step| step > 0).ok_or_else(error)?;
            let (first, last) = if range == "*" {
                (self.min, self.max)
            } else if let Some((first, last)) = range.split_once('-') {
                (
                    self.endpoint(first).ok_or_else(error)?,
                    self.endpoint(last).ok_or_else(error)?,
                )
            } else {
                if part.contains('/') {
                    return Err(format!("{} steps must follow a range or *.", self.label));
                }
                let endpoint = self.endpoint(range).ok_or_else(error)?;
                (endpoint, endpoint)
            };
            if first > last {
                return Err(format!("{} ranges must be in ascending order.", self.label));
            }
            values.extend((first..=last).step_by(usize::from(step)).map(|n| {
                if self.label == "Day of week" && n == 7 {
                    0
                } else {
                    n
                }
            }));
        }
        Ok(values)
    }

    fn names(&self, values: &BTreeSet<u8>) -> String {
        values
            .iter()
            .map(|&value| {
                self.aliases
                    .get((value - self.min) as usize)
                    .map_or_else(|| value.to_string(), |&name| name.to_owned())
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

pub fn render(input: &str, mode: usize) -> Result<String, String> {
    let input = input.trim();
    if input.len() > 512 {
        return Err("Enter a five-field cron expression up to 512 bytes.".into());
    }
    let input = input.to_ascii_uppercase();
    let input = match input.as_str() {
        "@YEARLY" | "@ANNUALLY" => "0 0 1 1 *",
        "@MONTHLY" => "0 0 1 * *",
        "@WEEKLY" => "0 0 * * 0",
        "@DAILY" | "@MIDNIGHT" => "0 0 * * *",
        "@HOURLY" => "0 * * * *",
        other => other,
    };
    let parts: Vec<_> = if input.contains('|') {
        input.split('|').map(str::trim).collect()
    } else {
        input.split_whitespace().collect()
    };
    let [_, _, dom, _, dow] = parts.as_slice() else {
        return Err("Enter minute, hour, day of month, month and day of week.".into());
    };
    let mut report = parts.join(" ");
    let mut details = String::new();
    for (field, value) in FIELDS.iter().zip(parts.iter()) {
        let values = field.expand(value)?;
        if mode == 1 {
            let pattern = if *value == "*" {
                "Any".into()
            } else {
                field.names(&values)
            };
            writeln!(details, "{}: {pattern}", field.label).unwrap();
        }
    }
    match mode {
        0 => Ok(report),
        1 => {
            let both = dom.starts_with('*') || dow.starts_with('*');
            let rule = if both {
                "Both day fields must match."
            } else {
                "Either day field can match."
            };
            write!(
                report,
                "\n\n{details}\n{rule} The minute, hour and month must also match."
            )
            .unwrap();
            Ok(report)
        }
        _ => Err("Choose Build or Explain.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_explains_cron_fields() {
        assert_eq!(
            render("*/15 | 9-11 | * | jan-mar | MON-FRI", 0).unwrap(),
            "*/15 9-11 * JAN-MAR MON-FRI"
        );
        let detail = render("*/15 9-11 1,15 JAN-MAR MON-FRI", 1).unwrap();
        assert!(detail.contains("Minute: 0, 15, 30, 45"));
        assert!(detail.contains("Month: JAN, FEB, MAR"));
        assert!(detail.contains("Either day field"));
        let weekday = render("0 9 */2 * 5,7", 1).unwrap();
        assert!(weekday.contains("Day of week: SUN, FRI"));
        assert!(weekday.contains("Both day fields"));
        assert_eq!(render("@daily", 0).unwrap(), "0 0 * * *");
        for invalid in [
            "*/0 * * * *",
            "0 24 * * *",
            "0 0 * * FRI-MON",
            "0 0 * *",
            "0 9 * * * echo",
            "* | | * | * | *",
        ] {
            assert!(render(invalid, 0).is_err(), "{invalid}");
        }
    }
}
