use base64::{
    Engine, alphabet,
    engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, STANDARD},
};
use num_bigint::BigInt;
use serde_json::value::RawValue;

// One registry drives navigation, menu filtering and global search.
pub type Action = (&'static str, &'static str, &'static str);
pub const UTILITY_GROUPS: &[(&str, &[Action])] = &[
    (
        "Storage & apps",
        &[
            (
                "util-storage",
                "Storage Analyzer",
                "system disk usage analyse space largest files folders categories",
            ),
            (
                "util-duplicates",
                "Duplicate Finder",
                "system duplicate files matching copies size sha256 preview recycle",
            ),
            (
                "util-similar",
                "Media Duplicate Detection",
                "photos video audio perceptual similar copies fingerprint",
            ),
            (
                "util-locks",
                "File Locksmith",
                "system locked file windows process file in use delete",
            ),
            (
                "util-startup",
                "Startup Manager",
                "system windows startup apps login disable restore sign in",
            ),
            (
                "util-apps",
                "Uninstaller",
                "system applications remove installed software scan leftovers files folders registry entries keys values recycle",
            ),
        ],
    ),
    (
        "Desktop",
        &[
            (
                "util-clipboard",
                "Clipboard Manager",
                "history copy pin paste plain text",
            ),
            ("util-pin", "Always on Top", "pin foreground window hotkey"),
            (
                "util-layouts",
                "Window Layouts",
                "snap zones workspace restore positions windows",
            ),
            (
                "util-color",
                "Screen Colour Picker",
                "system color pixel hex rgb eyedropper",
            ),
            (
                "util-ocr",
                "Text Extractor",
                "system ocr screen capture text recognition",
            ),
            (
                "util-record",
                "Screen Recorder",
                "desktop capture system audio microphone",
            ),
        ],
    ),
    (
        "Devices & power",
        &[
            (
                "util-info",
                "System Information",
                "system hardware cpu memory gpu disk thermal temperature battery health",
            ),
            (
                "util-audio",
                "Audio Switcher",
                "system audio devices output microphone speakers default cycle shortcuts hotkeys",
            ),
            (
                "util-display",
                "Display Profiles",
                "system monitor layout resolution frequency refresh rate hdr orientation",
            ),
            (
                "util-awake",
                "Keep Awake",
                "system power sleep screen timer prevent standby",
            ),
            (
                "util-schedule",
                "Scheduled Actions",
                "shutdown restart lock sleep timer delay launch application",
            ),
            (
                "util-rules",
                "Automation",
                "system automatic foreground application rules switch display audio mouse always on top keep awake movie battery storage headphones disconnect",
            ),
        ],
    ),
];
pub fn system_actions() -> impl Iterator<Item = &'static Action> {
    const PAGES: &[Action] = &[
        (
            "system",
            "System · Auto HDR",
            "automatic hdr switching displays playback video steam",
        ),
        (
            "sys-game",
            "System · Game Mode",
            "block keys keyboard mouse buttons shortcuts games profiles",
        ),
        (
            "sys-cleanup",
            "System · Cleanup",
            "clean up disk drive space temporary files caches recycle bin",
        ),
        (
            "sys-utilities",
            "System · Utilities",
            "tools menu desktop storage power devices",
        ),
    ];
    PAGES.iter().chain(
        UTILITY_GROUPS
            .iter()
            .flat_map(|(_, entries)| entries.iter()),
    )
}

