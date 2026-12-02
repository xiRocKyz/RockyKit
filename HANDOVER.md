# RockyKit handover

**Snapshot:** 2026-12-03 · `main` at `5e83496` · native package version `0.2.0`

The owner has cloned RockyKit onto a second Windows PC with HDR-capable hardware. Open that clone in a **local** Codex chat and use this file as the starting context. The owner chose a Markdown handover after stopping the SSH chat transfer.

> Read this handover, `AGENTS.md`, `README.md`, `docs/continuation-checkpoint.md`, and `docs/system-hdr.md`. Continue from the existing Rust and Slint implementation. Build and run RockyKit on this PC, then validate physical HDR switching and restoration before testing Stremio and Nuvio. Check which toolchains and players are already installed, set up the required dependencies, and record what you actually verify. Continue the Workbench backlog from the coverage matrix after the HDR checks.

## Project decisions and owner priorities

- **Brand and purpose.** The project started as Workshop. The owner chose **RockyKit** for the display name. It is a fast, private, offline desktop utility suite with its own interface, initially targeting Windows. Delphi Tools is the functional reference. The goal is incremental coverage of its web and Rust CLI catalogs while adding native workflows. [Delphi Tools](https://delphi.tools/) · [Web source](https://github.com/1612elphi/delphitools) · [CLI source](https://github.com/1612elphi/delphitools-cli)
- **Native stack.** The owner replaced the initial Tauri, React, TypeScript and Vite plan with Rust, Cargo and Slint. The native entry point is [`src/main.rs`](src/main.rs), and [`build.rs`](build.rs) compiles [`ui/app.slint`](ui/app.slint). Use direct Rust integration with Slint callbacks, models and event-loop messages. Cargo excludes the earlier web workbench. Its sources remain in the checkout after an approval review rejected permanent deletion. See the [architecture](docs/architecture.md) and [engineering decisions](docs/decisions.md).
- **Visual identity.** Preserve the precision-instrument and Swiss editorial direction. The custom Slint controls use warm limestone and porcelain surfaces, graphite dark tones, restrained burnt-orange accents, editorial headings and technical monospace labels. Keep keyboard navigation and Full, Reduced and Disabled motion settings. Use short, interruptible property animations. [Design system](docs/design-system.md) · [Motion system](docs/motion-system.md)
- **Efficient implementation.** The owner asked to add more tools with less duplicated effort. Reuse the shared editor, file staging, export and worker paths where they fit. Follow [`AGENTS.md`](AGENTS.md). Register tools with accurate descriptions and search terms in [`src/tools.rs`](src/tools.rs). Keep processing testable and bounded, preserve numeric precision, and clear drafts and previews on close. Use the existing versioned preferences. Keep private drafts, clipboard contents and playback data out of settings and diagnostics.
- **Resource use and privacy.** Keep core processing offline, with local file handling and lightweight startup. Keep work off the UI thread and prefer bounded jobs, lazy workspaces and event-driven background activity. Install heavy components only when needed. Original engineering targets include cold and warm startup at or below 500 ms and 250 ms, a 30–60 MB idle working set, near-zero idle CPU and GPU activity, 60+ FPS interactions where supported, and a base installer around 15 MB. These are goals to measure on documented hardware. [Performance baseline](docs/performance.md) · [Security notes](docs/security.md)

## Run on the new PC

The previous PC used Rust and MinGW under the ignored `.toolchain` folder because space was limited for Visual Studio. A fresh clone needs its own toolchain. Use the Windows GNU toolchain with MinGW binutils including `windres`, or Rust MSVC with the Visual Studio C++ build tools and Windows SDK. The wrapper uses `.toolchain` when present and otherwise invokes Cargo from `PATH`. Build and launch from the clone in PowerShell.

```powershell
.\scripts\cargo.ps1 build --locked --release
.\scripts\cargo.ps1 test --locked --release
.\target\release\rockykit.exe --system
```

On a configured Rust machine, `cargo build --locked --release` and `cargo test --locked --release` also work. For the PDF and media workflows, the Windows x64 component script installs checksum-pinned qpdf, FFmpeg and Poppler beside the executable. These components are optional for HDR. Launch the app and run the desktop-dependent checks from the signed-in Windows session with the physical display attached.

```powershell
.\scripts\install-components.ps1
.\scripts\cargo.ps1 test --release '--' '--include-ignored'
```

`target` and `.toolchain` are machine-local. For a hardware smoke test with an existing Windows build, copy `target/release/rockykit.exe` to the new PC. Copy the adjacent `components` folder as well for PDF and media tests. Use the [README](README.md) for build and tool instructions.

## Automatic HDR Switching

The owner wanted a **System** section beside **Workbench** for opt-in features, including features that keep running after the main window closes. The first feature is **Automatic HDR Switching**. The owner explicitly allowed reuse of Huedra’s source and asked for performance improvements, bug fixes and detection of actual HDR content in Stremio and Nuvio. RockyKit adapts Huedra’s foreground-window, display and title approaches and preserves its Apache 2.0 notice. RockyKit’s feature changes the Windows HDR display setting. Windows’ similarly named Auto HDR enhances SDR games. [System setup](docs/system-hdr.md) · [Huedra provenance](THIRD-PARTY-NOTICES.md)

### What is implemented

- The per-user Windows tray watcher runs the same executable with `--hdr-agent`, without opening a Slint window. It responds to Windows window and process-exit events, coalesces bursts, and verifies the display state after a switch. Pause, Open System and Restore HDR and Quit are available from the tray. **Start with Windows** is a separate opt-in.
- Selected game executables request HDR on the display that owns their window. A game keeps its request across Alt-Tab and releases it on exit. The watcher restores changes it owns, preserves a display that started with HDR enabled, and respects a manual switch back to SDR during that request.
- Supported players can signal the decoded transfer function. PQ and HLG request HDR. Confirmed SDR overrides a title hint. The request persists while paused and clears at the end of playback, when the player closes, or when playback becomes SDR. Video detection and title hints have their own settings. A Windows display mode switch can briefly blank the screen.
- **mpv and mpv.net** use the script exported from System. It sends a one-byte state over a per-profile, same-session Windows named pipe, and the watcher associates the sender PID with the player window. Export a fresh script on the new PC and reselect game executables there. The script contains a connection address derived from the local preferences path.
- **Stremio Desktop** has a custom mpv configuration path in Windows builds from `v5.0.28`. Point its configuration at the exported `rockykit-hdr.lua`. External mpv and the optional Qt shell patch are alternate integration paths. The Qt patch was checked against `c3a8bcb`.
- **Nuvio Desktop** has a Windows native player bridge patch for the decoded transfer function. Build and test it from the pinned `2d7f9d9` upstream revision. The stock build previously examined keeps that information inside its player bridge and disables external players. Stock native detection is still open. An edition that can launch external mpv can use the script.
- **VLC, MPC-HC, MPC-BE and PotPlayer** can use optional title hints. Chromium and Firefox-family browsers can use Huedra’s explicit HDR title marker. Treat those signals as hints and keep actual decoded playback detection the priority.

Core policy and preferences live in [`src/hdr.rs`](src/hdr.rs), with [agent](src/hdr/agent.rs), [display control](src/hdr/display.rs), [playback signal](src/hdr/signal.rs), [startup](src/hdr/startup.rs) and [UI actions](src/hdr/ui.rs) under `src/hdr/`. The [mpv Lua template](extras/hdr/rockykit-hdr.lua), [Stremio patch](extras/hdr/stremio-shell.patch) and [Nuvio patch](extras/hdr/nuvio-desktop.patch) are under `extras/hdr/`. The [setup guide](docs/system-hdr.md) records the exact upstream revisions and configuration steps.

### What was verified on the original PC

- **Native.** All **43 release tests** passed with the optional components installed. The rebuilt Windows executable launched successfully into System. Tests covered watcher startup, status and stop, named-pipe sender identity, and read-only display discovery. Real mpv decoded SDR, PQ and HLG fixtures, sent the expected signals, and cleared the HDR request at end-of-file with keep-open enabled. Both player patches passed apply checks. The original test desktop exposed **zero** HDR-capable displays.
- **Performance.** A two-second idle sample in game-only mode recorded 0 ms of watcher-thread CPU time. The original PC’s final release executable was 23,301,120 bytes. The earlier [native baseline](docs/performance.md) was measured on a smaller build, with repeated launches at 267–269 ms and a working set around 63 MiB. Measure the current build afresh.
- **Browser.** Browser workbench checks belong to the earlier web implementation. Huedra’s browser extension was outside the native HDR integration run. [Detailed test history](docs/progress.md)

### Test next on the HDR-capable PC

1. Record Windows version, GPU and driver, monitor model and whether Windows exposes HDR for that display. Build and launch the native app in the interactive desktop session. Confirm access to the tray watcher and start with a known HDR setting.
2. With a selected game, verify HDR enables on the right display, stays on through Alt-Tab, and restores after the game exits. Test a display already in HDR and a manual switch back to SDR. Exercise Pause, Restore HDR and Quit, sleep and wake, monitor reconnect, and moving between displays if a second monitor is available.
3. Export the mpv script from this PC. Try known SDR, HDR10/PQ and HLG clips. Observe the player’s decoded transfer, RockyKit’s status and Windows’ HDR setting. Verify pause, end-of-file, HDR-to-SDR transitions and closing the player. Confirm actual video presentation separately from the display mode.
4. Repeat the playback cases inside **Stremio’s built-in player** with custom mpv config. Build **Nuvio Desktop with the pinned patch** and repeat there. Document player versions, adapter used, observed result and any blocker. Patch application and standalone mpv transport are the completed checks so far.
5. Measure watcher CPU and memory in game-only and video-enabled modes during sustained idle and active playback. Record switching latency and any unnecessary display toggles. Compare the current Workbench renderer with the optional software feature when profiling the app.

## Workbench coverage and backlog

The owner specifically asked for PDF tools, Video to GIF, drag-and-drop and broader tool coverage. RockyKit now has **85 native tools**. `Ctrl+K` searches the tool registry. A single PDF drop on the Workbench opens PDF organiser, multiple PDFs open Merge PDFs, a video opens Video to GIF, an audio file opens Audio trimmer, and a supported image opens Image inspector. File selectors and native drops share the same staging. The Tasks panel reports export progress and supports cancellation. The file-picker-to-PDF-export smoke test passed on Windows and qpdf validated the saved output. Automated checks covered grouped drops and mixed staging. A physical Explorer drag and UI cancellation during an active export are still pending.

| Area | Available | Open examples |
| --- | --- | --- |
| PDF and print | Merge, extract and reorder, rotate, crop, number, compress, images to PDF, PDF raster and text export, preflight, booklets and vector N-up | Full PDF editing, single-sheet zines, spot-colour, transparency and PDF/X checks |
| Video and audio | Video to GIF, trim, frame export, contact sheets, audio extraction and removal, audio conversion, normalization, fades, waveforms, stream inspection, subtitle conversion and burn-in | Automatic transcription, screen and voice recording |
| Images and colour | Still-image conversion and inspection, resize, crop, composition, masking, dithering, palettes, colour vision simulation, QR and barcodes | Image editor, background removal, perspective correction, tracing, SVG optimisation, clipboard images, pixel sampling, animated image editing and JPEG XL |
| Text and developer | Local text transforms, scratchpad, Unicode and font inspection, typography and time calculators, Cron Builder, Regex, encoding, hashing and HTML or CSS generators | Document conversion, Markdown editor, algebra and graph calculators, Request Builder, remaining language and typography tools |

Use the [coverage matrix](docs/tool-coverage.md) for exact scope and upstream mappings. At the handover snapshot it lists 26 planned web entries and six planned CLI entries with overlap. Larger productivity items include batch and queued jobs, retries, split workspaces, saved presets, custom shortcuts and reusable or visual workflows. Native checks still include high DPI, screen readers, frame pacing, a real Explorer drop and cancellation through the UI. Distribution work includes Windows packaging, signing, updates and license review for Slint and optional binaries. Update the checkpoint, progress and coverage matrix when a feature changes, and record native and browser verification separately. [Roadmap](ROADMAP.md) · [Continuation checkpoint](docs/continuation-checkpoint.md)
