use csv::{ReaderBuilder, Terminator, WriterBuilder};
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::{collections::HashSet, fmt};

const MAX_COLUMNS: usize = 256;
const MAX_ROWS: usize = 10_000;
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

pub fn convert(input: &str, mode: usize) -> Result<String, String> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    match mode {
        0 => to_json(input, b','),
        1 => from_json(input, b','),
        2 => to_json(input, b'\t'),
        3 => from_json(input, b'\t'),
        _ => Err("Choose a conversion direction.".into()),
    }
}

fn to_json(input: &str, delimiter: u8) -> Result<String, String> {
    let mut reader = ReaderBuilder::new()
        .delimiter(delimiter)
        .from_reader(input.as_bytes());
    let headers = reader.headers().map_err(csv_error)?.clone();
    if headers.is_empty() || headers.len() > MAX_COLUMNS {
        return Err("Provide a header row with 1–256 columns.".into());
    }
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|key| key.trim().is_empty() || !seen.insert(key))
    {
        return Err("Column names must be nonblank and unique.".into());
    }
    let keys: Vec<_> = headers
        .iter()
        .map(|key| serde_json::to_string(key).unwrap())
        .collect();
    let mut output = String::from("[");
    let mut row = csv::StringRecord::new();
    let mut count = 0;
    while reader.read_record(&mut row).map_err(csv_error)? {
        count += 1;
        if count > MAX_ROWS {
            return Err("Convert up to 10,000 rows at a time.".into());
        }
        output.push_str(if count == 1 { "\n  {" } else { ",\n  {" });
        for (index, (key, cell)) in keys.iter().zip(row.iter()).enumerate() {
            if index > 0 {
                output.push_str(", ");
            }
            output.push_str(key);
            output.push_str(": ");
            output.push_str(&serde_json::to_string(cell).unwrap());
        }
        output.push('}');
        if output.len() > MAX_OUTPUT_BYTES - 3 {
            return Err("The conversion would exceed 1 MiB of output.".into());
        }
    }
    output.push_str(if count == 0 { "]" } else { "\n]\n" });
    Ok(output)
}

fn csv_error(error: csv::Error) -> String {
    error.position().map_or_else(
        || "Could not read the table.".into(),
        |position| {
            format!(
                "Check the table near line {}. Each row must match the header width.",
                position.line()
            )
        },
    )
}

struct Row<'a>(Vec<(String, &'a RawValue)>);

impl<'de> Deserialize<'de> for Row<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = Row<'de>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object with named columns")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut fields = Vec::new();
                while let Some((key, value)) = map.next_entry()? {
                    fields.push((key, value));
                }
                Ok(Row(fields))
            }
        }
        deserializer.deserialize_map(Fields)
    }
}

fn from_json(input: &str, delimiter: u8) -> Result<String, String> {
    let rows: Vec<Row<'_>> = serde_json::from_str(input).map_err(|error| {
        format!(
            "Enter a JSON array of objects. Check line {}, column {}.",
            error.line(),
            error.column()
        )
    })?;
    let Some(Row(first)) = rows.first() else {
        return Err("Provide at least one JSON object to name the columns.".into());
    };
    if rows.len() > MAX_ROWS || !(1..=MAX_COLUMNS).contains(&first.len()) {
        return Err("Convert up to 10,000 rows and 1–256 columns at a time.".into());
    }
    let mut columns = std::collections::HashMap::new();
    for (index, (key, _)) in first.iter().enumerate() {
        if key.trim().is_empty() || columns.insert(key.as_str(), index).is_some() {
            return Err("Column names must be nonblank and unique.".into());
        }
    }
    let mut writer = WriterBuilder::new()
        .delimiter(delimiter)
        .terminator(Terminator::CRLF)
        .from_writer(Vec::new());
    let write_error = |_| "Could not write the table.".to_owned();
    writer
        .write_record(first.iter().map(|(key, _)| key))
        .map_err(write_error)?;
    let mut fields = vec![None; first.len()];
    for Row(row) in &rows {
        let column_error = "Every JSON object must contain the same unique keys.";
        if row.len() != first.len() {
            return Err(column_error.into());
        }
        for (key, value) in row {
            let index = *columns.get(key.as_str()).ok_or(column_error)?;
            if fields[index].replace(value.get()).is_some() {
                return Err(column_error.into());
            }
        }
        let values = fields.iter_mut().map(|value| scalar(value.take().unwrap()));
        let values = values.collect::<Result<Vec<_>, _>>()?;
        writer
            .write_record(values.iter().map(|value| value.as_bytes()))
            .map_err(write_error)?;
    }
    let bytes = writer
        .into_inner()
        .map_err(|_| "Could not write the table.")?;
    String::from_utf8(bytes).map_err(|_| "Could not encode the table as UTF-8.".into())
}

fn scalar(raw: &str) -> Result<std::borrow::Cow<'_, str>, &'static str> {
    match raw.as_bytes()[0] {
        b'"' => serde_json::from_str::<String>(raw)
            .map(Into::into)
            .map_err(|_| "Could not decode a JSON string."),
        b'[' | b'{' => Err("Table cells must be strings, numbers, booleans or null."),
        b'n' => Ok("".into()),
        _ => Ok(raw.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::convert;

    #[test]
    fn preserves_quoted_cells_column_order_and_numeric_spelling() {
        let csv = "\u{feff}ID,message,blank\r\n000123,\"Hi, \"\"friend\"\"\r\nAgain\",\r\n";
        let json = convert(csv, 0).unwrap();
        assert_eq!(
            convert(&json, 1).unwrap(),
            csv.trim_start_matches('\u{feff}')
        );
        let numbers = r#"[{"z":9007199254740993123456789,"a":1.23000000000000004e+900},{"a":null,"z":false}]"#;
        assert_eq!(
            convert(numbers, 3).unwrap(),
            "z\ta\r\n9007199254740993123456789\t1.23000000000000004e+900\r\nfalse\t\r\n"
        );
        assert!(
            convert("x\ty\n0005\ttrue", 2)
                .unwrap()
                .contains(r#"{"x": "0005", "y": "true"}"#)
        );
    }

    #[test]
    fn rejects_ambiguous_shapes() {
        for input in ["", "x,x\na,b", "x, \na,b", "x,y\na"] {
            assert!(convert(input, 0).is_err(), "{input:?}");
        }
        for input in [
            "[{}]",
            r#"[{"x":1,"x":2}]"#,
            r#"[{"x":1},{"y":2}]"#,
            r#"[{"x":[]}]"#,
        ] {
            assert!(convert(input, 1).is_err(), "{input:?}");
        }
    }
}
