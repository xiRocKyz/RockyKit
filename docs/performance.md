# Native performance baseline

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
