# Native performance baseline

Windows 11 build 22631, Core i7-9700K, approximately 32 GiB system RAM. Stable Rust 1.100.1, Slint 1.19.1, optimized Windows GNU release with thin LTO. Executable size was 15,503,872 bytes (14.79 MiB). The PE import table lists Windows system DLLs.

| Consecutive launch | Time to titled window | Working set | Private bytes | CPU consumed during 2 idle seconds |
| --- | ---: | ---: | ---: | ---: |
| 1 | 667 ms | 63.5 MiB | 93.7 MiB | 0 ms |
| 2 | 269 ms | 63.2 MiB | 93.2 MiB | 0 ms |
| 3 | 267 ms | 63.4 MiB | 94.2 MiB | 0 ms |

PowerShell timed Start-Process to MainWindowTitle becoming RockyKit, polling at 20 ms. After 750 ms settling time it sampled the process CPU counter twice two seconds apart. This includes launcher overhead. The first run used an already active OS file cache. Cold boot, first presented frame, sustained idle CPU/GPU, frame pacing, installed footprint and installer size await measurement. The observed working set and repeated launches exceed the 60 MB and 250 ms targets. Profile renderer initialization and compare software rendering before changing defaults.