pub struct Tool {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub description: &'static str,
    pub keywords: &'static str,
    pub modes: &'static [&'static str],
    pub initial: &'static str,
    pub second: &'static str,
}
pub const TOOLS: &[Tool] = &[
    Tool {
        id: "contrast",
        name: "Contrast meter",
        group: "Colour",
        description: "Measure text legibility between two sRGB colours against WCAG thresholds.",
        keywords: "accessibility wcag foreground background",
        modes: &["Check", "Swap colours"],
        initial: "#292d28",
        second: "#eeece4",
    },
    Tool {
        id: "json",
        name: "JSON formatter",
        group: "Developer",
        description: "Indent or compact JSON while preserving number precision, duplicate keys and key order.",
        keywords: "pretty print validate minify",
        modes: &["Indent", "Compact"],
        initial: r#"{"unit":"px","values":[8,16,24]}"#,
        second: "",
    },
    Tool {
        id: "words",
        name: "Word counter",
        group: "Text",
        description: "Count words, Unicode characters, lines and UTF-8 bytes.",
        keywords: "writing statistics",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "base",
        name: "Number bases",
        group: "Developer",
        description: "Convert signed integers between binary, octal, decimal and hexadecimal.",
        keywords: "hex radix integer",
        modes: &["Decimal", "Hexadecimal", "Octal", "Binary"],
        initial: "255",
        second: "",
    },
    Tool {
        id: "type",
        name: "Type scale",
        group: "Typography",
        description: "Convert pixels and rem units using your root font size.",
        keywords: "font px rem css",
        modes: &["px → rem", "rem → px"],
        initial: "24",
        second: "16",
    },
    Tool {
        id: "codec",
        name: "Base64 codec",
        group: "Text",
        description: "Encode Unicode text or decode Base64 to UTF-8.",
        keywords: "encoding decode encode",
        modes: &["Encode", "Decode"],
        initial: "",
        second: "",
    },
    Tool {
        id: "image",
        name: "Image inspector",
        group: "Images",
        description: "Preview a PNG, JPEG, WebP, BMP, GIF or TIFF and measure its dimensions and average visible colour.",
        keywords: "png jpeg jpg file photo pixel rgb background",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "pdf-pages",
        name: "PDF organiser",
        group: "PDF",
        description: "Extract, reorder or repeat pages from one PDF. Enter page numbers or ranges, such as 3,1-2.",
        keywords: "split rearrange extract pages",
        modes: &[],
        initial: "1-z",
        second: "",
    },
    Tool {
        id: "pdf-merge",
        name: "Merge PDFs",
        group: "PDF",
        description: "Combine selected PDFs into one document in filename order. Number filenames to set the sequence.",
        keywords: "join combine organise",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "pdf-rotate",
        name: "Rotate PDF",
        group: "PDF",
        description: "Turn selected pages clockwise by 90 degrees. Enter a page range or use 1-z for all pages.",
        keywords: "rotate orientation",
        modes: &[],
        initial: "1-z",
        second: "",
    },
    Tool {
        id: "pdf-compress",
        name: "Compress PDF",
        group: "PDF",
        description: "Recompress streams and pack objects. Already optimized documents may see little size reduction.",
        keywords: "compress shrink optimize",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "video-gif",
        name: "Video to GIF",
        group: "Media",
        description: "Export a looping GIF at 12 fps, up to 480 pixels wide. Choose a start time and clip duration.",
        keywords: "animation mp4 webm mov gif",
        modes: &[],
        initial: "0",
        second: "5",
    },
    Tool {
        id: "audio-export",
        name: "Extract audio",
        group: "Media",
        description: "Save the first audio track from a local video as an MP3.",
        keywords: "sound audio extractor mp3",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "video-mute",
        name: "Mute video",
        group: "Media",
        description: "Copy the first video track into an MKV with audio removed.",
        keywords: "mute silent remove audio",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "video-trim",
        name: "Video trimmer",
        group: "Media",
        description: "Export a section of a video as MP4. Set the start time and duration in seconds.",
        keywords: "cut clip trim mp4",
        modes: &[],
        initial: "0",
        second: "10",
    },
    Tool {
        id: "video-frame",
        name: "Frame extractor",
        group: "Media",
        description: "Save a video frame at the selected time as a PNG.",
        keywords: "screenshot still frame image png",
        modes: &[],
        initial: "0",
        second: "",
    },
    Tool {
        id: "pdf-crop",
        name: "Crop PDF",
        group: "PDF",
        description: "Inset the visible page area of selected pages. Use one margin for every edge, or enter top, right, bottom, left in points. Hidden content stays in the PDF.",
        keywords: "crop margins trim pdf cropbox",
        modes: &[],
        initial: "1-z",
        second: "18",
    },
    Tool {
        id: "pdf-number",
        name: "PDF page numbers",
        group: "PDF",
        description: "Place consecutive numbers at the bottom centre of selected pages, in document order.",
        keywords: "number stamp footer pagination pdf",
        modes: &[],
        initial: "1-z",
        second: "1",
    },
    Tool {
        id: "pdf-images",
        name: "Images to PDF",
        group: "PDF",
        description: "Make one PDF page per image, in filename order. Transparent areas appear white.",
        keywords: "combine pictures convert photos jpeg png document",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "pdf-render",
        name: "PDF to PNG",
        group: "PDF",
        description: "Render one PDF page as a PNG. Set the page number and the size of the image’s longer edge.",
        keywords: "pdf to images render rasterize convert page bitmap",
        modes: &[],
        initial: "1",
        second: "1800",
    },
    Tool {
        id: "pdf-render-zip",
        name: "PDF pages to ZIP",
        group: "PDF",
        description: "Render up to 64 selected pages as PNGs and export them in one ZIP, in document order.",
        keywords: "pdf to images render archive batch png",
        modes: &[],
        initial: "1-z",
        second: "1800",
    },
    Tool {
        id: "pdf-preflight",
        name: "PDF preflight",
        group: "PDF",
        description: "Save a print inspection report with page boxes, embedded-font status and effective image resolution for the first 64 pages.",
        keywords: "print readiness fonts dpi bleed trim page boxes",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "url-codec",
        name: "URL encoder",
        group: "Developer",
        description: "Percent-encode UTF-8 URL components or form values, or decode them back to text.",
        keywords: "percent decode uri query urlencode",
        modes: &[
            "Encode component",
            "Decode component",
            "Encode form",
            "Decode form",
        ],
        initial: "RockyKit & tools",
        second: "",
    },
    Tool {
        id: "text-hash",
        name: "Text hash",
        group: "Developer",
        description: "Compute an SHA-256 or SHA-512 digest of the exact UTF-8 input.",
        keywords: "checksum sha256 sha512 digest",
        modes: &["SHA-256", "SHA-512"],
        initial: "",
        second: "",
    },
    Tool {
        id: "regex",
        name: "Regex tester",
        group: "Developer",
        description: "Find matches and show their UTF-8 byte positions. Rust regex supports inline flags such as (?m).",
        keywords: "regexp pattern search matches",
        modes: &["Match case", "Ignore case"],
        initial: "RockyKit 22 tools",
        second: "\\d+",
    },
    Tool {
        id: "uuid",
        name: "UUID generator",
        group: "Developer",
        description: "Generate a version 4 UUID using system randomness.",
        keywords: "random identifier guid",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "jwt-decode",
        name: "JWT decoder",
        group: "Developer",
        description: "Read the JSON header and payload from a three-part JWT. The signature stays unverified.",
        keywords: "token json base64url",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "colour-convert",
        name: "Colour converter",
        group: "Colour",
        description: "Get hex, RGB and HSL values from a hex or RGB colour.",
        keywords: "hex rgb hsl css",
        modes: &[],
        initial: "#b94c31",
        second: "",
    },
    Tool {
        id: "units",
        name: "Unit converter",
        group: "Developer",
        description: "Convert compatible length, mass, volume, speed, time, or temperature units. Enter a calculation such as 25 km to mi.",
        keywords: "measure weight metres mph celsius fahrenheit",
        modes: &[],
        initial: "25 km to mi",
        second: "",
    },
    Tool {
        id: "image-convert",
        name: "Image converter",
        group: "Images",
        description: "Convert PNG, JPEG, WebP, BMP, GIF or TIFF images. GIF and TIFF inputs use the first frame or page.",
        keywords: "format convert picture jpg png webp bmp gif tif tiff raster",
        modes: &["PNG", "JPEG", "WebP", "BMP", "GIF", "TIFF"],
        initial: "",
        second: "",
    },
    Tool {
        id: "image-resize",
        name: "Image resizer",
        group: "Images",
        description: "Fit an image within maximum width and height while preserving its aspect ratio. Saves a PNG.",
        keywords: "resize scale dimensions pixels thumbnail",
        modes: &[],
        initial: "1200",
        second: "1200",
    },
    Tool {
        id: "image-crop",
        name: "Image cropper",
        group: "Images",
        description: "Crop a rectangle using left, top, width and height in pixels. Coordinates start at the upper-left corner of the oriented image.",
        keywords: "trim crop rectangles image",
        modes: &[],
        initial: "0, 0, 256, 256",
        second: "",
    },
    Tool {
        id: "image-compress",
        name: "JPEG compressor",
        group: "Images",
        description: "Export a JPEG with the selected quality. Lower quality usually produces a smaller file.",
        keywords: "compress optimize image quality jpg",
        modes: &[],
        initial: "82",
        second: "",
    },
    Tool {
        id: "image-strip",
        name: "Metadata stripper",
        group: "Images",
        description: "Export a fresh PNG from the decoded pixels. Camera metadata, GPS tags and other embedded metadata are discarded.",
        keywords: "privacy exif gps metadata remove",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "audio-trim",
        name: "Audio trimmer",
        group: "Media",
        description: "Extract part of the first audio track as PCM WAV. Set the start time and duration in seconds.",
        keywords: "trim cut split audio clip",
        modes: &[],
        initial: "0",
        second: "10",
    },
    Tool {
        id: "audio-normalise",
        name: "Audio normaliser",
        group: "Media",
        description: "Normalize the first audio track to a target loudness and save a WAV using EBU R128 loudness normalization.",
        keywords: "normalize volume lufs loudness",
        modes: &[],
        initial: "-16",
        second: "",
    },
    Tool {
        id: "audio-waveform",
        name: "Waveform generator",
        group: "Media",
        description: "Render up to the first five minutes of an audio track as a 960 × 240 PNG waveform.",
        keywords: "wave form amplitude sound png",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "audio-convert",
        name: "Audio converter",
        group: "Media",
        description: "Convert the first audio track to WAV, MP3 or lossless FLAC.",
        keywords: "transcode wav mp3 flac audio convert",
        modes: &["WAV", "MP3", "FLAC"],
        initial: "",
        second: "",
    },
    Tool {
        id: "video-contact",
        name: "Video contact sheet",
        group: "Media",
        description: "Make a 3 × 3 PNG of video stills. Set the interval between sample frames in seconds.",
        keywords: "frame stills thumbnail grid contact sheet",
        modes: &[],
        initial: "5",
        second: "",
    },
    Tool {
        id: "pdf-booklet",
        name: "PDF booklet",
        group: "PDF",
        description: "Arrange pages two-up for a saddle-stitched booklet. Print the landscape output double-sided, flipping on the short edge. Interactive elements are omitted.",
        keywords: "booklet saddle stitch imposition print duplex",
        modes: &["A4", "US Letter"],
        initial: "18",
        second: "",
    },
    Tool {
        id: "subtitle-convert",
        name: "Subtitle converter",
        group: "Media",
        description: "Convert SRT and WebVTT. Multiply timestamps to correct timing drift, then apply a signed offset. SRT output drops WebVTT-specific styling and positioning.",
        keywords: "caption srt vtt timing drift scale retime fps ratio shift subtitles",
        modes: &["SRT", "WebVTT"],
        initial: "0",
        second: "1",
    },
    Tool {
        id: "audio-fade",
        name: "Audio fades",
        group: "Media",
        description: "Apply linear fade-in and fade-out to the first audio track, then export a PCM WAV.",
        keywords: "fade in out wav audio envelope",
        modes: &[],
        initial: "0.25",
        second: "0.25",
    },
    Tool {
        id: "image-tiles",
        name: "Image splitter",
        group: "Images",
        description: "Split an image into a grid of up to 64 PNG tiles and export them as a ZIP.",
        keywords: "slice tiles grid split sprite image",
        modes: &[],
        initial: "2",
        second: "2",
    },
    Tool {
        id: "qr",
        name: "QR generator",
        group: "Images",
        description: "Make a black-and-white QR code from text or a URL. Saves a PNG with a quiet zone around the code.",
        keywords: "qrcode qr code url png",
        modes: &[],
        initial: "https://example.com",
        second: "10",
    },
    Tool {
        id: "placeholder",
        name: "Placeholder image",
        group: "Images",
        description: "Create a solid-colour PNG at an exact width and height.",
        keywords: "image mockup dimensions placeholder background",
        modes: &[],
        initial: "1280 x 720",
        second: "#D9DFCF",
    },
    Tool {
        id: "morse",
        name: "Morse code",
        group: "Text",
        description: "Encode letters, numbers and common punctuation, or decode Morse. Use a slash between words.",
        keywords: "dots dashes encode decode telegraph",
        modes: &["Encode", "Decode"],
        initial: "RockyKit",
        second: "",
    },
    Tool {
        id: "phonetic",
        name: "NATO phonetic",
        group: "Text",
        description: "Spell letters using the international radiotelephony alphabet. Digits use their radiotelephony pronunciation.",
        keywords: "nato icao alphabet spelling radio alfa bravo",
        modes: &[],
        initial: "RockyKit 39",
        second: "",
    },
    Tool {
        id: "text-diff",
        name: "Text diff",
        group: "Text",
        description: "Compare two texts line by line. The output marks additions with + and removals with −.",
        keywords: "compare differences diff lines",
        modes: &[],
        initial: "first line\nold line",
        second: "first line\nnew line",
    },
    Tool {
        id: "password",
        name: "Password generator",
        group: "Other",
        description: "Generate a random password locally. Choose a length from 12 to 128 characters.",
        keywords: "random secret password generator credentials",
        modes: &["Letters and digits", "Include symbols"],
        initial: "24",
        second: "",
    },
    Tool {
        id: "paper-sizes",
        name: "Paper sizes",
        group: "Developer",
        description: "Look up ISO A0–A10 or common North American paper sizes in millimetres and inches.",
        keywords: "paper print iso a4 letter legal tabloid ledger",
        modes: &[],
        initial: "A4",
        second: "",
    },
    Tool {
        id: "line-height",
        name: "Line-height calculator",
        group: "Developer",
        description: "Multiply a font size in pixels by a unitless line-height value.",
        keywords: "typography css type leading spacing",
        modes: &[],
        initial: "16",
        second: "1.5",
    },
    Tool {
        id: "timecode",
        name: "Timecode calculator",
        group: "Media",
        description: "Add or subtract two non-drop-frame timecodes using an integer frame rate.",
        keywords: "timecode hh mm ss ff frames video",
        modes: &[],
        initial: "00:01:02:12 + 00:00:03:18",
        second: "30",
    },
    Tool {
        id: "image-clip",
        name: "Image clipper",
        group: "Images",
        description: "Trim fully transparent borders and save a PNG. Translucent pixels are preserved.",
        keywords: "alpha trim clip transparent padding remove border",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "image-stitch",
        name: "Image stitcher",
        group: "Images",
        description: "Join 2–16 images in filename order, with transparent padding on the shorter edges. Saves a PNG.",
        keywords: "join combine side by side vertical horizontal stack panorama montage",
        modes: &["Horizontal", "Vertical"],
        initial: "",
        second: "",
    },
    Tool {
        id: "image-social",
        name: "Social media cropper",
        group: "Images",
        description: "Centre an image in the selected aspect ratio and save it as a PNG at the cropped size.",
        keywords: "aspect ratio portrait square landscape instagram story",
        modes: &["1:1", "4:5", "16:9", "9:16", "3:2"],
        initial: "",
        second: "",
    },
    Tool {
        id: "image-favicon",
        name: "Favicon generator",
        group: "Images",
        description: "Fit an image into six square ICO sizes from 16 to 256 pixels with transparent padding.",
        keywords: "ico favicon icon browser website",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "image-base64",
        name: "Base64 image encoder",
        group: "Images",
        description: "Encode up to 16 MiB of original image bytes as a data URL and save it as text.",
        keywords: "base64 data uri url embed inline encode png",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "barcode",
        name: "Barcode generator",
        group: "Images",
        description: "Save a barcode as a PNG with quiet margins. EAN-13 accepts 12 digits or 13 with a valid check digit.",
        keywords: "barcode ean13 code39 code128 product label",
        modes: &["EAN-13", "Code 39", "Code 128"],
        initial: "590123412345",
        second: "",
    },
    Tool {
        id: "science",
        name: "Scientific calculator",
        group: "Developer",
        description: "Evaluate a numeric expression with arithmetic, powers, and functions such as sqrt, ln, and sin. Angles are in radians.",
        keywords: "calculator arithmetic expression evaluate scientific trigonometry",
        modes: &[],
        initial: "sqrt(81) + sin(PI / 2)",
        second: "",
    },
    Tool {
        id: "time-convert",
        name: "Time calculator",
        group: "Developer",
        description: "Convert Unix timestamps or RFC 3339 dates to a fixed UTC offset. For addition, enter a date and whole seconds separated by |.",
        keywords: "unix timestamp epoch seconds milliseconds time zone iso 8601 rfc3339",
        modes: &[
            "Unix seconds",
            "Unix milliseconds",
            "RFC 3339 date",
            "Add seconds",
        ],
        initial: "0",
        second: "+00:00",
    },
    Tool {
        id: "braille",
        name: "Braille converter",
        group: "Text",
        description: "Convert ASCII letters, digits and common punctuation to uncontracted Unicode Braille.",
        keywords: "translate braille ueb unicode grade 1 accessibility",
        modes: &[],
        initial: "RockyKit 123",
        second: "",
    },
    Tool {
        id: "http-status",
        name: "HTTP status",
        group: "Developer",
        description: "Find permanent IANA status codes by number or search for a phrase in their descriptions.",
        keywords: "http status code iana errors response rest api 404 500",
        modes: &[],
        initial: "404",
        second: "",
    },
    Tool {
        id: "meta-tags",
        name: "Meta tag generator",
        group: "Developer",
        description: "Generate an HTML title, description and Open Graph tags from plain-text fields.",
        keywords: "metadata seo open graph og social website title description html",
        modes: &[],
        initial: "RockyKit",
        second: "Offline desktop utilities",
    },
    Tool {
        id: "gradient",
        name: "Gradient generator",
        group: "Colour",
        description: "Enter 2–8 six-digit hex colours separated by spaces or commas. Copy a CSS linear or radial gradient.",
        keywords: "css background linear radial colour color stops",
        modes: &["Linear", "Radial"],
        initial: "#292D28, #B94C31",
        second: "45",
    },
    Tool {
        id: "palette",
        name: "Palette generator",
        group: "Colour",
        description: "Build tints, shades and analogous, complementary, triadic or tetradic palettes from a six-digit hex colour.",
        keywords: "colour color harmony hue tints shades hex analogous complementary triadic tetradic scheme",
        modes: &[
            "Tint and shade",
            "Analogous",
            "Complementary",
            "Triadic",
            "Tetradic",
        ],
        initial: "#B94C31",
        second: "",
    },
    Tool {
        id: "pdf-nup",
        name: "PDF N-up",
        group: "PDF",
        description: "Place 2, 4, 6 or 9 PDF pages on each A4 or Letter sheet. Pages follow document order and retain vector content for print.",
        keywords: "impose imposition handouts print grid multiple pages per sheet 2-up 4-up 6-up 9-up",
        modes: &["A4", "US Letter"],
        initial: "4",
        second: "18",
    },
    Tool {
        id: "pdf-text",
        name: "PDF text extractor",
        group: "PDF",
        description: "Extract embedded text from up to 64 selected PDF pages into a UTF-8 text file. Choose reading order or preserve spacing.",
        keywords: "pdftotext extract pdf copy plain text utf8 layout reading order",
        modes: &["Reading order", "Preserve layout"],
        initial: "1-z",
        second: "",
    },
    Tool {
        id: "subtitle-burn",
        name: "Subtitle studio",
        group: "Media",
        description: "Burn subtitles from an SRT or WebVTT file into an H.264 MP4. Choose or drop one video and one subtitle file. Set a signed offset in seconds.",
        keywords: "video hardsub hardcode captions subtitle burn mp4 libass srt webvtt",
        modes: &[],
        initial: "0",
        second: "",
    },
    Tool {
        id: "audio-info",
        name: "Audio inspector",
        group: "Media",
        description: "Export a JSON report with container, duration, audio codecs, sample rates, channels and bit rates when available.",
        keywords: "audio information atlas metadata ffprobe sample rate channels codec bitrate tracks",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "video-info",
        name: "Video inspector",
        group: "Media",
        description: "Export a JSON report with container, duration, stream codecs, dimensions, average frame rate and bit rates when available.",
        keywords: "video information atlas metadata ffprobe resolution fps codec bitrate streams",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "image-matte",
        name: "Matte generator",
        group: "Images",
        description: "Fit an entire image onto a canvas of the specified size. Set a solid hex colour or enter transparent. Saves a PNG.",
        keywords: "canvas padding square matte photo border fit contain",
        modes: &[],
        initial: "1080 × 1080",
        second: "#FFFFFF",
    },
    Tool {
        id: "image-carousel",
        name: "Seamless scroll generator",
        group: "Images",
        description: "Centre-crop a panorama into 2–10 equal, edge-to-edge tiles. Saves numbered PNGs in a ZIP.",
        keywords: "panorama instagram carousel equal tiles crop seamless swipe zip",
        modes: &["1:1", "4:5", "3:4"],
        initial: "3",
        second: "",
    },
    Tool {
        id: "image-watermark",
        name: "Watermarker",
        group: "Images",
        description: "Overlay a second image on the base image. Set its position, size and opacity. Saves a PNG.",
        keywords: "watermark stamp logo overlay composite alpha",
        modes: &[
            "Bottom right",
            "Bottom left",
            "Top right",
            "Top left",
            "Centre",
        ],
        initial: "25",
        second: "60",
    },
    Tool {
        id: "image-mask",
        name: "Image masker",
        group: "Images",
        description: "Cut out a circle, ellipse or diamond with a softened edge and transparent surroundings. Circle mode starts with a centred square crop.",
        keywords: "mask clip shape circle ellipse diamond silhouette transparent alpha",
        modes: &["Circle", "Ellipse", "Diamond"],
        initial: "",
        second: "",
    },
    Tool {
        id: "image-dither",
        name: "Image ditherer",
        group: "Images",
        description: "Use ordered dithering to reduce an image to 2, 4 or 16 grey levels while preserving alpha. Saves a PNG.",
        keywords: "monochrome bayer halftone grayscale posterize bitmap retro",
        modes: &["2 levels", "4 levels", "16 levels"],
        initial: "",
        second: "",
    },
    Tool {
        id: "image-noise",
        name: "Artwork enhancer",
        group: "Images",
        description: "Add monochrome or colour noise with an adjustable amount. The same seed reproduces the pattern on the same image.",
        keywords: "grain overlay film texture noise seeded random",
        modes: &["Monochrome", "Colour"],
        initial: "20",
        second: "42",
    },
    Tool {
        id: "image-palette",
        name: "Palette extractor",
        group: "Colour",
        description: "Find up to 12 dominant colours, weighted by opacity. Saves a text file of hex swatches.",
        keywords: "extract dominant colours colors swatches hex palette from image",
        modes: &[],
        initial: "6",
        second: "",
    },
    Tool {
        id: "image-cvd",
        name: "Colour blindness simulator",
        group: "Colour",
        description: "Export an sRGB image simulation of protanopia, deuteranopia or tritanopia as a PNG.",
        keywords: "colorblind colour vision red green blue accessibility protan deutan tritan",
        modes: &["Protanopia", "Deuteranopia", "Tritanopia"],
        initial: "",
        second: "",
    },
    Tool {
        id: "typography",
        name: "Typography calculator",
        group: "Typography",
        description: "Convert a measurement between px, pt, pc, inches, cm, mm, em and rem. Set the element and root font sizes for relative units.",
        keywords: "type scale px pt pica em rem measure unit conversion css typography",
        modes: &[],
        initial: "18 pt",
        second: "16, 16",
    },
    Tool {
        id: "glyph",
        name: "Glyph browser",
        group: "Typography",
        description: "Look up a character, hexadecimal code point or exact Unicode name. Browse ranges of up to 64 code points and see UTF-8 and UTF-16 encodings.",
        keywords: "unicode u+ codepoint character symbol unicode name emoji glyph",
        modes: &["Character or code point", "Unicode name", "Range"],
        initial: "U+1F680",
        second: "",
    },
    Tool {
        id: "font-info",
        name: "Font file explorer",
        group: "Typography",
        description: "Inspect names, metrics, glyph counts and variation axes in TTF, OTF, TTC or OTC files. Saves a JSON report.",
        keywords: "font info opentype truetype variable typeface metadata axes glyph count collection",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "scratchpad",
        name: "Text scratchpad",
        group: "Text",
        description: "Keep a transient plain-text draft. Trim, sort or deduplicate lines, or collapse whitespace, and copy the result.",
        keywords: "scratch pad note cleanup text line sort unique duplicates trim whitespace",
        modes: &[
            "Plain text",
            "Trim lines",
            "Sort lines",
            "Unique lines",
            "Collapse whitespace",
        ],
        initial: "",
        second: "",
    },
    Tool {
        id: "large-type",
        name: "Large type",
        group: "Typography",
        description: "Show a message or text sample in a large preview. Choose a size and copy the original text.",
        keywords: "large text display magnify legibility big signage sample typography",
        modes: &["32 px", "56 px", "88 px"],
        initial: "RockyKit",
        second: "",
    },
    Tool {
        id: "cipher",
        name: "Cipher decoder",
        group: "Text",
        description: "Decode Caesar, ROT13 or Atbash. Try all 25 nonzero Caesar shifts. Changes apply to the ASCII alphabet.",
        keywords: "cipher decode classic caesar rot13 atbash substitution shift",
        modes: &["Caesar", "ROT13", "Atbash", "All shifts"],
        initial: "Khoor, Zruog!",
        second: "3",
    },
    Tool {
        id: "cron",
        name: "Cron builder",
        group: "Developer",
        description: "Build or explain a five-field cron expression. Enter minute, hour, day of month, month and day of week separated by spaces or vertical bars.",
        keywords: "cron crontab schedule wildcard range step explain builder linux",
        modes: &["Build", "Explain"],
        initial: "*/15 | 9-17 | * | * | MON-FRI",
        second: "",
    },
    Tool {
        id: "file-inspect",
        name: "File inspector",
        group: "Files",
        description: "Check a file’s size and header signature, and preview its first 256 bytes in hex and ASCII.",
        keywords: "identify file type metadata magic bytes mime hex viewer binary header",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "table-data",
        name: "CSV and JSON converter",
        group: "Developer",
        description: "Convert CSV or TSV with a header row to JSON objects, or turn a JSON array of objects into a table. CSV and TSV cells stay text.",
        keywords: "csv to json json to csv tsv delimiter spreadsheet table tab separated data",
        modes: &["CSV → JSON", "JSON → CSV", "TSV → JSON", "JSON → TSV"],
        initial: "",
        second: "",
    },
    Tool {
        id: "zip-create",
        name: "ZIP creator",
        group: "Files",
        description: "Combine up to 64 files into a compressed ZIP archive. Each file goes at the top level of the archive.",
        keywords: "archive compress pack bundle zip create files deflate",
        modes: &[],
        initial: "",
        second: "",
    },
    Tool {
        id: "zip-list",
        name: "ZIP inspector",
        group: "Files",
        description: "List names, file sizes and compressed sizes in a ZIP without extracting its contents.",
        keywords: "archive browser list inspect zip contents directory file metadata compression",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-compress",
        name: "Video Compressor",
        group: "Media",
        description: "Estimate a video bitrate from the duration and target size. MP4 output size varies with the content.",
        keywords: "target size bitrate reduce megabytes mp4",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-convert",
        name: "Video Converter",
        group: "Media",
        description: "Choose a format and encoder. Hardware choices require a compatible GPU and driver.",
        keywords: "gpu hardware acceleration nvenc qsv amf h264 h265 vp9 webm mkv mp4",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-crop",
        name: "Video Cropper and Resizer",
        group: "Media",
        description: "Crop in pixels from the upper left, then resize proportionally. Leave either field blank to skip it. Use even dimensions.",
        keywords: "trim scale resolution rectangle aspect ratio",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-sync",
        name: "Subtitle Synchronization",
        group: "Media",
        description: "Preview cue times before and after adjustments. Negative values move subtitles earlier. Scale applies before the offset.",
        keywords: "timing delay offset drift captions reference video frame srt vtt",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-tonemap",
        name: "HDR to SDR",
        group: "Media",
        description: "Map tagged HDR video to standard BT.709 MP4. Choose a tone curve for the highlights.",
        keywords: "tone mapping convert pq hlg bt709 hable",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-animate",
        name: "Animated WebP and GIF Optimizer",
        group: "Images",
        description: "Reduce frame rate and width for looping WebP or GIF output. Processes the first two minutes.",
        keywords: "resize palette frames per second animation gif compression",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-denoise",
        name: "Audio Noise Reduction",
        group: "Media",
        description: "Reduce steady noise on the first audio track. Higher settings can affect speech.",
        keywords: "background hiss remove audio voice speech cleanup",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-bulk",
        name: "Bulk Image Processing",
        group: "Images",
        description: "Export a folder tree or up to 250 selected images, one at a time. Optional image watermark in the lower right. Existing files stay intact.",
        keywords: "images folder recursive batch resize compress watermark convert jpg png webp",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-preview",
        name: "Quick Preview",
        group: "Files",
        description: "Choose a file or enable Ctrl+Alt+Space for one selected file in Explorer. Preview images or text, plus PDF, video and audio with optional components.",
        keywords: "explorer file image text hex viewer pdf audio video waveform",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-rename",
        name: "Batch Rename",
        group: "Files",
        description: "Preview changes as you type. Use {name} for the original stem and {n} for a sequence. Find and replace applies to the stem. Extensions are preserved.",
        keywords: "change names files numbering replace pattern",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-hash",
        name: "File Checksum",
        group: "Files",
        description: "Calculate a checksum or compare it with the expected hexadecimal digest.",
        keywords: "file sha256 sha512 digest verify integrity",
        modes: &[],
        initial: "",
        second: "",
    },
    #[cfg(windows)]
    Tool {
        id: "util-compare",
        name: "Folder Comparison",
        group: "Files",
        description: "Compare relative paths and sizes, then hash equal-sized files. Links and offline placeholders are skipped.",
        keywords: "files directories diff compare identical",
        modes: &[],
        initial: "",
        second: "",
    },
];

