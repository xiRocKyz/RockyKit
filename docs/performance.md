# Native performance baseline

## Tray process after the Workbench and Utilities changes

The Windows x64 tray runs independently of the Workbench. The numbers below exclude the Workbench, media player and decoder. Working set includes shared DLL pages. Private bytes measure private committed memory. A CPU counter delta of zero means Windows did not charge a full measurable increment during the sample. Cycle deltas can still reveal background work.

### Standard executables

The same Windows session ran each local optimized executable with `--hdr-agent` and the same Auto HDR settings. Each phase settled for four seconds before 12 one-second samples. Local SDR and PQ fixtures looped in a small silent mpv window. The harness checked the transfer marker and the watcher’s reason flags. Fullscreen only stayed enabled, so the PQ test exercised detection while waiting for fullscreen. The last phase changed the title with the playback clock to exercise the WinEvent path. The comparison below uses b7dd703, the immediately preceding Workbench build.

| Phase | Working set, before → after | Private committed, before → after | CPU, before → after | Million cycles/s, before → after |
| --- | ---: | ---: | ---: | ---: |
| Idle | 17.65 → 15.88 MiB | 2.99 → 2.87 MiB | 0 → 0% | 0 → 0 |
| SDR | 17.68 → 15.91 MiB | 2.98 → 2.86 MiB | 0 → 0% | 0.149 → 0.146 |
| PQ | 17.68 → 15.90 MiB | 2.95 → 2.83 MiB | 0 → 0% | 0 → 0 |
| PQ with changing title | 17.68 → 15.90 MiB | 2.95 → 2.83 MiB | 0.128 → 0% | 5.18 → 4.48 |

CPU percentages use one logical CPU as 100%. The changing-title case used about 14% fewer cycles in this run. Short CPU samples are sensitive to counter granularity and background activity. Earlier launches of b7dd703 used 16.76 MiB at idle, so the absolute working set varies across launches.

For an additional baseline, the local 754213a executable used 16.62 MiB at idle, 16.65 MiB during SDR and 16.64 MiB during both PQ phases. Its private memory was 2.93, 2.92, 2.90 and 2.90 MiB respectively. The changing-title run used 5.327 million cycles/s. All four CPU time deltas were zero. The standard executables ran in order from updated to b7dd703 to 754213a.

### Live HDR playback

Two optimized watcher builds ran together against the same live, fullscreen player. The earlier source was 754213a, before the second set of tools. Both observers used temporary settings, separate window classes and mutexes, and blocked display writes. The regular watcher kept control of the display. Both observers saw the decoded HDR signal at the start and end of the steady playback sample. For idle measurements both observers excluded the live player and reported no HDR sources. Each run allowed five seconds to settle and averaged 30 one-second memory samples. The second run reversed launch order.

| Phase | Earlier working set | Updated working set | Earlier private | Updated private | CPU, earlier → updated | Million cycles/s, earlier → updated |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Idle, two-run mean | 16.37 MiB | 15.57 MiB | 2.94 MiB | 2.84 MiB | 0 → 0% | 0.058 → 0.047 |
| HDR playback | 17.40 MiB | 16.57 MiB | 2.97 MiB | 2.87 MiB | 0 → 0% | 0.060 → 0.067 |
| Playback ended during repeat | 16.47 MiB | 15.64 MiB | 2.96 MiB | 2.85 MiB | 0.051 → 0.051% | 0.945 → 0.784 |

The new build coalesces window events during the existing debounce interval, uses three contiguous WinEvent ranges per player, checks transfer markers before allocating converted titles and skips repeat window inventories for unchanged Steam results. The build stores small Windows icon sizes as bitmaps. WindowsCodecs.dll was present in both earlier observations and absent in both updated observations. Memory savings were consistent in these samples. CPU work was very small and varied with desktop activity.

## Utilities and game profiles

The local Windows x64 executable grew from 32,007,680 to 34,589,184 bytes in the separate verification build. The measurements below predate these changes. Active playback was left uninterrupted, so no new idle comparison is available for this revision.

File scans share a short-lived worker design. Storage maintains two top-60 heaps and seven counters. Duplicate Finder holds at most 80,000 candidates and around 12 MiB of path names, then reads repeated sizes through one 128 KiB buffer. Neither builds a persistent index. Screen tools keep a shared in-memory preview of at most 10 million RGBA pixels while open. Capturing and recognizing can temporarily use additional image buffers.

