use image::{
    DynamicImage, GenericImageView, ImageDecoder, ImageReader, Limits, RgbImage, RgbaImage,
};
use std::{
    fs::File,
    io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

pub fn supports(format: image::ImageFormat) -> bool {
    use image::ImageFormat::*;
    matches!(format, Png | Jpeg | WebP | Bmp | Gif | Tiff)
}
pub struct Preview {
    pub pixels: RgbaImage,
    pub summary: String,
}

pub fn decode(
    path: &Path,
    cancel: &AtomicBool,
) -> Result<(DynamicImage, image::ImageFormat), String> {
    let mut file = File::open(path).map_err(|_| "Could not open the selected file.")?;
    let meta = file.metadata().map_err(|_| "File metadata unavailable.")?;
    if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
        return Err("Choose a supported image up to 64 MiB.".into());
    }
    let mut head = [0; 16];
    file.read_exact(&mut head)
        .map_err(|_| "Incomplete image header.")?;
    let format = image::guess_format(&head).map_err(|_| "Unrecognized image format.")?;
    if !supports(format) {
        return Err("Choose a PNG, JPEG, WebP, BMP, GIF or TIFF.".into());
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|_| "Could not read image.")?;
    let mut buf = BufReader::new(file);
    let (w, h) = ImageReader::with_format(&mut buf, format)
        .into_dimensions()
        .map_err(|_| "Invalid image dimensions.")?;
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 24_000_000 {
        return Err("Image exceeds the 24 megapixel limit.".into());
    }
    buf.rewind().map_err(|_| "Could not read image.")?;
    let mut reader = ImageReader::with_format(buf, format);
    let mut limits = Limits::default();
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    if cancel.load(Ordering::Relaxed) {
        return Err("Cancelled.".into());
    }
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| "Invalid image or decoder memory limit reached.")?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder)
        .map_err(|_| "Invalid image or decoder memory limit reached.")?;
    img.apply_orientation(orientation);
    Ok((img, format))
}

pub fn crop_rectangle(value: &str) -> Result<[u32; 4], String> {
    let error = "Enter left, top, width and height as whole pixel values.";
    let mut parts = value.split(',');
    let mut dimensions = [0; 4];
    for dimension in &mut dimensions {
        *dimension = parts
            .next()
            .and_then(|s| s.trim().parse().ok())
            .ok_or(error)?;
    }
    if parts.next().is_some() || dimensions[2] == 0 || dimensions[3] == 0 {
        return Err(error.into());
    }
    Ok(dimensions)
}

pub fn rgb_on_white(image: DynamicImage, cancel: &AtomicBool) -> Result<RgbImage, String> {
    if !image.color().has_alpha() {
        return Ok(image.into_rgb8());
    }
    let rgba = image.into_rgba8();
    let (width, height) = rgba.dimensions();
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
    for row in rgba.rows() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Export cancelled.".into());
        }
        for pixel in row {
            let alpha = u16::from(pixel[3]);
            pixels.extend(pixel.0[..3].iter().map(|&channel| {
                ((u16::from(channel) * alpha + 255 * (255 - alpha) + 127) / 255) as u8
            }));
        }
    }
    RgbImage::from_raw(width, height, pixels).ok_or_else(|| "Invalid image size.".into())
}

pub fn export(
    id: &str,
    input: &Path,
    output: &Path,
    a: &str,
    b: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    use image::{ImageEncoder, ImageFormat, imageops::FilterType};
    let (mut image, _) = decode(input, cancel)?;
    let mut writer = BufWriter::new(File::create(output).map_err(|err| err.to_string())?);
    let (width, height) = image.dimensions();
    match id {
        "image-resize" => {
            let max_width = crate::tools::positive_integer(a, 8192, "Maximum width")?;
            let max_height = crate::tools::positive_integer(b, 8192, "Maximum height")?;
            if width > max_width || height > max_height {
                image = image.resize(max_width, max_height, FilterType::Lanczos3);
            }
        }
        "image-crop" => {
            let [left, top, crop_width, crop_height] = crop_rectangle(a)?;
            if left.saturating_add(crop_width) > width || top.saturating_add(crop_height) > height {
                return Err(format!(
                    "The crop exceeds the {width} × {height} pixel image."
                ));
            }
            image = image.crop_imm(left, top, crop_width, crop_height);
        }
        "image-clip" => {
            let [left, top, crop_width, crop_height] = opaque_bounds(&image, cancel)?;
            if crop_width != width || crop_height != height {
                image = image.crop_imm(left, top, crop_width, crop_height);
            }
        }
        "image-social" => {
            let [ratio_width, ratio_height] = match a {
                "0" => [1, 1],
                "1" => [4, 5],
                "2" => [16, 9],
                "3" => [9, 16],
                "4" => [3, 2],
                _ => return Err("Choose a crop aspect ratio.".into()),
            };
            let units = (width / ratio_width).min(height / ratio_height);
            if units == 0 {
                return Err("The image is too small for the selected ratio.".into());
            }
            let (crop_width, crop_height) = (ratio_width * units, ratio_height * units);
            image = image.crop_imm(
                (width - crop_width) / 2,
                (height - crop_height) / 2,
                crop_width,
                crop_height,
            );
        }
        _ => {}
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Export cancelled.".into());
    }
    let result = match (id, a) {
        ("image-compress", _) | ("image-convert", "jpg") => {
            let quality = if id == "image-compress" {
                crate::tools::positive_integer(a, 100, "JPEG quality")? as u8
            } else {
                90
            };
            let rgb = rgb_on_white(image, cancel)?;
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, quality)
                .encode_image(&rgb)
        }
        ("image-convert", "webp") => {
            let rgba = image.into_rgba8();
            image::codecs::webp::WebPEncoder::new_lossless(&mut writer).write_image(
                &rgba,
                rgba.width(),
                rgba.height(),
                image::ExtendedColorType::Rgba8,
            )
        }
        ("image-convert", "bmp") => image.write_to(&mut writer, ImageFormat::Bmp),
        ("image-convert", "gif") => image.write_to(&mut writer, ImageFormat::Gif),
        ("image-convert", "tiff") => image.write_to(&mut writer, ImageFormat::Tiff),
        _ => image.write_to(&mut writer, ImageFormat::Png),
    };
    result.map_err(|err| format!("Image export failed. {err}"))?;
    writer.flush().map_err(|err| err.to_string())
}