pub fn positive_integer(value: &str, maximum: u32, label: &str) -> Result<u32, String> {
    value
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=maximum).contains(n))
        .ok_or_else(|| format!("{label} must be a whole number from 1 to {maximum}."))
}

pub fn matches(query: &str, label: &str) -> bool {
    matches_folded(&query.to_lowercase(), &label.to_lowercase())
}

pub fn matches_folded(query: &str, label: &str) -> bool {
    query.split_whitespace().all(|word| {
        let mut chars = label.chars();
        word.chars().all(|c| chars.by_ref().any(|s| s == c))
    })
}

pub fn rgb(text: &str) -> Result<[u8; 3], String> {
    let hex = text.trim().strip_prefix('#').unwrap_or("");
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Enter a six-digit hex colour, such as #292d28.".into());
    }
    Ok([0, 2, 4].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()))
}

fn luminance(colour: [u8; 3]) -> f64 {
    let [r, g, b] = colour.map(|x| {
        let c = f64::from(x) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    r * 0.2126 + g * 0.7152 + b * 0.0722
}

pub fn render(id: &str, input: &str, second: &str, mode: usize) -> Result<String, String> {
    if input.len() > 262144 || input.encode_utf16().count() > 65536 {
        return Err("Input exceeds 65,536 UTF-16 units.".into());
    }
    match id {
        "json" => format_json(input, mode == 1),
        "file-inspect" | "zip-list" => Ok(String::new()),
        "table-data" if input.is_empty() => Ok(String::new()),
        "table-data" => crate::table_data::convert(input, mode),
        "words" => {
            let lines = if input.is_empty() {
                0
            } else {
                1 + input.bytes().filter(|c| *c == b'\r' || *c == b'\n').count()
                    - input.matches("\r\n").count()
            };
            Ok(format!(
                "Words     {}\nCharacters     {}\nLines     {}\nUTF-8 bytes     {}",
                input.split_whitespace().count(),
                input.chars().count(),
                lines,
                input.len()
            ))
        }
        "base" => {
            let radix = *[10, 16, 8, 2].get(mode).ok_or("Select a valid base.")?;
            let s = input.trim();
            let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
            if digits.is_empty() || digits.len() > 512 || !digits.chars().all(|c| c.is_digit(radix))
            {
                return Err("Enter up to 512 digits in the source base.".into());
            }
            let n = BigInt::parse_bytes(s.as_bytes(), radix).ok_or("Invalid integer.")?;
            Ok(format!(
                "Binary   {n:b}\nOctal   {n:o}\nDecimal   {n}\nHexadecimal   {n:X}"
            ))
        }
        "codec" if mode == 0 => Ok(STANDARD.encode(input)),
        "codec" => {
            let clean: Vec<_> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
            let config = GeneralPurposeConfig::new()
                .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent)
                .with_decode_allow_trailing_bits(true);
            let bytes = GeneralPurpose::new(&alphabet::STANDARD, config)
                .decode(clean)
                .map_err(|_| "Invalid Base64.")?;
            String::from_utf8(bytes).map_err(|_| "Decoded bytes are not valid UTF-8.".into())
        }
        "type" => {
            let size = input.trim().parse::<f64>().unwrap_or(f64::NAN);
            let root = second.trim().parse::<f64>().unwrap_or(f64::NAN);
            if !size.is_finite() || !root.is_finite() || size < 0. || root <= 0. {
                return Err("Enter a nonnegative size and a positive root size.".into());
            }
            let value = if mode == 0 { size / root } else { size * root };
            if !value.is_finite() {
                return Err("Result exceeds the supported range.".into());
            }
            let rounded = format!("{value:.9e}").parse::<f64>().unwrap_or(value);
            Ok(format!(
                "{} {}",
                rounded,
                if mode == 0 { "rem" } else { "px" }
            ))
        }
        "contrast" => {
            let a = luminance(rgb(input)?);
            let b = luminance(rgb(second)?);
            let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            let grade = |limit| if ratio >= limit { "Pass" } else { "Fail" };
            Ok(format!(
                "{ratio:.2} : 1\n\nAA   normal text     {}\nAA   large text        {}\nAAA   normal text   {}\nAAA   large text      {}",
                grade(4.5),
                grade(3.),
                grade(7.),
                grade(4.5)
            ))
        }
        _ => crate::text_tools::render(id, input, second, mode),
    }
}

// Validate before rewriting only insignificant whitespace. RawValue avoids numeric conversion.
pub(crate) fn format_json(input: &str, compact: bool) -> Result<String, String> {
    serde_json::from_str::<&RawValue>(input)
        .map_err(|e| format!("JSON error at line {}, column {}.", e.line(), e.column()))?;
    let mut output = String::with_capacity(input.len());
    let mut quoted = false;
    let mut escaped = false;
    let mut depth = 0usize;
    let mut previous = ' ';
    for c in input.chars() {
        if quoted {
            output.push(c);
            if escaped {
                escaped = false
            } else if c == '\\' {
                escaped = true
            } else if c == '"' {
                quoted = false;
                previous = '"'
            };
            continue;
        }
        if c.is_ascii_whitespace() {
            continue;
        }
        if !compact {
            if c == ']' || c == '}' {
                depth = depth.saturating_sub(1)
            }
            let empty = matches!((previous, c), ('[', ']') | ('{', '}'));
            if !empty && (matches!(previous, '[' | '{' | ',') || matches!(c, ']' | '}')) {
                output.push('\n');
                output.extend(std::iter::repeat_n(' ', depth * 2))
            }
            if previous == ':' {
                output.push(' ')
            }
            if c == '[' || c == '{' {
                depth += 1;
                if depth > 128 {
                    return Err("Indent supports up to 128 nesting levels.".into());
                }
            }
        }
        output.push(c);
        quoted = c == '"';
        previous = c;
        if output.len() > 524288 {
            return Err("Indented output exceeds 512 KiB. Select Compact.".into());
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_preserves_tokens() {
        let s = r#"{"x":9007199254740993,"x":[{},1e+03,"a, \"b"]}"#;
        let pretty = render("json", s, "", 0).unwrap();
        assert_eq!(render("json", &pretty, "", 1).unwrap(), s);
        assert!(render("json", "[1,]", "", 0).is_err());
    }
    #[test]
    fn resource_limits() {
        assert!(render("words", &"x".repeat(65537), "", 0).is_err());
        assert!(
            render(
                "json",
                &format!("{}{}", "[".repeat(129), "]".repeat(129)),
                "",
                0
            )
            .is_err()
        );
        assert!(
            render(
                "json",
                &format!(
                    "{}{}0{}",
                    "[".repeat(100),
                    "0,".repeat(3000),
                    "]".repeat(100)
                ),
                "",
                0
            )
            .is_err()
        );
    }
    #[test]
    fn contrast_extremes() {
        assert!(
            render("contrast", "#000000", "#ffffff", 0)
                .unwrap()
                .starts_with("21.00")
        );
        assert!(render("contrast", "#gg0000", "#ffffff", 0).is_err());
        assert_eq!(luminance([0; 3]), 0.);
    }
    #[test]
    fn numbers() {
        assert!(
            render("base", "-FF", "", 1)
                .unwrap()
                .contains("Decimal   -255")
        );
        assert!(
            render("base", "9007199254740993", "", 0)
                .unwrap()
                .contains("20000000000001")
        );
        assert!(render("base", "2", "", 3).is_err());
    }
    #[test]
    fn type_scale() {
        assert_eq!(render("type", "24", "16", 0).unwrap(), "1.5 rem");
        assert_eq!(render("type", "1.5", "16", 1).unwrap(), "24 px");
        assert!(render("type", "16", "0", 0).is_err());
    }
    #[test]
    fn text_stats() {
        assert_eq!(
            render("words", "  Hi 🌋\r\n", "", 0).unwrap(),
            "Words     2\nCharacters     8\nLines     2\nUTF-8 bytes     11"
        );
    }
    #[test]
    fn unicode_codec() {
        let s = "\u{feff}مرحبا 🌋";
        assert_eq!(
            render("codec", &render("codec", s, "", 0).unwrap(), "", 1).unwrap(),
            s
        );
        assert!(render("codec", "/w==", "", 1).is_err());
        assert!(render("codec", "@", "", 1).is_err());
    }
    #[test]
    fn search_terms() {
        assert!(matches("cntr wc", "Contrast meter WCAG"));
        assert!(!matches("zyx", "xyz"));
    }
}