Automation and Game Mode share foreground notifications. The audio tray picker enumerates on request. Timer actions are single-shot. Opt-in controller shortcuts read the first XInput pad eight times per second while the matched game is foreground. Without a controller rule this timer is absent.

## Local System tabs

Windows x64 with the Workbench closed and the HDR watcher running. Each observation averages twelve one-second process memory samples. CPU time is the change in the Windows process counter over the interval.

| Watcher | Working set | Private committed memory | CPU time |
| --- | ---: | ---: | ---: |
| Previous local executable, already running | 19.70 MiB | 2.73 MiB | 0 ms |
| System tabs build, after restart | 16.08 MiB | 2.20 MiB | 0 ms |

The processes had different uptimes and playback histories, so the difference cannot establish a memory improvement. This checks idle overhead only. A cleanup scan and an active game's input filters were outside the sample. The new executable grew from 30,103,552 to 32,007,680 bytes. No new runtime dependency or permanent worker was added.

## Watcher playback comparison

Windows x64 release builds, Workbench closed. The local build is based on 0.3.2. Version 0.3.0 predates the embedded reader. Version 0.3.1 has the same watcher source as 0.3.2. Each row gives the watcher's mean working set and private committed bytes in MiB, followed by millions of process cycles per second from QueryProcessCycleTime.

| Build | Workload | Working set | Private | M cycles/s |
| --- | --- | ---: | ---: | ---: |
| 0.3.0 | Idle | 13.56 | 2.18 | 0.000 |
| 0.3.2 | Idle | 13.78 | 2.34 | 0.000 |
| Local | Idle | 13.72 | 2.19 | 0.000 |
| 0.3.0 | Built-in SDR | 13.61 | 2.16 | 0.121 |
| 0.3.2 | Built-in SDR | 13.91 | 2.31 | 0.127 |
| Local | Built-in SDR | 13.76 | 2.17 | 0.138 |
| 0.3.0 | Fullscreen PQ | 13.63 | 2.12 | 0.000 |
| 0.3.2 | Fullscreen PQ | 13.92 | 2.27 | 0.000 |
| Local | Fullscreen PQ | 13.77 | 2.12 | 0.000 |

Run one watcher at a time with automatic game and fullscreen video detection enabled. The matched pass ran local, 0.3.2 and 0.3.0 in that order. After three seconds settling at idle, sample memory once a second for 12 seconds and record CPU time and cycle deltas across the interval. Repeat after five seconds in the Nuvio 1.1.44 smoke window with a fresh profile and a 42-second 320×180 HEVC SDR fixture. Verify the bundled reader is loaded for both newer builds. Finally play the same length PQ fixture in fullscreen mpv with the RockyKit script, wait two seconds after the watcher becomes active, measure for 12 seconds and check that HDR is released on exit. Separate physical checks used unlabelled HTTP SDR, PQ and HLG streams in the built-in player.

Windows reported zero additional process CPU time in each matched interval. Cycle counts show small differences during SDR playback. An earlier pair of runs recorded up to 0.39% of one CPU core for the watcher, so the data do not establish a CPU speedup. The player's own process, which includes the reader, varied from 0.78% to 3.91% of one core and 737–745 MiB private in the matched SDR run. It is excluded from the watcher figures. These short samples do not isolate reader overhead, measure startup or predict sustained 4K decoding cost.

The local executable is 30,103,552 bytes, down from 30,127,104 in 0.3.2. Setup compares files in 4 KiB chunks. A local Matroska file with complete track metadata in the first 4 KiB now needs only that prefix. Tests confirm larger headers can still use 32 KiB or the full 512 KiB budget.

## RockyKit 0.3.0

Windows x64, MSVC release, Slint software renderer. Two launches per screen on the HDR test PC, alternating between Home and System. Each run waited 800 ms after the main window handle appeared, then sampled process CPU for two seconds. Figures cover the foreground application with no files open. The separate tray watcher is excluded.

| Screen | Previous working set | 0.3.0 working set | Previous private bytes | 0.3.0 private bytes | 0.3.0 window handle |
| --- | ---: | ---: | ---: | ---: | ---: |
| Home | 31.79–32.32 MiB | 29.10–29.11 MiB | 11.04–11.05 MiB | 8.22–8.27 MiB | 29–33 ms |
| System | 29.29–29.30 MiB | 29.01–29.02 MiB | 7.93–7.94 MiB | 7.77–7.81 MiB | 35 ms |

