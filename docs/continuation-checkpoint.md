# Continuation checkpoint

The current registry has 85 native tools. Build and run using the README. The project-local Rust and GNU toolchain lives on D:. The optional qpdf, FFmpeg and Poppler binaries live beside the release executable. All 43 release tests passed with those components, and the rebuilt Windows executable launched into System.

The PDF tools cover merge, page extraction and reordering, rotation, visible-area crop, numbered footers, compression, images to PDF, single-page PNG rendering, batch PNG export to ZIP, a preflight report for page boxes, fonts and image resolution, and UTF-8 text extraction. Saddle-stitch booklet and sequential 2-, 4-, 6- and 9-up layouts are available for A4 and Letter. Single-sheet zines and deeper checks for spot colour, transparency and PDF/X remain open.

Video stills and contact sheets export to PNG. Audio trimming, loudness normalization and fades export WAV. Audio conversion also supports MP3 and FLAC. Subtitle converter and Subtitle studio support SRT and WebVTT with signed offsets. The converter also accepts exact timing ratios, and the studio renders captions into H.264 MP4. Audio and video inspectors export JSON stream and container information. Automatic transcription remains open.

Image tools accept PNG, JPEG, WebP, BMP, GIF and TIFF with the first frame or page used for pixel operations. The image workspaces include alpha trimming, five centred aspect-ratio crops, stitching, ICO generation, Base64 data URLs and barcode PNGs. Other additions cover scientific expressions, timestamp conversion, uncontracted Braille, HTTP status, HTML meta tags, CSS gradients and colour palettes. Animated image editing and additional formats such as JPEG XL remain open.

Image effects now include mattes, carousel tiles, watermarks, shape masks, ordered dithering and seeded noise. Palette extractor reports dominant hex colours weighted by opacity. Colour blindness simulation covers three sRGB vision modes, and Palette generator includes triadic and tetradic harmonies. Image tracing, background removal, perspective correction and interactive pixel sampling remain open.

The text tools now include transient scratchpad editing, large type, basic cipher decoding, and five-field cron expression building and explanation. Typography tools include unit conversion, Unicode lookups and font-file inspection. Compressed webfonts and Unicode keyword search remain open.

Keep the existing native interaction checks in scope. The Windows file picker and PDF save flow passed a manual smoke test. Verify a physical Explorer-to-window drag, active-job cancellation, high-DPI layouts and screen readers. Compare GPU and software rendering on the current release. Review optional component licenses and notices before distribution. Legacy file removal requires explicit approval following an automatic rejection.

The System workspace adds optional Windows HDR switching separately from the tool registry. Its notification-area agent starts without a Slint window, listens for Windows events, and keeps track of the display changes it owns. Stremio and Nuvio playback integrations are described in [System HDR](system-hdr.md).
