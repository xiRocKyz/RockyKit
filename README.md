# RockyKit

A native offline utility workbench built with Rust and Slint. Use Ctrl+K to search 101 Windows Workbench tools and the System actions, or Ctrl+F to filter the current library. Use the arrow keys and Enter to open a match. Use **Open files…** on the Workbench or drop files onto the window. The worker reports progress and supports cancellation. Text inputs stay in memory. Appearance, pins and recent tool IDs are saved locally.

Get the [Windows x64 release](https://github.com/xiRocKyz/RockyKit/releases/latest). The smaller ZIP includes Auto HDR and all native tools. Choose the full ZIP for offline access to the optional PDF, audio and video components. Extract the ZIP and launch `rockykit.exe`. In **Settings**, choose a theme, accent colour and compact mode. **Check for updates** contacts GitHub only when clicked and offers the release page for a newer stable version. If GitHub limits API requests, RockyKit reads the package versions from the latest public checksum file.

**Workbench** groups video conversion, compression, crop and resize, subtitle sync, HDR to SDR and noise reduction under Media. Look in Images for GIF and WebP optimization and bulk processing. Files contains Quick Preview, checksums, folder comparison and batch rename.

**System** has four tabs. Press Ctrl+U or choose **Open Utilities** from the tray for direct access. See the [System guide](docs/system-tools.md) for limits, supported shortcuts and automatic restoration.

- **Utilities** groups 18 tools under Storage & apps, Desktop and Devices & power. Press Ctrl+F to search and Enter to open the first match. Choose **All utilities** to return.
- **Uninstaller** checks for leftover files, folders and registry entries after a desktop app is removed. It checks app references across local drives. Use **Check folder…** for an additional location. Review the [scan limits and removal steps](docs/system-tools.md#review-uninstall-leftovers). Files use the Recycle Bin. Registry changes and removal of empty folders are permanent and require confirmation.
- **Cleanup** starts on C: when available. Choose a local drive, select operations and scan for an estimate. Minimal selects old temporary files. Full includes all available operations, **including the entire Recycle Bin on that drive**. Reset clears all selections. Only a separate confirmed cleanup deletes anything.
- **Game Mode** blocks selected keys and combinations while a recognized game has focus. Use **All games** for global rules, or **Add game…** to choose an executable. A profile can inherit global rules or replace them. The switch works independently of HDR.
- **Auto HDR** controls automatic display switching. Its notification-area watcher switches HDR for catalogued Steam games, manually selected games and supported video players. **HDR-ready Steam games** defaults to on. Use **Manage games** to exclude individual Steam titles. Automatic video detection sets up compatible mpv and Stremio profiles and checks exposed local file headers and HDR media labels. System also offers game discovery, timing, HDR shortcuts and graphics controls. [System and playback setup](docs/system-hdr.md)

**Nuvio on Windows x64** can keep its built-in player and controls. Turn on **Auto HDR** to detect PQ and HLG even when episodes have no HDR label. If Nuvio is already running, reopen it once. If Auto HDR was on before upgrading, enable **Built-in player HDR reader** once in System. RockyKit uses Nuvio’s supported `NUVIO_LIBMPV_PATH` Windows user setting and its own bundled reader. Disabling this option removes RockyKit’s setting. Custom decoder selections take priority. [Details and limitations](docs/system-hdr.md#nuvio-built-in-playback)

## Run and verify

Double-click `target/release/rockykit.exe`, or run these PowerShell commands from the project root. The wrapper uses Rust under `.toolchain` when present and otherwise uses Cargo from `PATH`.

```powershell
.\scripts\cargo.ps1 build --locked --release
.\scripts\cargo.ps1 test --locked --release
.\target\release\rockykit.exe
```

On a configured Rust development machine, standard Cargo commands work directly. The Windows GNU build requires MinGW binutils including windres. MSVC builds require Visual Studio C++ tools and the Windows SDK. The default release uses Slint’s software renderer. Build with `--no-default-features --features gpu` to use the GPU renderer. See [coverage](docs/tool-coverage.md), [performance](docs/performance.md) and [the checkpoint](docs/continuation-checkpoint.md).

## PDF and video tools

Search for PDF organiser, Merge PDFs, Rotate PDF, Compress PDF, Video to GIF, Extract audio, Mute video, Video trimmer or Frame extractor. Drop files into a tool or use its file picker. Review the staged selection and choose Export to save to a new destination. Page ranges use one-based indices, commas, hyphens and `z` for the last page. Merge sorts files by path. Video to GIF exports a 1–30 second clip at 12 fps, fitting it within 480 × 480 pixels. Conversions run locally and can be cancelled in Tasks.

On Windows x64, run `.\scripts\install-components.ps1` once to install qpdf, FFmpeg and Poppler beside the release executable. Keep the components directory with the executable when moving it. The installer verifies the pinned archive checksums. The applications run offline after installation. To run the optional real-file tests use `.\scripts\cargo.ps1 test --release '--' '--include-ignored'`.

From the Workbench, one PDF opens PDF organiser, multiple PDFs open Merge PDFs, a video opens Video to GIF, and a supported image opens Image inspector. A fresh selection replaces the staged files in that tab. Closing the tab clears the selection. Video trimmer saves an H.264 MP4 with AAC audio when present. Frame extractor saves one PNG at the requested timestamp.

### Files and tabular data

- **File inspector** reports size, a recognized header signature and the first 256 bytes in hex and ASCII. Single files without a dedicated workspace open here.
- **CSV and JSON converter** takes pasted text or a UTF-8 CSV, TSV or JSON file. Delimited text needs a header row and keeps every cell as text. JSON needs an array of objects with the same unique keys and scalar values. Number spellings are preserved, and `null` becomes an empty field. Copy the result or save it to a new file. Inputs are limited to 65,536 UTF-16 units.
- **ZIP creator** bundles up to 64 files and 2 GiB of total input as top-level entries with unique names. A mixed selection on the Workbench opens it automatically.
- **ZIP inspector** lists names, compressed and original sizes, and encrypted entries in standard single-volume ZIPs with up to 4,096 entries and a 4 MiB directory. It reads directory metadata and leaves entry contents unopened.

### Additional PDF tools

- **Crop PDF** applies one margin to every side or accepts top, right, bottom and left margins in points. The margins follow the page as displayed, including after rotation. Cropping changes the visible area. Use a redaction tool to remove content permanently.
- **PDF page numbers** adds sequential footer numbers to the selected pages in document order. Set the starting number for the first selected page.
- **Images to PDF** makes a page for each supported image. Drop multiple images onto the Workbench to open it directly. Pages follow filename order and transparent pixels appear white.
- **PDF to PNG** renders one selected page, including its crop and rotation. Choose the longer image edge in pixels, up to 4096. This tool uses the optional Poppler component.
- **PDF pages to ZIP** renders up to 64 selected pages at the requested size and packages them as numbered PNGs in document order. Tasks shows progress and supports cancellation.
- **PDF preflight** exports a text report of page boxes, embedded-font status and image resolution for the first 64 pages. Both tools use Poppler.
- **PDF N-up** places 2, 4, 6 or 9 consecutive pages on each A4 or US Letter sheet. Choose the margin in points. The 2- and 6-up grids are landscape, and the 4- and 9-up grids are portrait. The export retains vector content for print.
- **PDF text extractor** exports UTF-8 text for up to 64 selected pages, with reading-order and spacing-preserving modes. It uses Poppler and requires an embedded text layer in the selected pages. Scans without a text layer require OCR first.

### Image, audio and text tools

Image converter supports PNG, JPEG, lossless WebP, BMP, GIF and TIFF. Image tools work with the first frame of a GIF and the first page of a TIFF. Decoded images are limited to 64 MiB per input and 24 megapixels. Image resizer preserves aspect ratio and keeps small inputs at their existing size. Image cropper takes pixel coordinates. JPEG compressor takes a quality from 1 to 100. Metadata stripper writes a PNG from the displayed pixels.

Audio trimmer, Audio normaliser, Waveform generator, Audio converter and Video contact sheet use the optional FFmpeg component. Drop an audio file on the Workbench to open Audio trimmer. Waveform generation renders the first five minutes. The contact sheet samples a 3 × 3 grid.

The text tools include URL percent encoding, SHA-256 and SHA-512, regex matching, UUID v4, JWT payload inspection, colour conversion and unit conversion. The JWT decoder displays parsed data and indicates that the signature is unverified.

### Booklets, subtitles and generators

PDF booklet arranges up to 256 source pages for saddle stitching, with blank pages added at the end as needed. It fits two pages on each landscape A4 or Letter side. Print double-sided with short-edge flipping and fold the sheets. The output is for print and omits interactive elements.

Subtitle converter supports SRT and WebVTT in UTF-8 or BOM-marked UTF-16. Apply a timing multiplier from 0.1 to 10, such as the exact ratio `1000/1001`, followed by a signed offset in seconds. A multiplier of `1` keeps the original timing scale. Captions that end before zero are skipped, and cues that cross zero are clipped. Exporting to SRT drops WebVTT-specific positioning and styles. Audio fades adds adjustable fade-in and fade-out in a WAV export.

**Subtitle studio** takes a video and one SRT or WebVTT file. Drop both onto the Workbench to open it, or add them individually in the studio. It saves an H.264 MP4 with rendered captions and the first audio track when present. The studio uses the same signed offset as Subtitle converter and converts captions to SRT before rendering, so WebVTT-specific positioning and styles are omitted. Rendering uses the optional FFmpeg component with libass.

**Audio inspector** and **Video inspector** export JSON reports using ffprobe from the FFmpeg component. Reports include available format and stream details, such as duration, codecs, video dimensions and average frame rate, or audio sample rates and channel counts.

Image splitter saves up to 64 numbered PNG tiles in a ZIP. QR generator and Placeholder image export PNGs from the workspace fields. The shared text editor also supports line-level diff, Morse code, NATO phonetics, password generation, paper sizes, line height and integer-frame-rate timecode arithmetic.

### Image composition and developer utilities

- **Image clipper** trims fully transparent borders. **Social media cropper** centres the crop at one of five aspect ratios. **Image stitcher** accepts 2–16 images by picker or drag-and-drop in filename order and saves a horizontal or vertical PNG.
- **Favicon generator** writes a six-size ICO. **Base64 image encoder** exports a data URL from up to 16 MiB of original image bytes. **Barcode generator** exports EAN-13, Code 39 and Code 128 as PNGs.
- **Scientific calculator** evaluates floating-point expressions. **Time calculator** accepts Unix seconds, Unix milliseconds and RFC 3339 dates, with a fixed UTC offset for the result. **Braille converter** supports ASCII letters, digits and common punctuation.
- **HTTP status** searches a bundled snapshot of permanent codes by number or phrase. **Meta tag generator**, **Gradient generator** and **Palette generator** produce text ready to copy. [IANA HTTP Status Code Registry](https://www.iana.org/assignments/http-status-codes/http-status-codes.xhtml)

### Image effects and colour analysis

- **Matte generator** fits an image onto a canvas of the chosen dimensions with a solid colour or transparent padding. **Seamless scroll generator** centre-crops a panorama and saves 2–10 equal tiles with a 1:1, 4:5 or 3:4 aspect ratio in a ZIP.
- **Watermarker** accepts a base and overlay image. The picker asks for them in that order. Dropping two images stages them in filename order. Use **Swap images** to exchange the roles. Choose the position, relative size and opacity.
- **Image masker** cuts a circle, ellipse or diamond. **Image ditherer** uses ordered dithering to produce 2, 4 or 16 grey levels. **Artwork enhancer** adds seeded monochrome or colour noise. Compositing and effects write 8-bit RGBA PNGs.
- **Palette extractor** exports up to 12 dominant hex colours, weighted by opacity. **Palette generator** also supports triadic and tetradic palettes.
- **Colour blindness simulator** applies full-severity protan, deutan or tritan simulation to sRGB pixels and writes an 8-bit PNG. [Machado, Oliveira and Fernandes model](https://profs.ic.uff.br/~laffernandes/content/publications/journal/2009_tvcg_15%286%29/machado_oliveira_fernandes-tvcg-15%286%29-2009-corrected.pdf)

### Typography, text and scheduling

- **Font file explorer** opens from a dropped TTF, OTF, TTC or OTC and exports JSON with face names, metrics, glyph counts and variation axes. Files are limited to 32 MiB and collections to 64 faces.
- **Glyph browser** looks up single characters, hexadecimal code points and full Unicode names. It renders ranges of up to 64 code points and shows UTF-8 and UTF-16 encodings for single results. **Typography calculator** converts eight units, using element and root font sizes for em and rem.
- **Text scratchpad** keeps a draft in memory until its tab closes and can trim, sort or deduplicate lines. **Large type** previews text at three sizes. **Cipher decoder** supports Caesar, ROT13 and Atbash.
- **Cron builder** validates or explains five-field expressions with weekday and month names, ranges, lists and steps. [Cronie crontab format](https://github.com/cronie-crond/cronie/blob/master/man/crontab.5)