The process CPU counter recorded 0 ms in every idle sample. These short, warm runs do not measure sustained activity, the first painted frame or cold-start latency. The executable grew from 27,017,728 to 29,750,272 bytes. Virtualized lists and lazy icons limit the number of rows and images kept in memory. The release check uses a short-lived worker only when requested.

With the Workbench closed, the 0.3.0 tray watcher used 13.46 MiB working set and 2.16 MiB private bytes. The process CPU counter recorded 0 ms over ten idle seconds with automatic game and fullscreen video detection enabled.

## December 2026 Windows renderer comparison

Windows 11 build 26300.9974 with an NVIDIA GeForce RTX 5080 (driver 32.0.16.1742) and two HDR displays. Rust 1.100.1 with the Windows MSVC toolchain and Slint 1.19.1. Each sample launched directly into System, waited 800 ms after finding the main window and sampled two idle seconds.

| Renderer | Time to main window | Working set | Private bytes | Idle CPU |
| --- | --- | --- | --- | --- |
| GPU | 473, 39, 28 ms | 144.7, 82.4, 82.4 MiB | 141.7, 85.2, 86.2 MiB | 0 ms in each sample |
| Software | 260, 25, 26 ms | 30.2 MiB in each run | 8.1–8.3 MiB | 0 ms in each sample |

Software rendering is now the default. The Windows MSVC release executable is 25,098,240 bytes. The comparison uses the Windows main-window handle as its startup boundary. Frame pacing, high-DPI scrolling, large previews and sustained GPU use still need measurement.

### Headless HDR watcher

An idle ten-second sample of the original and updated watcher on the same PC recorded 0 ms CPU in each run. The empty game profile had video disabled. The video-enabled run had the local signal listener open.

| Profile | Original working set | Updated working set | Updated private bytes |
| --- | ---: | ---: | ---: |
| Video disabled | 14.18 MiB | 14.13 MiB | 2.36 MiB |
| Video enabled | 14.36 MiB | 14.30 MiB | 2.40 MiB |

The watcher removes unused foreground subscriptions, limits title hooks to supported players, coalesces duplicate WinEvents and shares a verification deadline across monitor changes. Two three-second windows of active mpv PQ and HLG playback recorded 0 ms CPU after switching, with a 14.4 MiB working set and roughly 2.2 MiB private bytes in the watcher. From launching mpv to observed HDR, the PQ and HLG samples took 1.25 and 1.14 seconds, including player startup and decoding. The direct primary-display test measured about 0.84 seconds each for activation and restoration.

## Earlier Windows GNU baseline

Windows 11 build 22631, Core i7-9700K, approximately 32 GiB system RAM. Stable Rust 1.100.1, Slint 1.19.1, optimized Windows GNU release with thin LTO. Executable size was 15,503,872 bytes (14.79 MiB). The PE import table lists Windows system DLLs.

| Consecutive launch | Time to titled window | Working set | Private bytes | CPU consumed during 2 idle seconds |
| --- | ---: | ---: | ---: | ---: |
| 1 | 667 ms | 63.5 MiB | 93.7 MiB | 0 ms |
| 2 | 269 ms | 63.2 MiB | 93.2 MiB | 0 ms |
| 3 | 267 ms | 63.4 MiB | 94.2 MiB | 0 ms |

PowerShell timed Start-Process to MainWindowTitle becoming RockyKit, polling at 20 ms. After 750 ms settling time it sampled the process CPU counter twice two seconds apart. This includes launcher overhead. The first run used an already active OS file cache. Cold boot, first presented frame, sustained idle CPU/GPU, frame pacing, installed footprint and installer size await measurement. The observed working set and repeated launches exceed the 60 MB and 250 ms targets. Profile renderer initialization and compare software rendering before changing defaults.

## Utility expansion

A local optimized Windows build with 30 System utilities was launched with a hidden startup window and allowed four seconds to settle. Over the following 12.01 seconds, Windows reported 0 ms of process CPU time, 9.07 MiB of private memory and a 31.94 MiB working set for the Workbench. This was one idle sample. The CPU counter has finite resolution. The existing tray process, media playback, jobs and external components were excluded.

Folder jobs process one image at a time. Clipboard history, plain paste, window pinning, Explorer preview, audio cycling and playback wake requests are opt-in. The storage warning uses a five-minute interval only when enabled. Windows events drive device and power changes. The controller timer runs only while a matching profile has controller actions and the game is focused.
