# Changelog

## 0.4.0 — Windows utilities

- Added 18 grouped System utilities, including storage analysis, duplicate detection, desktop capture, startup management and an Uninstaller with selective leftover cleanup.
- Added Cleanup and Game Mode, including global and per-game input rules.
- Moved 12 media, image and file utilities into Workbench for a total of 101 tools on Windows. Use Ctrl+U for Utilities and Ctrl+K to search everywhere.
- Improved tray navigation and reduced tray memory use and repeated playback work.
- Added desktop and device automation, audio switching, display profiles and additional HDR diagnostics.

## 0.3.0 — Ridgeline

- Redesigned all 89 native tools with a searchable library, activity strip, compact mode, custom icons, colour options and keyboard navigation.
- Added default-on Steam HDR controls, individual exclusions and local video track metadata checks.
- Added a manual GitHub release check in Settings.

## 0.2.0 — Native prototype

Migrated the workbench and six utilities to Rust and Slint. Added native PNG/JPEG inspection, file selection, preview, drag handling and a cancellable background worker.

## 0.1.0 — Initial prototype

Established the RockyKit identity, tool catalog, searchable workbench, tabs, pins, themes and reference inventory.

## PDF and media exports

Seven new native workspaces bring the registry to fourteen tools. PDF exports include merge, extraction and reordering, clockwise rotation, and structural compression. Media exports include looping GIF, MP3 extraction and silent MKV. The optional checksum-pinned Windows qpdf and FFmpeg packages are installed in target/release/components. Exports use a single background child process, a cancellable temporary output and no-clobber publication. Four PDF and three media operations passed real-file integration tests. Manual file-picker and cancellation UI checks remain open.

## File drag-and-drop and video tools

- Added native file drop handling to the PDF and media workspaces, with per-tab input staging and an explicit export action.
- Added MP4 video trimming and single-frame PNG export.

## PDF editing and image conversion

- Added page cropping and sequential footer numbering for selected PDF pages.
- Added PNG/JPEG collection-to-PDF export and single-page PDF-to-PNG rendering.
- Bulk image drops on the Workbench now open Images to PDF. The optional component installer includes a checksum-pinned Poppler package.

- Added cancellable multi-page PNG export to ZIP and a PDF preflight text report.

## Text, image and audio expansion

- Added URL encoding, text hashing, regex matching, UUID generation, JWT decoding, colour conversion and unit conversion.
- Added image conversion, resizing, cropping, JPEG compression and metadata stripping. Image tools now accept WebP.
- Added audio trimming, loudness normalization, WAV/MP3/FLAC conversion, PNG waveforms and video contact sheets.

## Booklets, subtitles and utility tools

- Added print-ready booklet ordering, SRT/WebVTT conversion, and WAV fades.
- Added PNG tile archives, QR PNGs, solid-colour placeholders, line diffs, Morse, NATO phonetics, password generation, paper sizes, line height and timecode arithmetic.

## Image composition and developer utilities

- Added transparent-border trimming, centred aspect-ratio crops, multi-image stitching, ICO favicons, Base64 image data URLs and three barcode formats.
- Expanded the shared image decoder and converter to BMP, GIF and TIFF.
- Added scientific expressions, timestamp conversion, uncontracted Braille, HTTP status lookup, HTML meta tags, CSS gradients and colour palettes.

## PDF handouts and media inspection

- Added sequential 2-, 4-, 6- and 9-up PDF layouts and UTF-8 PDF text extraction.
- Added Subtitle studio with independent video and subtitle selection, mixed drag-and-drop and adjustable timing.
- Added audio and video inspectors with JSON format and stream reports.

## Image effects and colour analysis

- Added canvas mattes, equal carousel tiles and two-image watermarking.
- Added shape masks, grayscale ordered dithering, seeded grain, dominant-colour extraction and colour vision simulations.
- Extended Palette generator with triadic and tetradic colour harmonies.

## Text utilities and subtitle retiming

- Added Font file explorer, Glyph browser and Typography calculator.
- Added Large type, Text scratchpad, Cipher decoder and Cron builder.
- Subtitle converter accepts exact rational timing multipliers before applying the signed offset.

## Automatic HDR switching

- Added the System workspace and opt-in Windows tray operation.
- Added per-display HDR switching for selected games and supported video signals, including optional source adapters for Stremio and Nuvio.
