# Third-party notices

RockyKit adapts Huedra’s foreground events, display configuration, fullscreen and browser-marker handling, and mod installation flow. It links the pinned upstream game library, Windows graphics, process launch and mod helpers. RockyKit uses its own System interface, settings, playback signals and display restoration rules. [Huedra source revision cf794e0](https://github.com/apixelsnet/huedra/tree/cf794e03f36a52adcf24d44a5c5b4935a6fe8873)

Huedra is licensed under the Apache License, Version 2.0. The license text is available in [licenses/Huedra-Apache-2.0.txt](licenses/Huedra-Apache-2.0.txt).

## Windows packages

RockyKit uses [Slint](https://slint.dev/). Release ZIPs include the Slint desktop license, Rust dependency notices and the Microsoft Visual C++ x64 runtime.

The full download includes the following standalone programs. The smaller download can install them separately. See [the component script](scripts/install-components.ps1) for the exact upstream downloads and SHA-256 checksums.

- **FFmpeg and ffprobe 9.1** from the [Windows essentials build](https://github.com/GyanD/codexffmpeg/releases/tag/9.1). [FFmpeg source](https://github.com/FFmpeg/FFmpeg/commit/74e4393595). The full ZIP includes the GPLv3 license and build details under `components/ffmpeg`.
- **qpdf 12.4.2** from the [Windows x64 release](https://github.com/qpdf/qpdf/releases/tag/v12.4.2). [qpdf source](https://github.com/qpdf/qpdf/tree/v12.4.2). The Apache License 2.0 text is included in the licenses directory.
- **Poppler 26.09.0** from the [Windows build](https://github.com/oschwartz10612/poppler-windows/releases/tag/v26.09.0-0). [Poppler source](https://poppler.freedesktop.org/poppler-26.09.0.tar.xz). The full ZIP includes the GPLv2 text and character mapping data notices under `components/poppler/share/poppler`.
