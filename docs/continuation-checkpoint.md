# Continuation checkpoint

The Windows build has 101 Workbench entries and 18 System utilities. Build and run using the README. The HDR test PC uses Rust 1.100.1 under `.toolchain` with the Visual Studio C++ tools and Windows SDK. The optional qpdf, FFmpeg and Poppler binaries live beside the release executable. Software is the default Slint renderer following the Windows comparison. [Performance](performance.md)

The PDF tools cover merge, page extraction and reordering, rotation, visible-area crop, numbered footers, compression, images to PDF, single-page PNG rendering, batch PNG export to ZIP, a preflight report for page boxes, fonts and image resolution, and UTF-8 text extraction. Saddle-stitch booklet and sequential 2-, 4-, 6- and 9-up layouts are available for A4 and Letter. Single-sheet zines and deeper checks for spot colour, transparency and PDF/X remain open.

Video stills and contact sheets export to PNG. Audio trimming, loudness normalization and fades export WAV. Audio conversion also supports MP3 and FLAC. Subtitle converter and Subtitle studio support SRT and WebVTT with signed offsets. The converter also accepts exact timing ratios, and the studio renders captions into H.264 MP4. Audio and video inspectors export JSON stream and container information. Automatic transcription remains open.

Image tools accept PNG, JPEG, WebP, BMP, GIF and TIFF with the first frame or page used for pixel operations. The image workspaces include alpha trimming, five centred aspect-ratio crops, stitching, ICO generation, Base64 data URLs and barcode PNGs. Other additions cover scientific expressions, timestamp conversion, uncontracted Braille, HTTP status, HTML meta tags, CSS gradients and colour palettes. The GIF and animated WebP optimizer supports resizing and frame-rate reduction. Frame-by-frame editing and additional formats such as JPEG XL remain open.

Image effects now include mattes, carousel tiles, watermarks, shape masks, ordered dithering and seeded noise. Palette extractor reports dominant hex colours weighted by opacity. Colour blindness simulation covers three sRGB vision modes, and Palette generator includes triadic and tetradic harmonies. Image tracing, background removal, perspective correction and interactive pixel sampling remain open.

The text tools now include transient scratchpad editing, large type, basic cipher decoding, and five-field cron expression building and explanation. Typography tools include unit conversion, Unicode lookups and font-file inspection. Compressed webfonts and Unicode keyword search remain open.

