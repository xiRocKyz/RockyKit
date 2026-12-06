use std::{
    fmt::Write as _,
    fs::File,
    io::{Read, Write as _},
    path::Path,
};

const PREVIEW_BYTES: u64 = 256;
const MAX_TEXT_BYTES: u64 = 262_144;

pub fn open(path: &Path) -> Result<(File, u64), &'static str> {
    if !path.metadata().is_ok_and(|metadata| metadata.is_file()) {
        return Err("Choose a readable regular file.");
    }
    let file = File::open(path).map_err(|_| "Could not open the selected file.")?;
    let metadata = file
        .metadata()
        .map_err(|_| "Could not read file details.")?;
    if !metadata.is_file() {
        return Err("Choose a regular file.");
    }
    Ok((file, metadata.len()))
}

pub fn inspect(path: &Path) -> Result<String, &'static str> {
    let (file, size) = open(path)?;
    let mut bytes = Vec::with_capacity(PREVIEW_BYTES as usize);
    file.take(PREVIEW_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|_| "Could not read the file header.")?;
    let name = path.file_name().ok_or("Choose a file.")?.to_string_lossy();
    let name: String = name
        .chars()
        .map(|ch| if ch.is_control() { '�' } else { ch })
        .collect();
    let format = signature(&bytes);
    let mut report = format!("{name}\nSize            {size} bytes\nSignature       {format}\n\n");
    if bytes.is_empty() {
        report.push_str("No bytes to display.");
    } else {
        writeln!(&mut report, "First {} bytes · hex and ASCII", bytes.len()).unwrap();
        for (index, row) in bytes.chunks(16).enumerate() {
            write!(&mut report, "{:04X}  ", index * 16).unwrap();
            for byte in row {
                write!(&mut report, "{byte:02X} ").unwrap();
            }
            for _ in row.len()..16 {
                report.push_str("   ");
            }
            report.push(' ');
            for &byte in row {
                report.push(if byte == b' ' || byte.is_ascii_graphic() {
                    char::from(byte)
                } else {
                    '.'
                });
            }
            report.push('\n');
        }
    }
    Ok(report)
}

pub fn read_table(path: &Path) -> Result<String, &'static str> {
    const SIZE_ERROR: &str = "Choose a UTF-8 file up to 65,536 UTF-16 units.";
    let (file, size) = open(path)?;
    if size > MAX_TEXT_BYTES {
        return Err(SIZE_ERROR);
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(MAX_TEXT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Could not read the selected data file.")?;
    if bytes.len() as u64 > MAX_TEXT_BYTES {
        return Err(SIZE_ERROR);
    }
    let mut input =
        String::from_utf8(bytes).map_err(|_| "Choose a UTF-8 CSV, TSV or JSON file.")?;
    if input.starts_with('\u{feff}') {
        input.drain(..'\u{feff}'.len_utf8());
    }
    if input.encode_utf16().count() > 65_536 {
        return Err(SIZE_ERROR);
    }
    Ok(input)
}

pub fn save_text(path: &Path, text: &str) -> Result<(), &'static str> {
    let parent = path.parent().ok_or("Choose a destination folder.")?;
    let mut file =
        tempfile::NamedTempFile::new_in(parent).map_err(|_| "Could not create the output file.")?;
    file.write_all(text.as_bytes())
        .map_err(|_| "Could not write the output file.")?;
    file.persist_noclobber(path).map_err(|error| {
        if error.error.kind() == std::io::ErrorKind::AlreadyExists {
            "Choose a new output filename."
        } else {
            "Could not save the output file."
        }
    })?;
    Ok(())
}

fn signature(bytes: &[u8]) -> &'static str {
    if let Ok(format) = image::guess_format(bytes) {
        return format.to_mime_type();
    }
    match bytes {
        [b'%', b'P', b'D', b'F', b'-', ..] => "application/pdf",
        [b'P', b'K', 3, 4, ..] | [b'P', b'K', 5, 6, ..] | [b'P', b'K', 7, 8, ..] => "ZIP container",
        [0x1f, 0x8b, 8, ..] => "application/gzip",
        [b'7', b'z', 0xbc, 0xaf, 0x27, 0x1c, ..] => "application/x-7z-compressed",
        [0x1a, 0x45, 0xdf, 0xa3, ..] => "EBML container (such as Matroska or WebM)",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "ISO base media container (such as MP4 or MOV)",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'A',
            b'V',
            b'E',
            ..,
        ] => "audio/wav",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'A',
            b'V',
            b'I',
            b' ',
            ..,
        ] => "video/x-msvideo",
        [b'f', b'L', b'a', b'C', ..] => "audio/flac",
        [b'O', b'g', b'g', b'S', 0, ..] => "Ogg container",
        [0, 1, 0, 0, ..] => "font/ttf",
        [b'O', b'T', b'T', b'O', ..] => "font/otf",
        [] => "Empty file",
        _ => "Unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspects_signature_and_only_previews_the_header() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("renamed.bin");
        let mut bytes = vec![b'A'; 256];
        bytes[..7].copy_from_slice(b"%PDF-1.");
        bytes.extend_from_slice(b"PRIVATE BEYOND PREVIEW");
        std::fs::write(&path, bytes).unwrap();
        let report = inspect(&path).unwrap();
        assert!(report.contains("application/pdf"));
        assert!(report.contains("0000  25 50 44 46 2D"));
        assert!(report.contains("00F0"));
        assert!(!report.contains("0100"));
        assert!(!report.contains("PRIVATE"));
        assert_eq!(signature(b"RIFF\0\0\0\0WAVE"), "audio/wav");
        assert!(inspect(directory.path()).is_err());
    }

    #[test]
    fn table_file_import_checks_encoding_and_size() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "\u{feff}name\nRockyKit").unwrap();
        assert_eq!(read_table(file.path()).unwrap(), "name\nRockyKit");
        std::fs::write(file.path(), [0xff]).unwrap();
        assert!(read_table(file.path()).is_err());
        std::fs::write(file.path(), "😀".repeat(32_769)).unwrap();
        assert!(read_table(file.path()).is_err());
        assert!(save_text(file.path(), "Replacement.").is_err());
        assert!(std::fs::metadata(file.path()).unwrap().len() > 12);
    }
}
