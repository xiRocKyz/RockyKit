use crate::tools::positive_integer;
use image::{DynamicImage, ImageFormat, Luma, Rgb};
use std::{
    fs::File,
    io::{Cursor, Read, Write},
    path::Path,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const MAX_TILES: u32 = 64;
pub const MAX_STITCH_INPUTS: usize = 16;

pub fn grid(columns: &str, rows: &str) -> Result<(u32, u32), String> {
    let columns = positive_integer(columns, MAX_TILES, "Columns")?;
    let rows = positive_integer(rows, MAX_TILES, "Rows")?;
    if columns * rows > MAX_TILES {
        return Err("Choose a grid with up to 64 tiles.".into());
    }
    Ok((columns, rows))
}

pub fn tiles(
    source: &Path,
    destination: &Path,
    columns: &str,
    rows: &str,
    cancel: &AtomicBool,
    progress: impl FnMut(i32),
) -> Result<(), String> {
    let (columns, rows) = grid(columns, rows)?;
    let (image, _) = crate::images::decode(source, cancel)?;
    write_tiles(
        &image,
        destination,
        (columns, rows),
        [0, 0, image.width(), image.height()],
        cancel,
        progress,
    )
}

pub fn carousel_options(value: &str) -> Result<(u32, u32, u32), String> {
    let (mode, count) = value
        .split_once('|')
        .ok_or("Choose a carousel ratio and tile count.")?;
    let (width, height) = match mode {
        "0" => (1, 1),
        "1" => (4, 5),
        "2" => (3, 4),
        _ => return Err("Choose a carousel tile ratio.".into()),
    };
    let count = positive_integer(count, 10, "Tiles")?;
    if count < 2 {
        return Err("Choose at least two tiles.".into());
    }
    Ok((count, width, height))
}

pub fn carousel(
    source: &Path,
    destination: &Path,
    options: &str,
    cancel: &AtomicBool,
    progress: impl FnMut(i32),
) -> Result<(), String> {
    let (count, tile_width, tile_height) = carousel_options(options)?;
    let (image, _) = crate::images::decode(source, cancel)?;
    let strip_width = count * tile_width;
    let scale = (image.width() / strip_width).min(image.height() / tile_height);
    if scale == 0 {
        return Err("The image is too small for the chosen tile count and ratio.".into());
    }
    let (width, height) = (scale * strip_width, scale * tile_height);
    let left = (image.width() - width) / 2;
    let top = (image.height() - height) / 2;
    write_tiles(
        &image,
        destination,
        (count, 1),
        [left, top, width, height],
        cancel,
        progress,
    )
}

fn write_tiles(
    image: &DynamicImage,
    destination: &Path,
    (columns, rows): (u32, u32),
    [left, top, width, height]: [u32; 4],
    cancel: &AtomicBool,
    mut progress: impl FnMut(i32),
) -> Result<(), String> {
    if width < columns || height < rows {
        return Err("The grid has more rows or columns than the image has pixels.".into());
    }
    let mut archive = ZipWriter::new(File::create(destination).map_err(|err| err.to_string())?);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for row in 0..rows {
        for column in 0..columns {
            if cancel.load(Ordering::Relaxed) {
                return Err("Export cancelled.".into());
            }
            let x = width * column / columns;
            let y = height * row / rows;
            let right = width * (column + 1) / columns;
            let bottom = height * (row + 1) / rows;
            let tile = image.crop_imm(left + x, top + y, right - x, bottom - y);
            let mut buffer = Cursor::new(Vec::new());
            tile.write_to(&mut buffer, ImageFormat::Png)
                .map_err(|err| err.to_string())?;
            archive
                .start_file(
                    format!("row-{:02}-col-{:02}.png", row + 1, column + 1),
                    options,
                )
                .map_err(|err| err.to_string())?;
            archive
                .write_all(buffer.get_ref())
                .map_err(|err| err.to_string())?;
            progress(((row * columns + column + 1) * 99 / (rows * columns)) as i32);
        }
    }
    archive.finish().map_err(|err| err.to_string())?;
    Ok(())
}

pub fn placeholder_size(value: &str) -> Result<(u32, u32), String> {
    let (width, height) = value
        .split_once(['x', 'X', '×'])
        .ok_or("Enter a size such as 1280 x 720.")?;
    let width = positive_integer(width, 8192, "Width")?;
    let height = positive_integer(height, 8192, "Height")?;
    if width * height > 16_000_000 {
        return Err("Choose a placeholder up to 16 megapixels.".into());
    }
    Ok((width, height))
}

pub fn qr_payload(data: &str) -> Result<qrcode::QrCode, String> {
    if data.trim().is_empty() || data.len() > 2000 {
        return Err("Enter between 1 and 2000 bytes of text.".into());
    }
    qrcode::QrCode::new(data.as_bytes())
        .map_err(|_| "The content does not fit in one QR code.".into())
}

pub fn generate(id: &str, destination: &Path, source: &str, option: &str) -> Result<(), String> {
    match id {
        "qr" => {
            let scale = positive_integer(option, 32, "Pixels per module")?;
            if scale < 4 {
                return Err("Choose at least four pixels per module.".into());
            }
            let qr = qr_payload(source)?;
            let count = qr.width() as u32;
            let size = (count + 8) * scale;
            let image = image::GrayImage::from_fn(size, size, |x, y| {
                let x = x / scale;
                let y = y / scale;
                let dark = x >= 4
                    && y >= 4
                    && x < count + 4
                    && y < count + 4
                    && qr[((x - 4) as usize, (y - 4) as usize)] == qrcode::Color::Dark;
                Luma([if dark { 0 } else { 255 }])
            });
            image
                .save_with_format(destination, ImageFormat::Png)
                .map_err(|err| err.to_string())
        }
        "placeholder" => {
            let (width, height) = placeholder_size(source)?;
            let rgb = crate::tools::rgb(option)?;
            image::RgbImage::from_pixel(width, height, Rgb(rgb))
                .save_with_format(destination, ImageFormat::Png)
                .map_err(|err| err.to_string())
        }
        "barcode" => {
            let modules = barcode(source, option)?;
            let width = (modules.len() as u32 + 24) * 3;
            let image = image::GrayImage::from_fn(width, 144, |x, y| {
                let module = (x / 3).checked_sub(12);
                let dark = (12..132).contains(&y)
                    && module.is_some_and(|i| modules.get(i as usize) == Some(&1));
                Luma([if dark { 0 } else { 255 }])
            });
            image
                .save_with_format(destination, ImageFormat::Png)
                .map_err(|err| err.to_string())
        }
        _ => Err("Choose an image generator.".into()),
    }
}

pub fn barcode(value: &str, mode: &str) -> Result<Vec<u8>, String> {
    use barcoders::sym::{code39::Code39, code128::Code128, ean13::EAN13};
    if value.is_empty() || value.len() > 80 || !value.bytes().all(|b| (32..=126).contains(&b)) {
        return Err("Enter 1–80 printable ASCII characters.".into());
    }
    match mode {
        "0" => EAN13::new(value)
            .map(|code| code.encode())
            .map_err(|_| "EAN-13 needs 12 digits or 13 with a valid check digit.".into()),
        "1" => Code39::new(value).map(|code| code.encode()).map_err(|_| {
            "Code 39 supports uppercase letters, digits, and - . space $ / + %.".into()
        }),
        // This encoder requires an explicit printable Code Set B marker.
        "2" => Code128::new(format!("Ɓ{value}"))
            .map(|code| code.encode())
            .map_err(|_| "The text could not be encoded as Code 128.".into()),
        _ => Err("Choose a barcode format.".into()),
    }
}

pub fn favicon(source: &Path, output: &Path, cancel: &AtomicBool) -> Result<(), String> {
    let (image, _) = crate::images::decode(source, cancel)?;
    let image = image.resize(256, 256, image::imageops::FilterType::Lanczos3);
    let mut icon = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16, 32, 48, 64, 128, 256] {
        if cancel.load(Ordering::Relaxed) {
            return Err("Export cancelled.".into());
        }
        let scaled = image
            .resize(size, size, image::imageops::FilterType::Lanczos3)
            .into_rgba8();
        let mut square = image::RgbaImage::new(size, size);
        let (x, y) = ((size - scaled.width()) / 2, (size - scaled.height()) / 2);
        image::imageops::replace(&mut square, &scaled, i64::from(x), i64::from(y));
        let frame = ico::IconImage::from_rgba_data(size, size, square.into_raw());
        icon.add_entry(ico::IconDirEntry::encode(&frame).map_err(|err| err.to_string())?);
    }
    icon.write(File::create(output).map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

pub fn stitch(
    sources: &[PathBuf],
    output: &Path,
    mode: &str,
    cancel: &AtomicBool,
    mut progress: impl FnMut(i32),
) -> Result<(), String> {
    if !(2..=MAX_STITCH_INPUTS).contains(&sources.len()) {
        return Err("Choose 2–16 images to stitch.".into());
    }
    let vertical = match mode {
        "0" => false,
        "1" => true,
        _ => return Err("Choose horizontal or vertical stitching.".into()),
    };
    let mut pieces = Vec::with_capacity(sources.len());
    let (mut long, mut cross) = (0u64, 0u64);
    for (index, source) in sources.iter().enumerate() {
        let (image, _) = crate::images::decode(source, cancel)?;
        let (along, across) = if vertical {
            (image.height(), image.width())
        } else {
            (image.width(), image.height())
        };
        long += u64::from(along);
        cross = cross.max(u64::from(across));
        if long > 16384 || cross > 16384 || long * cross > 24_000_000 {
            return Err(
                "The stitched image would exceed 24 megapixels or 16,384 pixels on one edge."
                    .into(),
            );
        }
        pieces.push(image.into_rgba8());
        progress(((index + 1) * 75 / sources.len()) as i32);
    }
    let (width, height) = if vertical {
        (cross, long)
    } else {
        (long, cross)
    };
    let mut canvas = image::RgbaImage::new(width as u32, height as u32);
    let mut offset = 0;
    for piece in pieces {
        if cancel.load(Ordering::Relaxed) {
            return Err("Export cancelled.".into());
        }
        let (x, y, step) = if vertical {
            ((canvas.width() - piece.width()) / 2, offset, piece.height())
        } else {
            (
                offset,
                (canvas.height() - piece.height()) / 2,
                piece.width(),
            )
        };
        image::imageops::replace(&mut canvas, &piece, i64::from(x), i64::from(y));
        offset += step;
    }
    canvas
        .save_with_format(output, ImageFormat::Png)
        .map_err(|err| err.to_string())
}

pub fn data_url(source: &Path, output: &Path, cancel: &AtomicBool) -> Result<(), String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    const LIMIT: u64 = 16 * 1024 * 1024;
    let mut bytes = Vec::new();
    File::open(source)
        .map_err(|err| err.to_string())?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| err.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("Base64 input exceeds 16 MiB.".into());
    }
    let format = image::guess_format(&bytes).map_err(|_| "Unrecognized image format.")?;
    if !crate::images::supports(format) {
        return Err("Choose a supported image.".into());
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Export cancelled.".into());
    }
    let data = format!(
        "data:{};base64,{}",
        format.to_mime_type(),
        STANDARD.encode(bytes)
    );
    std::fs::write(output, data).map_err(|err| err.to_string())
}
