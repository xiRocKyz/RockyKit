use std::{
    collections::HashSet,
    fmt::Write as _,
    fs::File,
    io::{Cursor, Read, Seek, SeekFrom, Write as _},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const MAX_SOURCE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_DIRECTORY_BYTES: usize = 4 * 1024 * 1024;
const MAX_ENTRIES: u16 = 4096;

pub fn is_zip_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
}

pub fn create(
    inputs: &[PathBuf],
    output: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(i32),
) -> Result<(), String> {
    if !(1..=crate::exports::MAX_INPUTS).contains(&inputs.len()) {
        return Err("Choose 1–64 files.".into());
    }
    let mut names = HashSet::new();
    let mut entries = Vec::with_capacity(inputs.len());
    let mut total = 0_u64;
    for path in inputs {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.contains(['/', '\\', ':']) && !name.chars().any(char::is_control))
            .ok_or("Choose files with portable filenames.")?;
        if !names.insert(name.to_lowercase()) {
            return Err("Use unique filenames for the top level of the ZIP.".into());
        }
        let (file, size) = crate::local_file::open(path)?;
        total = total
            .checked_add(size)
            .filter(|&sum| sum <= MAX_SOURCE_BYTES)
            .ok_or("ZIP creator accepts up to 2 GiB of files in total.")?;
        entries.push((name, file, size));
    }

    let mut zip =
        ZipWriter::new(File::create(output).map_err(|_| "Could not create the archive.")?);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(3));
    let mut buffer = vec![0; 128 * 1024];
    let mut completed = 0;
    let mut last_progress = 0;
    for (name, file, size) in entries {
        zip.start_file(name, options)
            .map_err(|_| "Could not add a file to the archive.")?;
        let mut reader = file.take(size + 1);
        let mut written = 0;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err("Export cancelled.".into());
            }
            let count = reader
                .read(&mut buffer)
                .map_err(|_| "Could not read a selected file.")?;
            if count == 0 {
                break;
            }
            written += count as u64;
            if written > size {
                return Err("A selected file changed during export. Try again.".into());
            }
            zip.write_all(&buffer[..count])
                .map_err(|_| "Could not write the archive.")?;
            let percent = ((completed + written) * 99 / total.max(1)) as i32;
            if percent > last_progress {
                progress(percent);
                last_progress = percent;
            }
        }
        if written != size {
            return Err("A selected file changed during export. Try again.".into());
        }
        completed += written;
    }
    zip.finish().map_err(|_| "Could not finish the archive.")?;
    Ok(())
}

pub fn inspect(path: &Path) -> Result<String, &'static str> {
    let (mut file, size) = crate::local_file::open(path)?;
    let directory = bounded_directory(&mut file, size)?;
    // Supply only the central directory and its footer. Entry data is never read.
    let zip =
        ZipArchive::new(Cursor::new(directory)).map_err(|_| "Could not read the ZIP directory.")?;
    let mut report = format!(
        "{} entries\n\nBytes         Compressed    Name\n",
        zip.len()
    );
    if zip.has_duplicate_names() {
        report.insert_str(0, "Duplicate entry names reported once.\n");
    }
    for index in 0..zip.len() {
        let entry = zip
            .by_index_data(index)
            .map_err(|_| "Could not read a ZIP entry.")?;
        let name = entry
            .name()
            .map_err(|_| "Could not decode a ZIP entry name.")?;
        let mut name: String = name
            .chars()
            .take(256)
            .map(|c| if c.is_control() { '�' } else { c })
            .collect();
        if entry.encrypted() {
            name.push_str(" [encrypted]");
        }
        writeln!(
            &mut report,
            "{:<13} {:<13} {name}",
            entry.size(),
            entry.compressed_size()
        )
        .unwrap();
        if report.len() > 512 * 1024 {
            report.push_str("\nReport limited to 512 KiB.\n");
            break;
        }
    }
    Ok(report)
}

fn bounded_directory(file: &mut File, size: u64) -> Result<Vec<u8>, &'static str> {
    const FOOTER_BYTES: usize = 22;
    const INVALID: &str = "Could not find a standard single-volume ZIP directory.";
    const READ_ERROR: &str = "Could not read the ZIP directory.";
    let tail_start = size.saturating_sub((FOOTER_BYTES + u16::MAX as usize) as u64);
    let mut tail = vec![0; (size - tail_start) as usize];
    file.seek(SeekFrom::Start(tail_start))
        .map_err(|_| READ_ERROR)?;
    file.read_exact(&mut tail).map_err(|_| READ_ERROR)?;
    let offset = tail
        .windows(FOOTER_BYTES)
        .enumerate()
        .rev()
        .find_map(|(index, footer)| {
            let comment_len = u16::from_le_bytes(footer[20..22].try_into().unwrap());
            (footer.starts_with(b"PK\x05\x06")
                && index + FOOTER_BYTES + usize::from(comment_len) == tail.len())
            .then_some(index)
        })
        .ok_or(INVALID)?;
    let mut footer: [u8; FOOTER_BYTES] = tail[offset..offset + FOOTER_BYTES].try_into().unwrap();
    let entries = u16::from_le_bytes(footer[10..12].try_into().unwrap());
    let length = u32::from_le_bytes(footer[12..16].try_into().unwrap()) as usize;
    let start = u64::from(u32::from_le_bytes(footer[16..20].try_into().unwrap()));
    if footer[4..8] != [0; 4]
        || footer[8..10] != footer[10..12]
        || start + length as u64 != tail_start + offset as u64
    {
        return Err(INVALID);
    }
    if entries > MAX_ENTRIES || length > MAX_DIRECTORY_BYTES {
        return Err("Choose a ZIP with up to 4,096 entries and a 4 MiB directory.");
    }
    let mut directory = vec![0; length];
    file.seek(SeekFrom::Start(start)).map_err(|_| READ_ERROR)?;
    file.read_exact(&mut directory).map_err(|_| READ_ERROR)?;
    footer[16..22].fill(0);
    directory.extend_from_slice(&footer);
    Ok(directory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compresses_and_lists_actual_archive_entries() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("notes.txt");
        let content = "A line of repeated text.\n".repeat(500);
        std::fs::write(&input, &content).unwrap();
        let target = dir.path().join("report.zip");
        create(
            std::slice::from_ref(&input),
            &target,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        let mut zip = ZipArchive::new(File::open(&target).unwrap()).unwrap();
        let mut entry = zip.by_name("notes.txt").unwrap();
        assert!(entry.compressed_size() < entry.size());
        let mut decoded = String::new();
        entry.read_to_string(&mut decoded).unwrap();
        assert_eq!(decoded, content);
        let report = inspect(&target).unwrap();
        assert!(report.contains("notes.txt"));
        assert!(report.contains(&content.len().to_string()));
        assert!(!report.contains("repeated text"));
        assert!(inspect(&input).is_err());
    }
}
