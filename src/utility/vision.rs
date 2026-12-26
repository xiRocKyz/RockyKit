use super::Report;
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::ptr::null_mut;
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Security::Cryptography::CryptographicBuffer,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};
use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};
type Pixels = SharedPixelBuffer<Rgba8Pixel>;

// Capture only after the user requests a snapshot. This buffer is shared with the preview.
pub(super) fn snapshot() -> Option<Pixels> {
    unsafe {
        let mut point = windows_sys::Win32::Foundation::POINT::default();
        if GetCursorPos(&mut point) == 0 {
            return None;
        }
        let screen = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        if GetMonitorInfoW(screen, &mut info) == 0 {
            return None;
        }
        let bounds = info.rcMonitor;
        let (w, h) = (
            bounds.right.checked_sub(bounds.left)?,
            bounds.bottom.checked_sub(bounds.top)?,
        );
        if w <= 0 || h <= 0 || w.checked_mul(h)? > 10_000_000 {
            return None;
        }
        let dc = GetDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(dc);
        let mut data = null_mut();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as _,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
        let mut out = None;
        if !mem.is_null() && !bitmap.is_null() && !data.is_null() {
            let prev = SelectObject(mem, bitmap);
            if !prev.is_null()
                && BitBlt(mem, 0, 0, w, h, dc, bounds.left, bounds.top, SRCCOPY) != 0
                && GdiFlush() != 0
            {
                let src = std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize);
                let mut pixels = Pixels::new(w as u32, h as u32);
                for (p, b) in pixels.make_mut_slice().iter_mut().zip(src.chunks_exact(4)) {
                    *p = Rgba8Pixel::new(b[2], b[1], b[0], 255);
                }
                out = Some(pixels)
            }
            if !prev.is_null() {
                SelectObject(mem, prev);
            }
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !mem.is_null() {
            DeleteDC(mem);
        }
        ReleaseDC(null_mut(), dc);
        out
    }
}

fn decode(p: &Pixels, coords: &str, color: bool) -> Option<String> {
    let mut iter = coords.split(',').map(|v| {
        v.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0., 1.))
    });
    let w = p.width() as usize;
    let h = p.height() as usize;
    let pos = |v: f64, n: usize| ((v * n as f64) as usize).min(n - 1);
    let (x, y) = (pos(iter.next()??, w), pos(iter.next()??, h));
    if color {
        let c = p.as_slice()[y * w + x];
        return Some(format!(
            "#{:02X}{:02X}{:02X}    rgb({}, {}, {})",
            c.r, c.g, c.b, c.r, c.g, c.b
        ));
    }
    let (u, v) = (pos(iter.next()??, w), pos(iter.next()??, h));
    let (left, top) = (x.min(u), y.min(v));
    let (width, height) = (x.abs_diff(u) + 1, y.abs_diff(v) + 1);
    if width < 4 || height < 4 {
        return None;
    }
    unsafe { RoInitialize(RO_INIT_MULTITHREADED).ok()? }
    struct Runtime;
    impl Drop for Runtime {
        fn drop(&mut self) {
            unsafe { RoUninitialize() }
        }
    }
    let _runtime = Runtime;
    if width.max(height) > OcrEngine::MaxImageDimension().ok()? as usize {
        return None;
    }
    let mut gray = Vec::with_capacity(width * height);
    for yy in top..top + height {
        let start = yy * w + left;
        gray.extend(
            p.as_slice()[start..start + width]
                .iter()
                .map(|c| ((77 * c.r as u32 + 150 * c.g as u32 + 29 * c.b as u32) >> 8) as u8),
        );
    }
    let bytes = CryptographicBuffer::CreateFromByteArray(&gray).ok()?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &bytes,
        BitmapPixelFormat::Gray8,
        width as i32,
        height as i32,
    )
    .ok()?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let result = engine.RecognizeAsync(&bitmap).ok()?.join().ok()?;
    let mut text = String::new();
    for line in result.Lines().ok()?.into_iter().take(2048) {
        if !text.is_empty() {
            text.push('\n')
        }
        text.push_str(&line.Text().ok()?.to_string_lossy());
        if text.len() > 65536 {
            break;
        }
    }
    (!text.is_empty()).then_some(text)
}
pub(super) fn read(p: &Pixels, coords: &str, color: bool) -> Report {
    Report::message(&decode(p, coords, color).unwrap_or_else(|| {
        "No text found. Try a smaller region or check Windows OCR language support.".into()
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_exact_rgb() {
        let mut image = Pixels::new(2, 1);
        image.make_mut_slice()[1] = Rgba8Pixel::new(1, 2, 254, 255);
        assert!(decode(&image, "1,0", true).unwrap().starts_with("#0102FE"));
        assert!(decode(&image, "NaN,0", true).is_none());
    }
    #[test]
    #[ignore = "requires a Windows OCR language"]
    fn offline_ocr() {
        let Some(samples) = std::env::var_os("ROCKYKIT_UI_SAMPLES") else {
            return;
        };
        let sample = std::path::PathBuf::from(samples).join("cleanup.png");
        if !sample.exists() {
            return;
        }
        let image = image::open(sample).unwrap().to_rgba8();
        let img = Pixels::clone_from_slice(image.as_raw(), image.width(), image.height());
        let text = decode(&img, "0.01,0.27,0.98,0.85", false).expect("Windows OCR unavailable");
        assert!(text.to_ascii_lowercase().contains("temporary"));
    }
}
