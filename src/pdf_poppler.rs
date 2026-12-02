use crate::{
    exports::{run_process, run_process_bounded},
    pdf,
};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const MAX_PAGES: usize = 64;
const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_REPORT_BYTES: u64 = 1024 * 1024;

fn error(error: impl std::fmt::Display) -> String {
    format!("PDF export failed. {error}")
}

pub fn dimension(value: &str) -> Result<String, String> {
    crate::tools::positive_integer(value, 4096, "Long edge in pixels").map(|n| n.to_string())
}

pub fn render(
    renderer: &Path,
    source: &Path,
    output: &Path,
    page: &str,
    dimension: &str,
    cancel: &AtomicBool,
    deadline: Instant,
) -> Result<(), String> {
    let mut command = Command::new(renderer);
    command
        .args([
            "-f",
            page,
            "-l",
            page,
            "-singlefile",
            "-cropbox",
            "-png",
            "-scale-to",
            dimension,
        ])
        .arg(source)
        .stdout(File::create(output).map_err(error)?);
    run_process(&mut command, output, false, cancel, deadline)
}

fn sibling(renderer: &Path, name: &str) -> PathBuf {
    renderer.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

fn capture(
    program: PathBuf,
    flags: &[&str],
    source: &Path,
    output: &Path,
    cancel: &AtomicBool,
    deadline: Instant,
) -> Result<String, String> {
    let parent = output.parent().ok_or("Invalid output directory.")?;
    let mut captured = tempfile::tempfile_in(parent).map_err(error)?;
    let mut command = Command::new(program);
    command
        .args(flags)
        .arg(source)
        .stdout(captured.try_clone().map_err(error)?);
    run_process(&mut command, output, false, cancel, deadline)?;
    captured.rewind().map_err(error)?;
    let mut bytes = Vec::new();
    captured
        .take(MAX_REPORT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(error)?;
    if bytes.len() as u64 > MAX_REPORT_BYTES {
        return Err("The PDF report exceeded 1 MiB.".into());
    }
    let value = String::from_utf8_lossy(&bytes);
    Ok(value
        .lines()
        .map(|line| {
            line.chars()
                .filter(|c| *c == '\t' || !c.is_control())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

fn page_count(info: &str) -> Result<u32, String> {
    info.lines()
        .find_map(|line| line.strip_prefix("Pages:"))
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|&pages| pages > 0)
        .ok_or_else(|| "Could not determine the PDF page count.".into())
}

pub fn archive(
    renderer: &Path,
    source: &Path,
    output: &Path,
    range: &str,
    size: &str,
    cancel: &AtomicBool,
    mut progress: impl FnMut(i32),
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(600);
    let size = dimension(size)?;
    let info = capture(
        sibling(renderer, "pdfinfo"),
        &[],
        source,
        output,
        cancel,
        deadline,
    )?;
    let pages = pdf::selected_pages(range, page_count(&info)?)?;
    if pages.is_empty() || pages.len() > MAX_PAGES {
        return Err("Select up to 64 pages for each ZIP export.".into());
    }
    let temp = tempfile::NamedTempFile::new_in(output.parent().ok_or("Invalid output directory.")?)
        .map_err(error)?
        .into_temp_path();
    let mut archive = ZipWriter::new(File::create(output).map_err(error)?);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut total = 0;
    let count = pages.len();
    for (index, page) in pages.into_iter().enumerate() {
        render(
            renderer,
            source,
            &temp,
            &page.to_string(),
            &size,
            cancel,
            deadline,
        )?;
        let mut png = File::open(&temp).map_err(error)?;
        let mut header = [0; 8];
        png.read_exact(&mut header)
            .map_err(|_| format!("Page {page} produced no PNG."))?;
        if &header != b"\x89PNG\r\n\x1a\n" {
            return Err(format!("Page {page} produced invalid PNG data."));
        }
        total += png.metadata().map_err(error)?.len();
        if total > MAX_ARCHIVE_BYTES {
            return Err(
                "The rendered pages exceed 256 MiB. Use fewer pages or a smaller size.".into(),
            );
        }
        png.rewind().map_err(error)?;
        archive
            .start_file(format!("page-{page:05}.png"), options)
            .map_err(error)?;
        io::copy(&mut png, &mut archive).map_err(error)?;
        progress(((index + 1) * 99 / count) as i32);
    }
    archive.finish().map_err(error)?;
    Ok(())
}

pub fn preflight(
    renderer: &Path,
    source: &Path,
    output: &Path,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(600);
    let first_pages = ["-f", "1", "-l", "64"];
    let info = capture(
        sibling(renderer, "pdfinfo"),
        &["-box", "-f", "1", "-l", "64"],
        source,
        output,
        cancel,
        deadline,
    )?;
    let count = page_count(&info)?;
    let fonts = capture(
        sibling(renderer, "pdffonts"),
        &first_pages,
        source,
        output,
        cancel,
        deadline,
    )?;
    let images = capture(
        sibling(renderer, "pdfimages"),
        &["-list", "-f", "1", "-l", "64"],
        source,
        output,
        cancel,
        deadline,
    )?;
    let mut report = io::BufWriter::new(fs::File::create(output).map_err(error)?);
    writeln!(
        report,
        "RockyKit PDF preflight\n\nPages inspected: 1–{} of {count}\n\nPage geometry",
        count.min(MAX_PAGES as u32)
    )
    .map_err(error)?;
    for line in info.lines().filter(|l| {
        ["PDF version:", "Page ", "Encrypted:", "File size:"]
            .iter()
            .any(|prefix| l.starts_with(prefix))
    }) {
        writeln!(report, "{line}").map_err(error)?;
    }
    writeln!(report, "\nFont inventory (emb = embedded)\n{fonts}\n\nImage inventory (x-ppi and y-ppi reflect placement)\n{images}")
        .map_err(error)?;
    writeln!(report, "\nUse your printer’s specifications to evaluate these results. This report covers geometry, fonts and image resolution. Dedicated PDF/X, spot colour and transparency checks require separate inspection.")
        .map_err(error)?;
    report.flush().map_err(error)
}

pub fn extract_text(
    renderer: &Path,
    source: &Path,
    output: &Path,
    range: &str,
    mode: &str,
    cancel: &AtomicBool,
    mut progress: impl FnMut(i32),
) -> Result<(), String> {
    const MAX_TEXT_BYTES: u64 = 8 * 1024 * 1024;
    let layout = match mode {
        "0" => false,
        "1" => true,
        _ => return Err("Choose reading order or preserve layout.".into()),
    };
    let deadline = Instant::now() + Duration::from_secs(120);
    let info = capture(
        sibling(renderer, "pdfinfo"),
        &[],
        source,
        output,
        cancel,
        deadline,
    )?;
    let pages = pdf::selected_pages(range, page_count(&info)?)?;
    if pages.is_empty() || pages.len() > MAX_PAGES {
        return Err("Select up to 64 pages for each text export.".into());
    }
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for page in pages {
        if let Some((_, end)) = ranges.last_mut()
            && end.checked_add(1) == Some(page)
        {
            *end = page;
        } else {
            ranges.push((page, page));
        }
    }
    File::create(output).map_err(error)?;
    for (index, (first, last)) in ranges.iter().enumerate() {
        let mut command = Command::new(sibling(renderer, "pdftotext"));
        command.args([
            "-f",
            &first.to_string(),
            "-l",
            &last.to_string(),
            "-enc",
            "UTF-8",
            "-eol",
            "unix",
        ]);
        if layout {
            command.arg("-layout");
        }
        command
            .arg(source)
            .arg("-")
            .stdout(File::options().append(true).open(output).map_err(error)?);
        run_process_bounded(&mut command, output, MAX_TEXT_BYTES, cancel, deadline)?;
        progress(((index + 1) * 95 / ranges.len()) as i32);
    }
    let text = fs::read_to_string(output).map_err(error)?;
    if !text.chars().any(|ch| !ch.is_whitespace()) {
        return Err("No text was found in the selected pages. Scans need OCR.".into());
    }
    Ok(())
}
