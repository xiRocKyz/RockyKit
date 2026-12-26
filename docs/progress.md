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

## HDR features and Windows resource use

Reused Huedra’s Valve KeyValues parser and adapted its library discovery, fullscreen assessment and batched display changes. System can import Steam and Epic games, select always-on HDR for the primary or all displays, require fullscreen video and opt into individual streaming sites. The tray can toggle each HDR-capable display. The watcher subscribes only to relevant events and retains signed-in session checks for the local player pipe.

**Native verification.** The locked release built with Rust 1.100.1 and MSVC. The standard test run passed 39 tests. All 48 passed with the optional PDF and media components and desktop checks. Windows 11 build 26300.9974 with an RTX 5080 identified the DQO27360 and DFI27360 as HDR-capable. The interactive primary-display test verified an SDR-to-HDR switch and restoration on quit. Windows reported HDR after 838 ms and returned to SDR 838 ms after the stop request in the measured run. A selected test executable enabled physical HDR, kept it after minimizing and losing foreground focus, and returned the display to SDR after exit.

**Playback verification.** Real mpv and the signed Stremio 5.0.28 Rust shell played local SDR, PQ and HLG fixtures with the exported script. Stremio used a loopback test page to drive its built-in player. SDR left the display in SDR, and PQ and HLG enabled it and released HDR at end-of-file. Stremio held HDR during pause. The pinned Nuvio bridge compiled with MSVC and WebView2 1.0.4370.26. A JVM harness ran the patched bridge with Nuvio’s bundled libmpv and verified the same SDR, PQ and HLG signals, including pause and cleanup at end-of-file. The full installed Nuvio app, the Huedra browser extension, sleep and wake, and monitor reconnect remain open checks.

**Performance verification.** The software renderer used about 30 MiB working set, versus 82–145 MiB with the GPU renderer on this PC, and became the default. The updated headless watcher used roughly 14 MiB working set with no CPU time recorded during ten-second idle samples. Two three-second samples during standalone mpv playback also recorded 0 ms CPU in the watcher. [Performance measurements](performance.md)

### Installed Nuvio 1.1.41