File inspector, CSV and JSON converter, ZIP creator and ZIP inspector run natively. The Workbench routes file-picker and drag-and-drop selections through the same logic. CSV and TSV preserve cell text, and JSON-to-table conversion preserves numeric spelling. File and ZIP reports stay in their tabs. ZIP creator writes a new archive through the cancellable export worker. CSV cleaning, archive extraction, batch renaming and richer editors are catalog gaps. [Utility comparison](tool-coverage.md#jellykit-utility-comparison)

Keep the existing native interaction checks in scope. The Windows file picker and PDF save flow passed a manual smoke test. Verify a physical Explorer-to-window drag, active-job cancellation, high-DPI layouts and screen readers. Profile scrolling and large image previews in both renderers. Review optional component licenses and notices before distribution. The retired React, Vite and Tauri sources remain available through the repository history.

The System workspace uses the pinned upstream discovery library for 14 local game sources. It has per-display tray controls, global shortcuts, game timing and pre-launch HDR, per-game Windows Auto HDR and NVIDIA RTX HDR controls, an optional RTX Video HDR rule, and on-demand RenoDX and Luma mod management. The watcher listens for Windows events and restores the display changes it owns.

The exported script passed SDR, PQ and HLG checks in mpv and the signed Stremio 5.0.28 shell. The regular, unmodified Nuvio 1.1.41 launcher passed local playback tests with a temporary profile. Embedded HDR10 and HLG media labels activated HDR and closing the player restored the display. The SDR fixture kept the original mode. Nuvio’s decoded transfer is available with the optional source bridge, which also passed end-of-file restoration in the earlier test. The user's actual stream, unlabelled stock Nuvio streams, the browser extension, hotplug and resume, real game mod installation, and driver-dependent features still need separate verification. [System guide](system-hdr.md) · [Coverage](tool-coverage.md#system-hdr-coverage)

Automatic video setup now prepares per-user scripts for standard mpv and mpv.net profiles and a Stremio profile when no custom setting exists. Preserved custom files take precedence. Explicit HDR labels are now enabled by default for recognized players, with an executable picker for other desktop players. Decoded video state takes precedence over label evidence. Browsers with protected streams and desktop apps with unlabelled playback still need an explicit HDR signal. [Player setup](system-hdr.md#automatic-video-playback)

The tray now shows and changes the System switches, with automatic exit when the Workbench is closed and no background switch is enabled. HDR mode selection, timed pause and editable keyboard shortcuts are available. Steam and Explorer launch integration, graphics-wide defaults and HDR mod verification in a real game are still open.

Tray activation uses the Windows notification callback and accepts both legacy clicks and version 4 activation. The watcher queues menu commands on its own event loop.

A fullscreen movie in stock Nuvio exposed neither a decoded transfer nor an HDR media label. The watcher now reports missing HDR evidence for visible Nuvio playback and recognizes additional explicit Dolby Vision labels. The stock player still needs an HDR signal for unlabelled streams.

Stock Nuvio checks now follow the visible playback root across episode changes. The watcher rereads eligible label-based playback every 1.5 seconds and distinguishes explicit SDR labels from missing evidence. Hidden player windows do not supply a decoded signal. The timer stays off outside eligible label-based playback, and HDR evidence is evaluated per episode.

Automatic game HDR matches installed Steam app IDs against a bundled Windows HDR catalog. The watcher discovers matching installs in the background and uses its existing process and display tracking. Manual entries remain available for other titles and for game-specific timing.

## RockyKit 0.3.0

The native Ridgeline and Signal redesign replaces the featured carousel with quick access, keyboard filtering and virtualized results. Settings retains the v1 schema with optional accent and compact fields. The manual release check shares the existing Windows HTTPS client. See [design](design-system.md) and [performance](performance.md).

Automatic Steam matching has an independent default-on switch and per-app exclusions. The video watcher adds embedded mpv recognition, more transfer labels and a bounded local header reader. Opaque stock Nuvio streams still require player evidence. No player patch or background update process is installed.

For Windows x64 packaging, build and test the locked MSVC release, then run `scripts/package-release.ps1` with PowerShell 7. It stages the small portable ZIP, the full ZIP with checksum-pinned components and SHA256SUMS.txt in a new directory under target. The optional Stremio regression test can reuse an existing RockyKit profile without replacing it.

Nuvio 1.1.44 can launch external mpv automatically for compatible streams. See [setup and limitations](system-hdr.md#nuvio-playback-through-mpv). The unlabelled stream regression test uses the existing real-mpv test variables and a loopback-only server. It requires no network access to a streaming provider. Leave Nuvio's player selection under the user's control.

## RockyKit 0.3.1

Windows x64 builds embed the Rust playback reader from `extras/hdr/nuvio-mpv`. The System page and tray share Auto HDR, video and **Built-in player HDR reader** controls. Keep player-specific details in the documentation. Existing enabled profiles preserve their decoder selection until explicitly enabled. The watcher reconciles the user setting only for normal preferences. [Setup and removal](system-hdr.md#nuvio-built-in-playback)

Use `ROCKYKIT_TEST_NUVIO_BACKEND=bundled` and leave `ROCKYKIT_TEST_STOCK_NUVIO` unset to run the isolated loopback fixture with the shipped reader. This sets the decoder path for the child processes only. The reader has its own locked test command. [Playback results](progress.md#built-in-nuvio-player)

## RockyKit 0.3.2

Manual update checks use the latest public release’s SHA256SUMS.txt when the GitHub API returns 403 or 429. Keep the small ZIP first and the full ZIP second in this manifest. Both must carry the same stable version. Run the ignored `updates::tests::published_release` test with `ROCKYKIT_CHECK_RELEASE` set to the expected published version or to `1` to require at least the current build.

## Watcher performance

The local build after 0.3.2 reuses automatic game matches until a preference or Steam library change. Local Matroska probes only return early for a complete Tracks element. Preserve the 512 KiB fallback and tests for delayed metadata, mixed child signals and file ownership. See [measurements](performance.md#watcher-playback-comparison).

## System tabs · local development

The local build keeps the 0.3.2 version. Publication is on hold. System pages are searchable actions in `src/tools.rs`. The Workbench tool count stays at 89. See [System features](system-tools.md) for tab navigation, input profiles, cleanup limits and tray lifecycle.

Game Mode uses the existing foreground event loop and optional v1 settings. One store lookup runs when global blocking becomes active. The guard releases its hooks when focus moves away. Cleanup scans on a short-lived worker, stores a bounded selection only in memory and discards it on navigation. Use the disposable fixture tests for deletion checks. Real Recycle Bin contents are outside the test fixtures.

### Storage Analyzer and Duplicate Finder

Open System → Utilities or use Ctrl+K. Folder scans run on demand, skip links and offline entries and stop on navigation. Storage shows logical totals, file types and up to 60 large files and folders each. Duplicate Finder compares nonempty sizes before streaming SHA-256, excludes hard-linked candidates and displays up to 500 matches. Show opens Explorer for review. The scanner has no delete operation.

### Automatic game settings, Audio Switcher and Display Profiles

Game Mode can confine the cursor and temporarily change pointer acceleration, speed, power plan, audio endpoints and saved screen geometry. Load the device choices on demand. The Windows default endpoint control requires PolicyConfig. Manual profiles include supported HDR states and revert after 15 seconds without confirmation. Auto HDR retains ownership during games. Device changes need hardware testing.

### Timers and file tools

Keep Awake and Scheduled Actions use one-shot Workbench timers. A scheduled launch uses a chosen executable. Closing the Workbench clears pending actions. File Locksmith reports Restart Manager results without ending processes. Batch Rename supports number and stem placeholders plus literal replacement. It checks the preview before confirmation and stops on the first error without replacing destination files.

### Screen tools and automation

Screen Colour Picker and Text Extractor capture the monitor under the pointer on demand. The Workbench minimizes before capture and releases its preview on navigation. Automation uses the tray foreground hook. Up to 32 executable rules can keep the screen awake, pin windows or apply temporary input, power, audio and display choices. Game rules take priority over matching actions. The Automation switch is in tray Preferences.

The local verification suite now has 124 tests. Set ROCKYKIT_UI_SAMPLES to a writable directory before running the software-renderer test to generate the OCR fixture. Run the Windows integration tests serially with the matching media components. Check Focus support, controller mappings, real app restoration, live audio and monitor switching on a dedicated desktop. The automatic watcher needs a normal restart after active playback. Publication remains on hold.

### Windows management

System Information queries WMI on demand. Startup Manager can move user Run entries into a reversible disabled registry key and open Windows startup settings. Uninstaller lists desktop registration records, reviews possible remaining folders and confirms the selected uninstall command. No folder cleanup is automatic.

### File and image utilities

Folder Comparison checks file contents by relative path. File Checksum streams SHA-256 or SHA-512 and verifies expected digests. Bulk Image Processing resizes and converts one image at a time with an optional watermark, up to 250 selected files or 10,000 in a folder tree. Existing destinations are preserved.

### Desktop utilities

Clipboard Manager keeps up to 20 text entries in memory with pinning and plain-text copy. Always on Top uses Ctrl+Alt+T. Quick Preview opens images, text or a binary sample by file picker or Ctrl+Alt+Space in Explorer. Listeners are opt-in for the Workbench session. Window Layouts stores up to eight named arrangements by process name and window class. Automation can temporarily place the focused window.

### Offline media utilities

Video Compressor estimates a target size. Video Converter offers software codecs and explicit hardware encoders. Video Cropper and Resizer, HDR to SDR, Animated WebP and GIF Optimizer and Audio Noise Reduction share a cancellable FFmpeg worker. Subtitle Synchronization previews up to 200 cues with scale and offset, then exports all cues. Media Duplicate Detection samples up to 1,000 items and reports possible matches for manual review. Images and subtitle timing use native code.

### Screen Recorder

On-demand desktop MP4 recording uses the optional FFmpeg component. Audio defaults off. Windows shared-mode capture can include the default microphone, system audio or both. Stop and save before leaving the tool. Temporary tracks are released on cancel. Recording stops at 30 minutes or 8 GiB.

### Device and power automation

Automation can pause the Windows media session on a selected output disconnect, warn once under 10 GiB on the system drive and use Power saver on battery. Each rule is opt-in. Device and power rules use Windows events. The storage check runs every five minutes only when enabled. Hardware information reuses two WMI connections per snapshot. The Windows test suite includes synthetic recording tracks and media conversion fixtures.

### Full utility checklist

The [System guide](system-tools.md) covers 30 utilities across Windows management, desktop productivity, media and automation. Bulk processing accepts recursive folders. Exact duplicate results offer preview and one confirmed recycle after both copies are verified. Similar media remains review-only. Quick Preview supports PDF pages, video frames and audio waveforms with the optional components. Subtitle timing can show a reference frame. The screen tools capture the monitor under the pointer. Startup and post-uninstall checks are advisory. Audio cycling and plain paste are optional shortcuts. The tray can keep the system and display awake for recognized playback or a selected application until it exits. Game Mode adds selectable plans, monitors, pointer settings and controller bindings. The new preferences are optional and compatible with the existing v1 files. Release remains on hold.

### Verification of the complete tool list

Cargo formatting and the locked local build passed. The Windows suite ran serially with optional components and reported 124 passed, including navigation through all 30 utilities at 740 × 560, changing duplicate files, hardware queries and synthetic audio and video. No real clipboard data, microphone, desktop recording, uninstaller, recycle operation or live game input was used to test the new tools. Real device changes, controller bindings and per-game restoration still need a hardware session. The existing tray watcher can be restarted after playback.

### Workbench file tools and Utilities navigation

On Windows, 12 file tools moved into Workbench under Media, Images and Files. All 101 Workbench tools support search, pins, recent tools and tabs. The moved tools accept appropriate local drops and release previews when you leave. Open System’s 18 utilities with Ctrl+U, the Utilities tab or the tray shortcut. The three groups fit at 740 × 560. Ctrl+F filters by name, category or keyword. Enter opens the first result. Tests cover keyboard access, every route, closing and reopening media drafts, and excluding input names from saved settings. The v1 preferences remain compatible. Release is on hold.

### Tray efficiency and verification

The [tray benchmark](performance.md) compares three normal builds and a separate pair of isolated observers during live fullscreen HDR. The updated tray used 15.88 MiB at idle and 15.90–15.91 MiB during windowed playback. Small icon resources now load without Windows image codecs on this PC. Event handling keeps the existing detection interval. The locked optimized build, formatting check and Windows suite passed with 125 tests. Display switching was not forced during measurement. Hardware-specific checks still depend on their opt-in fixtures.

### RockyKit 0.4.0 · Uninstaller

Review retains app-specific paths until the utility closes. After the registered process exits, a cancellable worker checks registration and shared locations, then scans for matching files, folders, shortcuts and registry entries. Check folder adds a bounded search for matching names and binary product metadata outside the installation directory. Results start unchecked. Removal requires confirmation and revalidation. The app recycles eligible files, permanently removes selected registry values and removes only empty containers. This adds no tray polling, persistent index or preference fields. See the [System guide](system-tools.md#review-uninstall-leftovers) for limits.

### 0.4.0 Windows checks

The locked optimized build passed 105 standard tests and the Windows run reported 132 passes with optional tests included. Hardware-specific checks still depend on their fixtures. Temporary files and a disposable registry key covered selection, changes after review and preservation of unrelated items. Additional checks covered overlapping install locations and matching the Windows product metadata of a differently named executable. No installed application was removed.
