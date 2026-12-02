# Migration progress

A native release executable launched on Windows. Thirteen release-mode tests passed, covering the six computational tools, settings recovery, bounded input, the Slint state bindings and image inspection including cancellation. Build dependencies are installed under .toolchain on D:. UI code and registry are independent of the previous application stack. The original vector assets, inventory and regression expectations were carried forward.

The native file picker, file-drop event handler, clipboard action and system settings integration are implemented. End-to-end manual checks of these interactions, screen readers, multiple DPIs and frame timing remain open. JSON editing is plain text. Advanced workspace transitions and file workflows remain on the roadmap. Automated approval review blocked permanent deletion of the obsolete web project files and dependencies. They remain in the checkout and are excluded from the Cargo application.

## PDF and media exports

Seven new native workspaces bring the registry to fourteen tools. PDF exports include merge, extraction and reordering, clockwise rotation, and structural compression. Media exports include looping GIF, MP3 extraction and silent MKV. The optional checksum-pinned Windows qpdf and FFmpeg packages are installed in target/release/components. Exports use a single background child process, a cancellable temporary output and no-clobber publication. Four PDF and three media operations passed real-file integration tests. Manual file-picker and cancellation UI checks remain open.

## Drag-and-drop and video editing

PDF and media workspaces accept native file drops and share an input list with the native picker. Bulk PDF drops stage one merge selection. A single PDF or video dropped on the Workbench opens its default tool. Video trimmer exports H.264 MP4 and Frame extractor saves a PNG. The Windows smoke test selected a PDF through the native picker, saved the export through the native destination dialog and validated the result with qpdf. Automated tests cover staged file routing and real video exports. A physical Explorer-to-window drag remains a manual check.

## PDF editing and image conversion

The native registry now has twenty tools. Crop PDF applies margins in displayed orientation to selected pages. PDF page numbers adds sequential footer text. Images to PDF converts PNG and JPEG collections, and PDF to PNG renders one selected page through the optional Poppler component installed beside the Windows release.

All 18 release tests passed, including real exports, invalid selections, inherited and rotated page geometry, image transparency, and existing video/PDF operations. qpdf validated the generated PDFs. Visual inspection of five rendered pages confirmed asymmetric crops, upright bottom-centred numbering on both orientations, and white compositing of transparent pixels.

## Batch PDF rendering and print inspection

The native registry now has twenty-two tools. PDF pages to ZIP renders up to 64 selected pages in document order and shows per-page progress. PDF preflight reports page boxes, font embedding and effective image resolution for the first 64 pages. The final Windows release opened successfully. All 18 release tests passed again, including reading both PNGs from a real ZIP export, cancellation after the first page, and generating a preflight report.

## Image, media and text expansion

Added 17 tools for a total of 39. Image and media workspaces reuse the shared staging, export dialog and worker. Audio drops from the Workbench open Audio trimmer. Text tools share the editor, results and copy controls.

All 20 release tests passed. Real-file tests checked the image encoders, resize and crop geometry, metadata removal with decoded pixel equality, WAV trimming and normalization, audio codecs, waveform and contact-sheet dimensions, and earlier PDF and media exports.

## Booklets, subtitles and utility tools

Added 13 tools for a total of 52. The new PDF booklet lays out relative page order for two-sided saddle-stitch printing. The subtitle converter handles SRT and WebVTT with signed offsets. Audio fades exports WAV. Image splitting, QR codes, placeholder images and seven text utilities reuse the existing file and text workspaces.

All 26 release tests passed, including real WAV fades, fileless PNG generation, image tile coverage, a subtitle file round trip, and booklet rasterization. The Windows release launched. Visual inspection confirmed all four sides of a five-page booklet fixture, including the rotated source page and blank padding.

## Image composition and developer utilities

Added 13 tools for a total of 65. The image workspaces share the existing staged file list, export worker and save dialog. BMP, GIF and TIFF work throughout the still-image tools. Seven developer, text and colour tools share the local editor and clipboard workflow.

**Native verification.** All 29 release tests passed with the local qpdf, FFmpeg and Poppler components. The new checks cover image output geometry and alpha, ICO sizes, Base64 byte equality, barcode margins, text algorithms and Slint file staging for TIFF and GIF. The rebuilt release executable opened a responsive RockyKit window on Windows.

**Browser verification.** This round exercised the native application on Windows. Browser checks apply to the earlier web workbench.

## PDF handouts and media inspection

Added five tools for a total of 70. PDF N-up shares the booklet's vector placement code. PDF text extraction uses Poppler. Subtitle studio accepts one video and one subtitle via separate pickers or a mixed drop, and the inspectors export selected FFprobe fields.

**Native verification.** All 31 release tests passed. The FFmpeg fixture checked subtitle timing against decoded frames and verified the retained audio and stream reports. qpdf accepted the N-up output, and both rendered A4 sheets were inspected for page order, margins, rotation and blank slots. Slint tests exercised mixed drop staging and replacement. The rebuilt Windows executable opened a responsive RockyKit window.

**Browser verification.** Browser checks apply to the earlier web workbench. The test run exercised the native Windows application.

## Image effects and colour analysis

Added eight tools for a total of 78. Image effects use the same bounded decoder and staged exports as the existing image suite. Carousel tiles share the PNG archive pipeline. Watermarking labels the two file roles and can swap them. The existing Palette generator gained triadic and tetradic harmonies.

**Native verification.** All 33 release tests passed. New checks verified carousel tile edges and dimensions, watermark compositing and file roles, exact mask and matte geometry, retained alpha, reproducible noise, and known colour simulation and palette results. The rebuilt release opened a responsive RockyKit window on Windows.

**Browser verification.** This round exercised the Windows executable. Browser checks apply to the earlier web workbench.

## Text utilities and subtitle retiming

Added seven tools for a total of 85. Font file explorer uses the existing staged file export workflow. Unicode lookup and text utilities run locally. Subtitle converter applies an exact rational multiplier to cue times and WebVTT inline timestamps before the signed offset.

**Native verification.** All 38 release tests passed. New checks covered actual TTF and TTC reports, malformed font rejection, Unicode encodings, typography conversions, text operations, Cronie day-field rules, and exact subtitle scaling. The Slint test checked font drop routing and Large type draft cleanup. The rebuilt Windows executable opened a responsive RockyKit window.

**Browser verification.** The test run exercised the native Windows application. Browser checks apply to the earlier web workbench.

## System and automatic HDR switching

Added a System workspace and a headless notification-area watcher for Windows. It uses selected executable paths and playback signals to request HDR per display. The agent responds to Windows events and process exits and verifies mode changes. Stremio and Nuvio source adapters report decoded PQ or HLG playback. The mpv script can mark standalone player windows and send the same state to RockyKit over a local pipe for embedded playback.

**Native verification.** All 43 release tests passed, and the rebuilt Windows executable opened a responsive window through the System launch path. Windows desktop tests covered watcher startup, status, stop, local pipe sender identity and read-only display discovery. A two-second idle sample in game-only mode recorded 0 ms of watcher-thread CPU. Real mpv decoded verified SDR, PQ and HLG clips and cleared its HDR signal at end-of-file with keep-open enabled. The local pipe also carried the expected SDR, HDR and SDR sequence. Both player source patches passed apply checks against their pinned revisions. Full playback tests in Stremio and Nuvio and physical switching on an HDR-capable display remain open.

**Browser verification.** This round exercised the native Windows application and player transport. Browser extension behavior was outside the integration tests.