Confirmed the original Nuvio process loaded its stock bridge while RockyKit was watching for playback. The patched bridge matched all 42 Java native exports and was tested with the same libmpv binary as the installed package. The installed launcher loaded the patched bridge from a separate working directory in both an isolated profile and the normal profile after a restart. [Nuvio setup](system-hdr.md#use-the-hdr-bridge-with-nuvio-1141-on-windows)

The installed player's built-in playback test opened local seven-second SDR, PQ and HLG clips with the patched bridge and a temporary profile. The watcher left the displays in their original modes for SDR. PQ and HLG each activated HDR on the player's display, and Windows reported the original modes again at end-of-file. System now describes the browser extension generically.

### Normal Nuvio launches and game controls

Stock Nuvio 1.1.41 reported the same DXGI output space for SDR, HDR10 and HLG during playback with the desktop in SDR. The embedded mpv window exposes the current media label. The watcher now uses that label for explicit HDR indicators while giving decoded metadata priority when available. The stock-launch test kept SDR in SDR, activated HDR for labelled HDR10 and HLG clips, and restored both displays after the test player closed. The user's episode was outside the fixture test.

RockyKit now uses the pinned upstream game discovery, process launch, mod and Windows graphics helpers. System has start and end delays, launch with HDR and shortcut export, per-executable graphics choices, and RenoDX and Luma lookup and installation controls. The release executable measured 26.3 MB. Catalog downloads happen only after a mod lookup. Regular game and video watching remain event-driven. The opt-in RTX Video HDR rule checks active audio while a supported player is fullscreen.

The locked release passed 38 standard tests and all 49 tests with the optional components and desktop checks enabled. Desktop checks verified a game’s start delay, post-exit hold and pre-launch HDR on physical displays. The primary-display test measured activation after 698 ms and restoration after 1,039 ms. The watcher thread recorded 0 ms of CPU time in the two-second idle sample. A temporary mod fixture verified file replacement and restoration from its backup. Actual driver-profile writes and mod installation in a real game remain open verification.

### Automatic setup across desktop video players

Automatic HDR now stages its decoded-transfer script in the standard per-user mpv and mpv.net profiles. Compatible Stremio releases can load a small RockyKit profile when no custom mpv configuration was selected. Setup never replaces an existing player file. Disabling video detection removes only the files matching RockyKit's original contents. The generated scripts run inside the player and reuse the watcher’s existing local pipe.

HDR media labels are enabled by default for recognized desktop players. An explicit executable selection extends label detection to another player. Decoded SDR or HDR, including embedded mpv signals, takes precedence over inferred labels. Browser tabs keep their separate extension-marker rules.

The stock mpv test loaded RockyKit’s automatically staged script from an isolated standard profile and switched for unlabelled PQ and HLG clips while leaving SDR in SDR. The signed Stremio 5.0.28 shell loaded RockyKit’s managed profile and reported HDR activation and release. The test restored Stremio’s pre-test profile state. Stock Nuvio 1.1.41 passed the SDR and labelled HDR10 and HLG fixture checks again.

The final locked release passed all 52 test functions. The rerun exercised physical game timing, display restoration, stock Nuvio and stock mpv. Stremio’s physical test passed in the earlier run before its managed profile was enabled for the normal account. The updated watcher restarted and the standard mpv, mpv.net and Stremio files were verified in the signed-in profile.

### Tray controls and repository cleanup

The tray can change the same preferences as System and shows the effective on or off state of each switch. The tray restores automatic display changes and exits when its background features are off and the Workbench has closed. System supports editable keyboard shortcuts. The tray supports timed pauses and direct mode selection. The repository now contains the native Rust and Slint project. The earlier web prototype is in Git history, and machine-specific handover notes can stay outside the tracked tree.

The standard release suite passed 41 tests. The optional component and Windows desktop run passed with the physical playback tests left opt-in. The System window opened successfully, and Windows accessibility exposed the live tray's on or off labels and mode, streaming and pause menus. The tray lifecycle test covered timed pause, manual resume, disabling Automatic HDR with a Workbench window present, keeping the tray alive for another enabled feature, and exiting when that last feature was turned off with the Workbench closed.

The tray callback now handles Explorer notifications delivered directly to its window procedure and queues menu work on the event loop. It understands both the legacy and version 4 notification formats and returns focus to the notification area after cancellation. Regression tests cover direct command delivery and both icon activation formats.

The previous release failed to open a menu when the callback was delivered directly to its window procedure. The rebuilt watcher handled the same delivery with a version 4 context-menu event. Two successive mouse selections in the native popup first changed the Fullscreen only preference and then restored its original value.

### Fullscreen Nuvio playback without an HDR label

The reported movie met the fullscreen rule in stock Nuvio. Its playback window exposed no decoded transfer, HDR label or recognized HDR badge through Windows accessibility. The watcher now reports unavailable HDR evidence for visible Nuvio playback. The label parser also recognizes compact Dolby Vision names, Dolby Vision codec identifiers and the contextual `2160p.DV` naming pattern. Explicit SDR labels and decoded SDR retain precedence.

The release test suite passed. RockyKit’s restarted watcher reported the missing format while the same movie continued playing fullscreen.

## File and data utilities

Added File inspector, CSV and JSON converter, ZIP creator and ZIP inspector for a total of 89 tools. The Workbench’s native file picker and drag-and-drop route CSV, TSV and JSON to the converter, ZIPs to the archive listing, unassigned single files to the header inspector, and mixed selections to the archive creator. The converter keeps delimited cells as text and reads JSON numbers without floating-point conversion. Reports and data drafts are transient. ZIP creation uses the existing progress, cancellation and safe publication workflow.

## HDR evidence across Nuvio episodes

The watcher keeps the visible Nuvio playback window when the same process shows an auxiliary window. It checks late or silent label changes every 1.5 seconds during eligible label-based playback. The label reader handles slash-separated release data, combined Dolby Vision and HDR tags, and explicit SDR or negated HDR tags. Tests cover changes on the same embedded player window, ignored hidden signals and decoded SDR taking precedence over a label. Stock Nuvio exposes no automatic transfer signal for an episode with no explicit label.

The Windows release built and the suite reported 63 passes with installed components. After restarting only RockyKit, the reported episode was still fullscreen. The rebuilt watcher reported unavailable HDR evidence. The cached and direct player labels agreed and lacked explicit HDR markers, and the accessibility check found no HDR badge.

## Automatic Steam game HDR

The Automatic HDR switch now discovers Steam installations with HDR advertised in a bundled public catalog. Steam app ID and install directory matching run locally. Unknown games continue to require manual selection. The fixture checks that a listed installed game matches while unlisted IDs, mismatched manifests and incomplete installs are excluded.

## Ridgeline and Signal

The native shell uses a search-first library, virtual rows, lazy vector icons, paged tabs, compact mode, four accent options, contextual editor and export layouts, and collapsible System panels. Slint software-renderer tests exercise full-size and compact windows, Ctrl+F, Ctrl+K, keyboard scrolling, tool launches, switch input and file staging with synthetic content. The Settings update check uses the stable public GitHub release and runs only on demand.

The Steam switch and per-title overrides preserve manual entries and timings. Local video fallback checks bounded track headers on a worker. Real SDR, PQ and HLG fixture headers were checked in MKV and MP4. No network stream is fetched by this fallback.

The Windows 0.3.0 release passed 58 default tests and a 72-test run with optional components. Hardware checks ran in separate passes for game timing with a test executable, mpv, Stremio 5.0.28 and the installed stock Nuvio launcher version 1.1.44. Nuvio switched for labelled PQ and HLG clips, left an SDR fixture alone and restored the original display modes. The [Windows player source](https://github.com/NuvioMedia/NuvioDesktop/blob/e0625970a7e5770780c90afb5daf435492607394/composeApp/src/desktopMain/native/windows/player_bridge.cpp) still reads the decoded transfer internally. These checks do not establish detection of unlabelled remote streams.

Both ZIPs were extracted and compared with their source files. The full package passed PDF page selection, rendering, text extraction, font and image queries, video transcoding and stream inspection.

## Unlabelled Nuvio streams

The installed Windows 1.1.44 launcher played unlabelled HTTP fixtures in an isolated profile. Its embedded player exposed the same basename for SDR, PQ and HLG Matroska video. No URL or decoded transfer was visible, and it ignored the standard mpv profile script. The current Windows bridge sets `config=no`. A cache for reusing links is optional and describes past selections, so it cannot establish the current stream by itself.

A separate harness used the installed build's external player selection, command and playback monitor configuration with a temporary mpv installation. Consecutive streams with the same loopback URL and same forced media title produced the expected RockyKit status transitions for SDR, PQ, HLG and SDR. HDR was released at the end of each HDR clip. This verified the player handoff and watcher with controlled streams. A real provider, navigation through Nuvio's menus and watch progress sync were outside this test.

The locked release passed all 58 default tests. The optional suite reported 73 passes with the real mpv tests enabled. The new loopback regression ran with label detection disabled and verified the two HDR requests, release after each and both SDR decisions. The regular tray watcher resumed afterward.

## Built-in Nuvio player

Nuvio Desktop 1.1.44 on Windows accepts a [libmpv path at startup](https://github.com/NuvioMedia/NuvioDesktop/blob/0.1.44-beta/composeApp/src/desktopMain/native/windows/player_bridge.cpp#L586-L614). An isolated test selected a 113 KiB Rust adapter through this option. Nuvio kept its own native bridge, player controls and bundled libmpv decoder. The adapter observed changes to decoded gamma and end-of-file, then published a single state on the existing player window. It did not open a playback control socket, request media or start a second player.

Both direct file and loopback HTTP checks passed on the two-display test PC. For HTTP, Nuvio's smoke window played SDR, PQ, HLG and SDR from the same URL in consecutive launches. Media labels were disabled. The watcher verified the original display modes for both SDR samples, activation on the playback display for each HDR sample and restoration at end-of-file. No persistent environment setting was needed for these tests.

### RockyKit 0.3.1

The regular Windows x64 build embeds the reader. An explicit Auto HDR activation with video enabled selects it for compatible Nuvio launches through the user's `NUVIO_LIBMPV_PATH` setting. The **Built-in player HDR reader** switch in System and the tray allows an independent opt-out. All in-app labels and status messages use generic player wording. A previously enabled 0.3.0 profile keeps its decoder selection until a user enables the new option or re-enables automatic playback. Existing custom paths take priority.

The release build passed 61 default tests and the desktop run reported 76 passes with the Nuvio fixture enabled. Other environment-gated tests may return early. The separate playback crate passed its transfer-classification test. The setup tests exercise staging, rollback and cleanup with a simulated setting. Physical tests use a temporary process environment and the same staged reader. Persistent Explorer propagation, streaming providers, in-app episode navigation and later Nuvio versions remain unverified.

A second playback run checked format changes within each uninterrupted stream. FFmpeg remuxed seven seconds of SDR, seven seconds of PQ or HLG, then 21 seconds of SDR as a single MPEG transport stream. FFprobe confirmed both transfer functions in each fixture. On the original unlabelled HTTP path, Nuvio requested HDR in the middle section and released it before the end of each stream. The displays returned to their initial modes and the regular tray watcher resumed.

### RockyKit 0.3.2

GitHub accepted the 0.3.1 release and verified both package hashes. The live update test encountered an exhausted anonymous API quota. The public latest-release checksum file remained available. Manual checks now handle 403 and 429 by reading at most 4 KiB from that fixed address. The two package names must agree on a numeric stable version. The fallback rejects malformed manifests and never opens a URL supplied by a response. Update checks still require a click and never download a package.

The release build passed 62 default tests. The optional run reported 77 passes with the live update check enabled for the published 0.3.1 release while the API quota was exhausted. The earlier physical playback run covered the same reader and HDR code. Both archive sizes and checksums were checked against the staged files.

### Watcher performance

Compared the pre-reader release, 0.3.2 and the local optimized watcher with the Workbench closed. Steam scans avoid the repeated primary library and refresh per-process matches on settings or library changes. Confirmed SDR skips redundant monitor checks while preserving explicit overrides. The player setup compares owned files in 4 KiB chunks. Matroska header reads grow from 4 KiB to 32 KiB and finally 512 KiB when needed. Tests cover track data at all three offsets, truncated elements, a later decoded HDR marker and differences beyond the initial file chunk. [Benchmark](performance.md#watcher-playback-comparison)

### System workspace

Added independent Auto HDR, Game Mode and Cleanup tabs and made them searchable in the command palette. The tray now exposes the two master switches alongside four groups of less frequent controls. Game Mode shares the foreground watcher, supports per-game overrides and leaves keyboard and mouse hooks uninstalled outside matched games. Cleanup uses a temporary worker and explicit review. It rechecks the volume, file identity, location and write time and skips locked items. [Usage and scope](system-tools.md)

All 85 Windows tests passed, including the optional desktop checks. The fixture suite verifies native hook registration and removal, exact modifiers, profile inheritance, cleanup presets, file identity, locked files, hard links and automatic tray exit. Render checks cover 1180 × 820 and 740 × 560. Input filtering inside individual games and emptying a live Recycle Bin remain untested.

The existing publication remains unchanged. This work is local pending a release request.

### Storage Analyzer and Duplicate Finder

Open System → Utilities or use Ctrl+K. Folder scans run on demand, skip links and offline entries and stop on navigation. Storage shows logical totals, file types and up to 60 large files and folders each. Duplicate Finder compares nonempty sizes before streaming SHA-256, excludes hard-linked candidates and displays up to 500 matches. Show opens Explorer for review. The scanner has no delete operation.

### Automatic game settings, Audio Switcher and Display Profiles

Game Mode can confine the cursor and temporarily change pointer acceleration, speed, power plan, audio endpoints and saved screen geometry. Load the device choices on demand. The Windows default endpoint control requires PolicyConfig. Manual profiles include supported HDR states and revert after 15 seconds without confirmation. Auto HDR retains ownership during games. Device changes need hardware testing.

### Timers and file tools

Keep Awake and Scheduled Actions use one-shot Workbench timers. A scheduled launch uses a chosen executable. Closing the Workbench clears pending actions. File Locksmith reports Restart Manager results without ending processes. Batch Rename supports number and stem placeholders plus literal replacement. It checks the preview before confirmation and stops on the first error without replacing destination files.

### Screen tools and automation

Screen Colour Picker and Text Extractor share an on-demand primary display capture. The Workbench minimizes before capture and releases its preview on navigation. Automation uses the tray foreground hook. Up to 32 executable rules can keep the screen awake, pin windows or apply temporary input, power, audio and display choices. Game rules take priority over matching actions. The Automation switch is in tray Preferences.

### Windows verification

All 95 release-mode tests passed on Windows including optional fixtures, temporary batch rename cases, native audio and display enumeration, and Windows OCR on a generated Cleanup preview. The tray now offers direct audio routing and the HDR status reports signal categories without file names. Game profiles can request Windows Focus, check two optional XInput chords, and ask a selected background app to close and optionally reopen. No system shutdown, background app closure, hardware switching or controller presses were exercised on the user's desktop.

### Windows management

System Information queries WMI on demand. Startup Manager can move user Run entries into a reversible disabled registry key and open Windows startup settings. Uninstaller lists desktop registration records, reviews possible remaining folders and confirms the selected uninstall command. No folder cleanup is automatic.

### File and image utilities

Folder Comparison checks file contents by relative path. File Checksum streams SHA-256 or SHA-512 and verifies expected digests. Bulk Image Processing resizes and converts up to 250 images sequentially, with an optional watermark. Existing destinations are preserved.

### Desktop utilities

Clipboard Manager keeps up to 20 text entries in memory with pinning and plain-text copy. Always on Top uses Ctrl+Alt+T. Quick Preview opens images, text or a binary sample by file picker or Ctrl+Alt+Space in Explorer. Listeners are opt-in for the Workbench session. Window Layouts stores up to eight named arrangements by process name and window class. Automation can temporarily place the focused window.

### Offline media utilities

Video Compressor estimates a target size. Video Converter offers software codecs and explicit hardware encoders. Video Cropper and Resizer, HDR to SDR, Animated WebP and GIF Optimizer and Audio Noise Reduction share a cancellable FFmpeg worker. Subtitle Synchronization previews up to 200 cues with scale and offset, then exports all cues. Media Duplicate Detection samples up to 1,000 items and reports possible matches for manual review. Images and subtitle timing use native code.

### Screen Recorder

On-demand desktop MP4 recording uses the optional FFmpeg component. Audio defaults off. Windows shared-mode capture can include the default microphone, system audio or both. Stop and save before leaving the tool. Temporary tracks are released on cancel. Recording stops at 30 minutes or 8 GiB.

### Device and power automation

Automation can pause the Windows media session on a selected output disconnect, warn once under 10 GiB on the system drive and use Power saver on battery. Each rule is opt-in. Device and power rules use Windows events. The storage check runs every five minutes only when enabled. Hardware information reuses two WMI connections per snapshot. All 107 Windows tests passed with synthetic recording tracks and media conversion fixtures.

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
