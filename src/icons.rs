//! Original 24-unit outline symbols. Only visible symbols are decoded, once per window.
use crate::{Symbols, Workbench};
use slint::{ComponentHandle, Image};
use std::{cell::RefCell, collections::HashMap};

pub fn install(ui: &Workbench) {
    let cache = RefCell::new(HashMap::new());
    ui.global::<Symbols>().on_icon(move |key| {
        let Some(path) = outline(&key) else {
            return Image::default();
        };
        cache
            .borrow_mut()
            .entry(path)
            .or_insert_with(|| render(path))
            .clone()
    });
}

fn render(path: &str) -> Image {
    let data = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{path}" stroke="white" fill="none" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    );
    Image::load_from_svg_data(data.as_bytes()).unwrap_or_default()
}

fn outline(key: &str) -> Option<&'static str> {
    Some(match key {
        "All" | "home" => "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z",
        "Colour" => "M12 3a9 9 0 1 0 9 9 9 9 0 0 0-9-9M12 3v18M3 12h18",
        "Developer" => "M7 6l-5 6 5 6M17 6l5 6-5 6M14 3l-4 18",
        "Text" => "M3 5h18M3 10h12M3 15h18M3 20h9",
        "Typography" => "M4 8V4h16v4M12 4v16M8 20h8",
        "Images" => "M3 4h18v16H3zM3 17l6-6 5 5 3-3 4 4M15 8h1v1h-1z",
        "PDF" => "M5 2h9l5 5v15H5zM14 2v6h5M9 13h6M9 17h4",
        "Media" => "M3 4h18v16H3zM10 8l6 4-6 4z",
        "Other" | "Action" => "M12 2L2 12l10 10 10-10zM12 8v8M8 12h8",
        "Files" => "M2 5h7l3 3h10l-2 12H2zM2 10h19",
        "star" | "pinned" => "M12 2l3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1z",
        "search" => "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M15 15l6 6",
        "system" => "M2 4h20v13H2zM12 17v3M7 21h10M6 11h3l2-4 2 7 2-3h3",
        "settings" => {
            "M3 6h4m4 0h10M3 18h10m4 0h4M3 12h11m4 0h3M7 4h4v4H7zM14 10h4v4h-4zM13 16h4v4h-4z"
        }
        "recent" => "M3 12a9 9 0 1 0 3-7L3 8m0-5v5h5M12 7v5l3 2",
        "back" => "M15 5l-7 7 7 7",
        "forward" => "M9 5l7 7-7 7",
        "down" => "M5 9l7 7 7-7",
        "rail" => "M2 4h20v16H2zM9 4v16",
        "close" => "M5 5l14 14M19 5L5 19",
        "min" => "M4 12h16",
        "max" => "M5 5h14v14H5z",
        "restore" => "M8 7V4h12v12h-3M4 8h12v12H4z",
        "open" => "M2 19V5h7l3 3h7v3M2 19l4-8h16l-4 8z",
        "contrast" => "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18v18m3-16v14m3-13v12",
        "json" => "M9 3C4 3 9 12 3 12c6 0 1 9 6 9M15 3c5 0 0 9 6 9-6 0-1 9-6 9M12 9v1m0 4v1",
        "words" => "M8 3L5 21M15 3l-3 18M3 9h17M2 15h17",
        "base" => "M3 5h6v14H3zM13 8l3-3v14m-3 0h7",
        "type" => "M3 17L9 4l6 13M5 13h8M17 11h5m-2 0v6M2 21h20",
        "codec" => "M3 4h5M3 4v16h5M21 4h-5M21 4v16h-5M8 12h8M12 8l4 4-4 4",
        "image" => "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M15 15l6 6M5 14l5-5 5 5",
        "pdf-pages" => "M8 3h12v15H8zM4 7v14h12M11 8h6M11 12h4",
        "pdf-merge" => "M3 3v4l9 7 9-7V3M12 14v7m-4-4 4 4 4-4",
        "pdf-rotate" => "M4 9a9 9 0 1 1 1 8M3 4v6h6M10 9h5v7h-5z",
        "pdf-compress" => {
            "M3 3l6 6M3 9h6V3M21 3l-6 6h6M15 9V3M3 21l6-6H3M9 15v6M21 21l-6-6v6M15 15h6"
        }
        "video-gif" => "M4 8q2-5 8-5t9 6m-5-1 5 1V4M20 16q-2 5-8 5t-9-6m5 1-5-1v5M10 8l6 4-6 4z",
        "audio-export" => "M4 10v5m4-9v13m4-16v18m5-8 3 3-3 3m-2-3h5",
        "video-mute" => "M3 9h4l6-5v16l-6-5H3zM17 9l5 6M22 9l-5 6",
        "video-trim" => "M3 4v16M21 4v16M6 7h12M6 17h12M10 10l4 2-4 2z",
        "video-frame" => "M3 9V4h5m8 0h5v5m0 6v5h-5m-8 0H3v-5M10 8l6 4-6 4z",
        "pdf-crop" => "M6 2v16h16M2 6h16v16M10 10h4v4h-4z",
        "pdf-number" => "M5 2h14v20H5zM9 8l3-2v8m-3 0h6M8 18h8",
        "pdf-images" => "M6 2h12v20H6zM6 14l5-5 7 7M10 18h4M14 6h.1",
        "pdf-render" => "M3 2h11l4 4v4M3 2v16h4M10 12h12v9H10zM10 19l4-4 5 6",
        "pdf-render-zip" => "M3 3h18v5H3zM5 8v13h14V8M10 11h4M5 19l5-4 7 6",
        "pdf-preflight" => "M6 3h12v18H6zM9 12l2 2 4-5",
        "url-codec" => "M9 14l6-5M10 7l3-3a5 5 0 0 1 7 7l-3 3M14 17l-3 3a5 5 0 0 1-7-7l3-3",
        "text-hash" => "M12 2l8 3v7q0 6-8 10-8-4-8-10V5zM9 12l2 2 4-5",
        "regex" => "M3 17h2v2H3zM14 4v14m-6-4 12-6m0 6L8 8",
        "uuid" => "M3 8V4h5m8 0h5v4m0 8v4h-5m-8 0H3v-4M7 9v6m3-7v8m4-8v8m3-7v6",
        "jwt-decode" => "M3 8l9-5 9 5-9 5zM3 12l9 5 9-5M3 16l9 5 9-5",
        "colour-convert" => "M12 2Q5 11 5 15a7 7 0 0 0 14 0q0-4-7-13M9 15q0 3 3 3",
        "units" => "M3 7h18v10H3zM7 7v5m5-5v3m5-3v5",
        "image-convert" => "M3 5h16l-3-3M21 19H5l3 3M6 15l5-6 6 6",
        "image-resize" => "M3 12v9h9M12 3h9v9M4 20L20 4",
        "image-crop" => "M6 2v16h16M2 6h16v16M10 14l4-4",
        "image-compress" => "M3 4l6 6V4M9 10H3M21 20l-6-6v6m0-6h6M3 20h6M15 4h6",
        "image-strip" => "M3 11V4h8l10 10-7 7zM7 8h.1M2 22L22 2",
        "audio-trim" => "M3 4v16M21 4v16M7 9v6m5-10v14m5-11v8",
        "audio-normalise" => "M3 4h18M3 20h18M5 10v4m5-7v10m5-8v6m4-8v10",
        "audio-waveform" => "M2 12h4l3-9 5 18 3-9h5",
        "audio-convert" => "M9 17a3 3 0 1 1-3-3h3V5l11-2v12a3 3 0 1 1-3-3h3",
        "video-contact" => "M3 4h18v16H3zM3 12h18M12 4v16M6 7l2 1-2 1z",
        "pdf-booklet" => "M12 6Q8 3 2 4v15q6-1 10 2 4-3 10-2V4q-6-1-10 2v15",
        "subtitle-convert" => "M2 4h20v16H2zM6 12h3m3 0h6M6 16h8m3 0h1",
        "audio-fade" => "M3 20V4m4 16V7m4 13v-9m4 9v-6m4 6v-3M3 3q4 11 18 11",
        "image-tiles" => "M3 3h18v18H3zM3 9h18M3 15h18M9 3v18M15 3v18",
        "qr" => "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h3v3h4m-7 4h2m5 0h.1",
        "placeholder" => "M3 4h18v16H3zM3 4l18 16M21 4L3 20",
        "morse" => "M2 7h1m4 0h1m4 0h9M2 12h7m4 0h1m4 0h3M2 17h1m4 0h7m4 0h1",
        "phonetic" => "M3 12a9 9 0 1 1 18 0M3 12h4v7H3zM21 12h-4v7h4zM17 20l-5 1",
        "text-diff" => "M3 5h18M3 12h6M3 19h12M14 12h7m-3.5-3.5v7",
        "password" => "M11 10a5 5 0 1 1-2-2l6 6h4v4h3v3h-6l-7-8M6 7h.1",
        "paper-sizes" => "M3 3h12v18H3zM8 10h13v11H8z",
        "line-height" => "M3 4h18M3 20h18M6 8v8m-3-5 3-3 3 3m-6 2 3 3 3-3M13 15l3-7 3 7m-5-2h4",
        "timecode" => "M3 6h18v12H3zM8 10v4m8-4v4M12 10h.1M12 14h.1",
        "image-clip" => "M2 6h20M2 18h20M6 2v20M18 2v20M9 15l3-4 3 4",
        "image-stitch" => "M2 5h8v14H2zM14 5h8v14h-8zM8 9h8M8 15h8",
        "image-social" => "M7 2h10v20H7zM7 14l4-5 6 7M11 19h2",
        "image-favicon" => "M3 3h18v18H3zM7 16l4-8 2 5 2-3 2 6z",
        "image-base64" => "M6 3H2v18h4M18 3h4v18h-4M6 16l5-7 6 7",
        "barcode" => "M3 5v14m3-14v12M10 5v14m2-14v12m4-12v14m5-14v14",
        "science" => "M3 5h18M3 19h18M6 12h5m-2.5-2.5v5m6-5 5 5m0-5-5 5",
        "time-convert" => "M3 12a9 9 0 1 0 9-9M12 7v5l4 2M2 6h6M5 3l3 3-3 3",
        "braille" => "M7 5h1v1H7zM16 5h1v1h-1zM7 12h1v1H7zM16 12h1v1h-1zM7 19h1v1H7z",
        "http-status" => "M3 4h18v16H3zM3 9h18M7 6h.1M8 15h8",
        "meta-tags" => "M8 6l-6 6 6 6M16 6l6 6-6 6M11 9h2m-2 6h2",
        "gradient" => "M3 4h18v16H3zM6 4v16M9 4v16M13 4v16M18 4v16",
        "palette" => "M3 3h7v18H3zM10 9l6-5 5 5-11 11M6 17h1",
        "pdf-nup" => "M5 2h14v20H5zM5 12h14M12 2v20",
        "pdf-text" => "M4 4h16v4M4 4v4M12 4v12m-4 0h8M4 20h16",
        "subtitle-burn" => "M2 4h20v16H2zM10 7l5 3-5 3zM5 16h8m3 0h3",
        "audio-info" => "M2 10v4m4-9v14m4-12v10m4-7v4M19 11v7m0-12h.1",
        "video-info" => "M2 5h14v14H2zM16 10l6-4v12l-6-4M9 12v4m0-8h.1",
        "image-matte" => "M2 4h20v16H2zM6 8h12v8H6z",
        "image-carousel" => "M7 4h10v16H7zM3 7v10M21 7v10",
        "image-watermark" => "M6 4h12v16H6zM12 8q-3 4-3 5a3 3 0 0 0 6 0q0-1-3-5",
        "image-mask" => "M3 4h18v16H3zM17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0",
        "image-dither" => {
            "M4 4h4v4H4zM12 4h4v4h-4zM4 12h4v4H4zM12 12h2v2h-2zM20 12h.1M12 20h.1M20 20h.1"
        }
        "image-noise" => "M10 3l2 6 6 2-6 2-2 6-2-6-6-2 6-2zM19 2v5m-2-2h4M18 16v5m-2-2h4",
        "image-palette" => "M3 5h18v14H3zM9 5v14M15 5v14",
        "image-cvd" => "M2 12Q12-3 22 12 12 27 2 12M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
        "typography" => "M3 16l5-12 5 12M5 12h6M15 9h6m-3 0v7M3 20h18",
        "glyph" => "M3 4h18M3 20h18M5 17l7-11 7 11M8 13h8",
        "font-info" => "M4 2h11l5 5v15H4zM8 17l4-9 4 9m-6-3h4",
        "scratchpad" => "M4 4h10M4 4v16h16v-9M9 15l1-4 9-9 3 3-9 9z",
        "large-type" => "M2 7V2h5m10 0h5v5m0 10v5h-5m-10 0H2v-5M7 17l5-11 5 11M9 13h6",
        "cipher" => "M4 10h16v11H4zM8 10V7a4 4 0 0 1 8 0M12 14v3",
        "cron" => "M3 5h18v16H3zM3 10h18M8 2v6m8-6v6M8 15h.1m4 0h.1m4 0h.1",
        "file-inspect" => "M4 21V3h10l5 5M14 3v5h5M17 15a4 4 0 1 1-8 0 4 4 0 1 1 8 0M16 18l4 4",
        "table-data" => "M2 4h20v16H2zM2 9h20M2 15h20M9 4v16M16 4v16",
        "zip-create" => "M3 3h18v5H3zM5 8v13h14V8M9 14h6m-3-3v6",
        "zip-list" => "M3 3h18v5H3zM5 8v13h14V8M9 12h6m-6 5h6",
        "util-compress" => "M2 5h20v14H2zM4 12h6l-3-3m3 3-3 3M20 12h-6l3-3m-3 3 3 3",
        "util-convert" => "M3 8h17l-4-4m4 4-4 4M21 16H4l4-4m-4 4 4 4",
        "util-crop" => "M6 2v16h16M2 6h16v16M9 15l6-6m-5 0h5v5",
        "util-sync" => "M2 4h15v10H2zM5 11h3m2 0h4M20 12a5 5 0 1 1-7 6m4-5v4l2 1",
        "util-tonemap" => "M2 5h20v14H2zM12 8a4 4 0 1 0 0 8zM15 9l2-1m-1 4h3m-4 3 2 1",
        "util-animate" => "M2 3h16v13H2zM6 20h16V7M8 7l5 3-5 3z",
        "util-denoise" => "M2 10v4m4-8v12m4-15v18m4-14v10m4-8v6m4-4v2",
        "util-bulk" => "M2 7v15h15M6 2h16v16H6zM6 15l5-6 6 6 3-3 2 2M16 6h2",
        "util-preview" => "M2 12Q12-3 22 12 12 27 2 12zM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
        "util-rename" => "M2 6h20v12H2zM6 14l2-5 2 5m-3-2h2M13 3h6m-3 0v18m-3 0h6",
        "util-hash" => "M4 8h16M3 15h10M10 3 7 21M17 3l-2 9m-2 5 3 3 6-7",
        "util-compare" => "M2 5h4l2 3h2v11H2zM14 5h4l2 3h2v11h-8zM5 12h2m10 0h2",
        _ => return None,
    })
}

#[test]
fn every_tool_has_a_distinct_vector() {
    let mut unique = std::collections::HashSet::new();
    for t in crate::tools::TOOLS {
        let path = outline(t.id).expect(t.id);
        assert!(unique.insert(path), "{}", t.id);
        assert_eq!(render(path).size().width, 24, "{}", t.id);
        assert!(outline(t.group).is_some());
    }
}