fn opaque_bounds(image: &DynamicImage, cancel: &AtomicBool) -> Result<[u32; 4], String> {
    let (width, height) = image.dimensions();
    if !image.color().has_alpha() {
        return Ok([0, 0, width, height]);
    }
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    let is_visible = |x, y| {
        if let Some(rgba) = image.as_rgba16() {
            rgba.get_pixel(x, y)[3] != 0
        } else if let Some(luma) = image.as_luma_alpha16() {
            luma.get_pixel(x, y)[1] != 0
        } else if let Some(rgba) = image.as_rgba32f() {
            rgba.get_pixel(x, y)[3] > 0.0
        } else {
            image.get_pixel(x, y)[3] != 0
        }
    };
    for y in 0..height {
        if cancel.load(Ordering::Relaxed) {
            return Err("Export cancelled.".into());
        }
        for x in 0..width {
            if is_visible(x, y) {
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + 1);
                bottom = bottom.max(y + 1);
            }
        }
    }
    if left >= right || top >= bottom {
        return Err("The image is fully transparent.".into());
    }
    Ok([left, top, right - left, bottom - top])
}

pub fn inspect(
    path: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(i32),
) -> Result<Preview, String> {
    let check = || {
        if cancel.load(Ordering::Relaxed) {
            Err("Cancelled.".to_string())
        } else {
            Ok(())
        }
    };
    check()?;
    progress(5);
    let (img, format) = decode(path, cancel)?;
    let (w, h) = img.dimensions();
    check()?;
    let mut total = [0u64; 3];
    let mut weights = 0u64;
    let mut last = 10;
    progress(last);
    for y in 0..h {
        check()?;
        for x in 0..w {
            let p = img.get_pixel(x, y).0;
            let a = u64::from(p[3]);
            weights += a;
            for k in 0..3 {
                total[k] += u64::from(p[k]) * a
            }
        }
        let pct = 10 + (80 * u64::from(y + 1) / u64::from(h)) as i32;
        if pct >= last + 4 {
            progress(pct);
            last = pct
        }
    }
    let sampled = if weights == 0 {
        "Transparent".into()
    } else {
        format!(
            "#{:02X}{:02X}{:02X}",
            total[0] / weights,
            total[1] / weights,
            total[2] / weights
        )
    };
    check()?;
    let pixels = if w <= 800 && h <= 500 {
        img.to_rgba8()
    } else {
        img.thumbnail(800, 500).to_rgba8()
    };
    check()?;
    Ok(Preview {
        pixels,
        summary: format!(
            "{} × {} px   ·   {}   ·   Mean colour {}",
            w,
            h,
            format.extensions_str()[0].to_uppercase(),
            sampled
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inspect_and_cancel() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.png");
        RgbaImage::from_pixel(20, 12, image::Rgba([12, 34, 56, 255]))
            .save(&path)
            .unwrap();
        let cancel = AtomicBool::new(false);
        let r = inspect(&path, &cancel, |_| {}).unwrap();
        assert!(r.summary.contains("#0C2238"));
        assert_eq!(r.pixels.width(), 20);
        let result = inspect(&path, &cancel, |p| {
            if p >= 10 {
                cancel.store(true, Ordering::Relaxed)
            }
        });
        assert!(matches!(result,Err(s) if s=="Cancelled."));
    }
    #[test]
    fn malformed_image() {
        let f = tempfile::NamedTempFile::new().unwrap();
        assert!(inspect(f.path(), &AtomicBool::new(false), |_| {}).is_err());
    }
}
