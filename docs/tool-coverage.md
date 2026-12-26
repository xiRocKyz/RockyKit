# Tool coverage

The snapshot contains 100 web tool entries and 41 CLI utility commands. Counts use each upstream registry separately because the same function may appear in both. The Elsewhere directory, CLI help, completions and man-page installation are navigation or distribution features. The web workflow editor is tracked separately in the roadmap.

Web commit [a7de1e12cc](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/lib/tools.ts) and CLI commit [3d77947a66](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/cli.rs).

## Reading the matrix

Named RockyKit tools run in Rust with compiled Slint workspaces. The native tools support Windows. PDF and media exports use separate local components. Tests cover algorithms, settings, invalid inputs and image processing. Other desktop platforms await validation. Planned entries have no implementation yet.

The dependency column lists packages referenced by resolvable web imports or named in the CLI module. Shared framework packages, bundled assets, dynamically constructed paths and transitive dependencies require a separate packaging review. Web tools share Ember and the Canon UI components. CLI commands share clap and the Rust output helpers.

RockyKit also includes PDF text extraction for up to 64 selected pages in reading order or with spacing preserved.

## System coverage

| Desktop feature | Current working tree |
| --- | --- |
| Tool navigation | 101 distinct Windows Workbench tool icons, virtual lists, quick access, narrow and compact views, Ctrl+F filtering and Ctrl+K commands |
| Settings | Light, dark and system appearance, four accents, density and motion controls, manual Windows update check with a public release manifest fallback for GitHub API limits |
| Cleanup | Local drive selection, Minimal, Full and Reset presets, checkboxes, bounded preview, confirmation and cancellation. Category availability depends on drive. |
| Game Mode | Global and per-executable key, shortcut and mouse-button filters with optional inheritance. Focus changes restore normal controls. |
| Tray | Direct links to System and Utilities, Auto HDR and Game Mode switches, plus HDR, playback, display and preference submenus |
| Utilities | Ctrl+U opens 18 utilities in three groups. Ctrl+F filters the menu and Enter opens the first match. |
| Game profile actions | Focus sessions, power plans, audio, display geometry, background app requests, cursor, pointer and controller controls. Auto HDR shows the detected sources. |
| Steam selection | Default-on category switch in System and tray, plus installed-title exclusions by app ID |
| Video evidence | Decoded signals, explicit labels and local track metadata when the player exposes a supported absolute path. Opaque streams remain unknown. The local watcher reads Matroska metadata in stages and retains the 512 KiB maximum. |
| Nuvio 1.1.44 | [Built-in player HDR reader](system-hdr.md#nuvio-built-in-playback) on Windows x64 uses a bundled reader selected through Nuvio’s startup option. Unlabelled HTTP SDR, PQ and HLG fixtures were checked with the original decoder. Custom decoder selections are preserved. |
| Windows distribution | Portable and full x64 ZIPs with SHA-256 checksums. Both include Auto HDR. The full ZIP includes the PDF and media executables. |

The [System workspace](system-tools.md) contains 18 utilities alongside the 101 Windows Workbench tools.

| Location | File and system workflows |
| --- | --- |
| Workbench · Media | Video compression, conversion, cropping and resizing, subtitle synchronization, HDR to SDR and audio noise reduction |
| Workbench · Images | Animated GIF and WebP optimization and bulk image processing |
| Workbench · Files | Quick Preview, File Checksum, Folder Comparison and Batch Rename |
| Utilities · Storage & apps | Storage Analyzer, Duplicate Finder, Media Duplicate Detection, File Locksmith, Startup Manager and Uninstaller |
| Utilities · Desktop | Clipboard Manager, Always on Top, Window Layouts, Screen Colour Picker, Text Extractor and Screen Recorder |
| Utilities · Devices & power | System Information, Audio Switcher, Display Profiles, Keep Awake, Scheduled Actions and Automation |

| Huedra feature | RockyKit coverage |
| --- | --- |
| Automatic per-display HDR | Installed Steam games listed with HDR support, manual game selections and supported playback follow the app’s display. Windows HDR state is restored when the watch ends or the watcher quits. Automatic matching for other stores is open. |
| Game-library discovery | On demand for Steam, Epic Games, GOG, Xbox, Ubisoft Connect, EA, Rockstar, Battle.net, Riot, HoYoPlay, Amazon, itch.io, Heroic and Xbox Game Bar. Manually chosen executables cover other libraries. |
| Always HDR and per-display controls | Automatic, always-on primary and always-on all-display modes. The tray shows and changes System switches and individual display states. It exits after restoring controlled displays when the Workbench and all background switches are off. |
| Browser and desktop video rules | Automatically stages decoded-playback support for standard mpv, mpv.net and Stremio profiles. Stock Nuvio and other recognized players can request HDR using explicit media labels by default. Nuvio checks the active episode and rereads late labels during eligible playback. An episode without usable evidence reports that its format is unavailable. An executable picker extends label detection to other players. Browser playback uses extension markers. |
| Pre-launch HDR and game-specific delays | Start a selected game from System or a saved Windows shortcut. Games can have start and end delays. Steam launch options, an Explorer menu entry and configurable launch-display selection remain open. |
| Global HDR and pause shortcuts | Configurable primary HDR, mode cycling and pause shortcuts. The tray supports indefinite pauses or four timed choices. |
| Windows Auto HDR, NVIDIA RTX HDR and RTX Video HDR | Per-executable Auto HDR and RTX HDR settings. Optional display switching for RTX Video HDR when the driver setting is active. Global game defaults remain open. |
| HDR mod discovery and installation | On-demand RenoDX and Luma catalog lookup, confirmed install and recorded removal with backups. Detects externally installed mods. Installation and removal on a real game remain unverified. |

## JellyKit utility comparison

| Catalog area | RockyKit coverage | Examples still open |
| --- | --- | --- |
| Files | File signature and hex preview, top-level ZIP creation, bounded ZIP directory listing, Workbench file routing, Batch Rename and Duplicate Finder | Selective ZIP extraction and folder archives |
| Data | CSV/TSV and JSON conversion with file open and save, precision-preserving JSON formatting | CSV editing, filtering, profiling, charting and cleanup |
| PDF | Merge, extraction, reordering, rotation, compression, crop, page numbering, text and image exports | Interactive annotation, signing, irreversible redaction and forms |
| Images | Conversion, resizing, cropping, compression, metadata stripping, stitching and effects | Layer-based editing and batch conversion |
| Media | Trimming, GIF and frame export, audio tools, contact sheets and stream reports | Video crop, scale and recompression, screen and voice recording |

The Workbench already has command search, pinned tools and recent tool IDs. [JellyKit catalog](https://jellykit.site/)

## Web tools

### Social Media

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Matte Generator | Put non-square images on a square matte | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/matte-genny.gts) · dexie | Fit an image onto a solid or transparent canvas of custom dimensions |
| Seamless Scroll Generator | Split images for Instagram carousel scrolls | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/scroll-genny.gts) · @glint/template, dexie, jszip | Equal 1:1, 4:5 or 3:4 carousel tiles as numbered PNGs in a ZIP |
| Social Media Cropper | Crop images for Instagram, Bluesky & Threads | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/social-cropper.gts) · dexie | Centred PNG crop in 1:1, 4:5, 16:9, 9:16 or 3:2 |
| Watermarker | Add watermarks to images | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/watermarker.gts) · dexie | Composite a second raster image with position, size and opacity controls |

### Colour

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Colour Atlas | Everything about one colour, on one page | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/colour-atlas.gts) · color-name-list, dexie, ember-truth-helpers, jszip, lucide-static, mathjs, nerdamer, qr-code-styling, qrcode-generator, svgo | Planned |
| Colour Blindness Simulator | Simulate how colours appear to colour blind users | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/colorblind-sim.gts) · color-name-list, dexie | Protanopia, deuteranopia and tritanopia image simulations as PNGs |
| Colour Converter | Convert between colour formats | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/colour-converter.gts) · color-name-list, dexie | Hex and RGB input with hex, RGB and HSL output |
| Contrast Checker | Check WCAG colour contrast compliance | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/contrast-checker.gts) · color-name-list, dexie | Contrast meter · sRGB and WCAG AA/AAA |
| Gradient Generator | Create linear, corner, and freeform gradients | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/gradient-genny.gts) · color-name-list, dexie | Copyable linear and radial CSS gradients with 2–8 hex stops |
| Harmony Generator | Generate colour harmonies | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/harmony-genny.gts) · color-name-list | Analogous, complementary, triadic and tetradic hex palettes in Palette generator |
| Palette Collection | Browse curated colour palettes | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/palette-collection.gts) · color-name-list | Planned |
| Palette Extractor | Extract colour palettes from images | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/palette-extractor.gts) · color-name-list, dexie | Opacity-weighted dominant colours as a hex text file |
| Palette Generator | Generate beautiful colour palettes | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/palette-genny.gts) · color-name-list, dexie, ember-truth-helpers | Hex tints, shades and analogous, complementary, triadic or tetradic palettes |
| Pixel Picker | Sample colours from any image with a zoom loupe | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/pixel-picker.gts) · color-name-list, dexie | Planned |
| Tailwind Shade Generator | Generate Tailwind colour scales | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/tailwind-shades.gts) · Shared UI / platform | Planned |

### Images & Assets

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Image Atlas | Everything about one image, on one page | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-atlas.gts) · color-name-list, dexie, ember-truth-helpers, exifr, jszip, lucide-static, mathjs, nerdamer, qr-code-styling, qrcode-generator, svgo | Image inspector · PNG/JPEG/WebP preview, dimensions and mean visible colour |
| Substrata | Edit, arrange and mark up images in the browser | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/templates/editor.gts) · @dnd-kit/abstract, @dnd-kit/dom, @glint/template, @huggingface/transformers, browser-fs-access, color-name-list, dexie, ember-page-title, ember-truth-helpers, fabric, fflate, perfect-freehand | Planned |
| Errata | Edit PDFs in your browser. Yeah. For real. | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/templates/errata.gts) · @glint/template, browser-fs-access, dexie, ember-page-title, ember-truth-helpers, fabric, fflate, mupdf, pdf-lib, pdfjs-dist | Planned |
| Artwork Enhancer | Add colour noise overlay to artwork | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/artwork-enhancer.gts) · dexie | Reproducible monochrome or colour noise with adjustable strength |
| Background Remover | Remove backgrounds from images automatically | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/background-remover.gts) · @glint/template, @huggingface/transformers, dexie | Planned |
| Favicon Generator | Generate favicons from any image | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/favicon-genny.gts) · @glint/template, dexie, jszip | Six ICO sizes from 16 to 256 pixels with transparent padding |
| Image Clipper | Trim transparent edges from PNGs to the smallest dimensions | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-clipper.gts) · color-name-list, dexie, ember-truth-helpers, jszip, lucide-static, mathjs, nerdamer, qr-code-styling, qrcode-generator, svgo | Alpha-bounds crop with PNG output |
| Image Compressor | Shrink JPEG, WebP, PNG and AVIF files | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-compressor.gts) · dexie | JPEG compression with adjustable quality |
| Image Converter | Convert between PNG, JPEG, WebP, JXL, GIF, BMP, TIFF, ICO, ICNS with resize and format options | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-converter.gts) · @glint/template, dexie, jszip | PNG, JPEG, WebP, BMP, GIF and TIFF conversion, plus a separate resizer |
| Image De-skewer | Straighten an image by the corners | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-deskewer.gts) · dexie | Planned |
| Image Ditherer | Dither images to few colours to save space | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-ditherer.gts) · @glint/template, dexie, jszip | Ordered dithering to 2, 4 or 16 grey levels with alpha preserved |
| Image Masker | Cut images into shapes | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-masker.gts) · dexie, ember-truth-helpers, pdf-lib | Transparent PNG cutouts in circular, elliptical or diamond shapes |
| Image Splitter | Split images into tiles | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-splitter.gts) · @glint/template, dexie, jszip | Up to 64 PNG tiles in a ZIP |
| Image Stitcher | Combine multiple images into one | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-stitcher.gts) · dexie | Horizontal and vertical PNG stitching for 2–16 images |
| Image Tracer | Trace raster images to SVG vectors | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-tracer.gts) · dexie, imagetracerjs | Planned |
| Metadata Stripper | Strip EXIF and GPS metadata from images | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/metadata-stripper.gts) · dexie, mupdf | Re-encode decoded pixels to PNG without source metadata |
| Paste Image | Paste and download an image from your clipboard | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/paste-image.gts) · dexie | Planned |
| Placeholder Generator | Generate placeholder images | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/placeholder-genny.gts) · dexie | Solid-colour PNG at a chosen size |
| SVG Optimiser | Optimise and minify SVG files | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/svg-optimiser.gts) · dexie, svgo | Planned |
| Base64 Image Encoder | Convert images to Base64 strings for CSS/HTML embedding | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/base64-image-encoder.gts) · dexie | Original image bytes as a Base64 data URL in a text file |

### Audio & Video

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Audio Atlas | Everything about one audio file, on one page | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/audio-atlas.gts) · color-name-list, dexie, ember-truth-helpers, jszip, lucide-static, mathjs, mediabunny, nerdamer, qr-code-styling, qrcode-generator, svgo | Audio inspector exports JSON for audio tracks and container properties |
| Video Atlas | Everything about one video file | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/video-atlas.gts) · color-name-list, dexie, ember-truth-helpers, jszip, lucide-static, mathjs, mediabunny, nerdamer, qr-code-styling, qrcode-generator, svgo | Video inspector exports JSON for container and stream properties |
| Audio Extractor | Extract the audio out of a video file | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/audio-extractor.gts) · @glint/template, dexie, mediabunny | MP3 export of first audio track |
| Audio Normaliser | Normalise audio loudness | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/audio-normaliser.gts) · @glint/template, dexie, mediabunny | Configurable single-pass EBU R128 to WAV |
| Audio Trimmer | Cut and fade audio, export as WAV | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/audio-trimmer.gts) · @glint/template, dexie, mediabunny | Time and duration to WAV. Audio fades are available in a separate tool |
| Auto Subtitle | Transcribe audio and video to subtitles | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/auto-subtitle.gts) · @glint/template, @huggingface/transformers, dexie, mediabunny | Planned |
| Frame Extractor | Grab stills and contact sheets from video | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/frame-extractor.gts) · @glint/template, dexie, jszip, mediabunny | Single PNG at a selected timestamp or a 3 × 3 PNG contact sheet |
| Screen Recorder | Record your screen with optional tab audio (supported browsers only) and microphone audio | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/screen-recorder.gts) · dexie, mediabunny | Planned |
| Subtitle Converter | Convert, shift and rescale SRT and VTT subtitles | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/subtitle-converter.gts) · dexie | SRT and WebVTT conversion with exact timing ratios and signed offsets |
| Subtitle Studio | Burn subtitles to video | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/subtitle-studio.gts) · @glint/template, dexie, ember-truth-helpers, mediabunny | Burn SRT or WebVTT captions into H.264 MP4 with a signed offset |
| Timecode Calculator | Add and subtract timecodes, drop-frame aware | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/timecode-calc.gts) · Shared UI / platform | Addition and subtraction at integer frame rates. Drop-frame pending |
| Video Muter | Strip the audio from a video | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/video-muter.gts) · @glint/template, dexie, mediabunny | Silent MKV with original video track |
| Video to GIF | Turn video clips into looping GIFs | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/video-to-gif.gts) · @glint/template, dexie, mediabunny | Looping GIF export with start time and duration |
| Video Trimmer | Cut a video in/out style | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/video-trimmer.gts) · @glint/template, dexie, mediabunny | MP4 export by start time and duration |
| Voice Recorder | Record voice memos in the browser | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/voice-recorder.gts) · dexie, mediabunny | Planned |
| Waveform Generator | Render audio waveforms as PNG or SVG | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/waveform-genny.gts) · dexie | PNG waveform for the first five minutes |

### Typography & Text

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Document Converter | Convert documents between Markdown, HTML, Word, LaTeX, EPUB and more | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/doc-converter.gts) · @bjorn3/browser_wasi_shim, dexie, prosemirror-markdown, prosemirror-model, prosemirror-tables | Planned |
| Text Editor | Distraction-free Markdown writer | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/text-editor.gts) · dexie, prosemirror-commands, prosemirror-dropcursor, prosemirror-gapcursor, prosemirror-history, prosemirror-inputrules, prosemirror-keymap, prosemirror-markdown, prosemirror-model, prosemirror-schema-list, prosemirror-state, prosemirror-tables, prosemirror-transform, prosemirror-view | Planned |
| Font File Explorer | Explore font file contents | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/font-explorer.gts) · dexie | JSON names, metrics, glyph counts and variation axes for TTF, OTF, TTC and OTC |
| Glyph Browser | Browse unicode glyphs | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/glyph-browser.gts) · Shared UI / platform | Single scalar, exact Unicode name or range lookup with UTF-8 and UTF-16 details |
| Large Type | Text, but big | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/large-type.gts) · Shared UI / platform | Full-width text preview at 32, 56 or 88 px |
| Line Height Calculator | Calculate optimal line heights | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/line-height-calc.gts) · Shared UI / platform | Pixel font size and unitless multiplier |
| Paper Sizes | Reference for paper dimensions | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/paper-sizes.gts) · Shared UI / platform | ISO A0–A10 and common North American sizes |
| PX to REM | Convert pixels to rem units | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/px-to-rem.gts) · Shared UI / platform | Type scale · both directions |
| Text Diff | Compare two texts and highlight differences | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/text-diff.gts) · dexie | Side-by-side editors with line-level differences |
| Typography Calculator | Convert between typographic units | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/typo-calc.gts) · Shared UI / platform | Eight absolute and relative units with element and root font-size context |
| Word Counter | Count words, characters and more | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/word-counter.gts) · Shared UI / platform | Word counter · words, code points, lines, bytes |

### PDF

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| PDF Preflight | Analyse PDFs for print-readiness issues | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/pdf-preflight.gts) · dexie, pdf-lib, pdfjs-dist | Text report with page boxes, font embedding and image resolution for up to 64 pages |
| PDF Organiser | Merge, split and rearrange PDF pages | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/pdf-organiser.gts) · @glint/template, dexie, jszip, pdf-lib, pdfjs-dist | Merge by filename or extract, reorder and repeat page ranges |
| Images to PDF | Turn images into a PDF | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-to-pdf.gts) · @glint/template, dexie, exifr, jszip, pdf-lib, pdfjs-dist | PNG, JPEG, WebP, BMP, GIF and TIFF to one PDF in filename order |
| PDF to Images | Turn PDF pages into images | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/image-to-pdf.gts) · @glint/template, dexie, exifr, jszip, pdf-lib, pdfjs-dist | Single-page PNG and ZIP of up to 64 selected pages |
| PDF Rotate & Crop | Rotate or crop pages or entire documents | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/pdf-rotate-crop.gts) · @glint/template, dexie, pdf-lib, pdfjs-dist | Clockwise rotation and visible-area cropping on selected pages |
| PDF Page Numbers | Add page numbers or stamps to documents | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/pdf-page-numberer.gts) · @glint/template, dexie, pdf-lib, pdfjs-dist | Bottom-centre sequential numbers on selected pages |
| PDF Compressor | Shrink PDF filesizes | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/pdf-compressor.gts) · @glint/template, dexie, pdfjs-dist | Lossless stream recompression and object packing |

### Print & Production

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Print Imposer | Impose PDF pages for booklet, saddle-stitch, and N-up printing | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/imposer.gts) · @glint/template, dexie, pdf-lib, pdfjs-dist | Saddle-stitch booklets and sequential 2-, 4-, 6- and 9-up layouts on A4 or Letter |
| Zine Imposer | Impose single-sheet zines: 8-page mini-zine and accordion folds | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/zine-imposer.gts) · @glint/template, dexie, pdf-lib, pdfjs-dist | Planned |

### Dev Tools

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Cron Builder | Build a cron expression field by field or decode one | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/cron-builder.gts) · Shared UI / platform | Build and explain five-field Cronie-style expressions with names, lists, ranges and steps |
| HTTP Status | Search HTTP status codes with phrases and spec references | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/http-status.gts) · Shared UI / platform | Offline IANA code and phrase lookup with reference names |
| JSON Formatter | Format or minify JSON or look at it | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/json-formatter.gts) · dexie | JSON formatter · compact and indent |
| JWT Decoder | Decode a JWT's header, payload & claims | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/jwt-decoder.gts) · Shared UI / platform | Offline header and payload decoding |
| Meta Tag Generator | Generate HTML meta tags | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/meta-tag-genny.gts) · Shared UI / platform | Escaped HTML title, description and two Open Graph tags |
| Regex Tester | Test regular expressions | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/regex-tester.gts) · Shared UI / platform | Rust regex matches with UTF-8 byte offsets |
| Request Builder | Compose a cURL or HTTP request | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/request-builder.gts) · Shared UI / platform | Planned |
| Tailwind Cheat Sheet | Quick reference for Tailwind classes | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/tailwind-cheatsheet.gts) · lucide-static | Planned |
| UUID Generator | Generate bulk UUID v4 or v7 and Nano IDs | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/uuid-genny.gts) · Shared UI / platform | Random version 4 UUIDs |

### Other Tools

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Barcode Generator | Generate Data Matrix, Aztec, PDF417, Code 128, EAN-13, and more | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/code-genny.gts) · bwip-js, dexie, jszip | EAN-13, Code 39 and Code 128 PNG generation |
| Cipher Decoder | Decode classical ciphers manually or auto-detect the cipher | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/decoder.gts) · dexie, ember-truth-helpers | Caesar, ROT13, Atbash and all 25 nonzero Caesar shifts |
| Password Generator | Generate strong passwords or multi-word passphrases | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/password-genny.gts) · dexie | Local random passwords of 12–128 characters |
| QR Generator | Generate styled QR codes with custom colours, shapes, and logos | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/qr-genny.gts) · dexie, jszip, qr-code-styling, qrcode-generator | Black-and-white QR PNG with adjustable module size |
| Text Scratchpad | Text editor with manipulation tools | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/markdown-writer.gts) · dexie | Transient text draft with line trim, sort, deduplication and whitespace collapse |

### Calculators

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Algebra Calculator | Symbolic algebra: simplify, factor, solve, derivatives | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/algebra-calc.gts) · mathjs, nerdamer | Planned |
| Base Converter | Convert between decimal, hex, binary, and octal | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/base-converter.gts) · Shared UI / platform | Number bases · signed integers in four bases |
| Encoding Tools | Base64, URL encoding, and hash generation | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/encoder.gts) · dexie | Base64 and percent encoding for UTF-8, plus SHA-256 and SHA-512 |
| Graph Calculator | Plot and visualise mathematical functions | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/graph-calc.gts) · mathjs | Planned |
| Scientific Calculator | Full-featured scientific calculator with history | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/sci-calc.gts) · mathjs | Floating-point expressions with arithmetic and scientific functions |
| Time Calculator | Unix timestamps, date arithmetic, timezone conversion | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/time-calc.gts) · Shared UI / platform | Unix seconds and milliseconds, RFC 3339, fixed offsets and addition |
| Unit Converter | Convert between units of length, weight, data, and more | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/unit-converter.gts) · Shared UI / platform | Length, mass, volume, speed, time and temperature conversions |

### Turbo-nerd Shit

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Shavian Transliterator | Transliterate English text to the Shavian alphabet | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/shavian-transliterator.gts) · @glint/template, dexie | Planned |
| Morse Code | Encode, decode and play Morse code | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/morse-code.gts) · dexie | Text to Morse and Morse to text |
| Braille Converter | Turn text into Braille cells | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/braille-converter.gts) · dexie | Uncontracted Braille for ASCII letters, digits and selected punctuation |
| IPA Transcription | Transcribe English text into IPA | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/ipa-transcriber.gts) · @glint/template, dexie | Planned |
| NATO Phonetic | Translate text to NATO or DIN-5009 calls | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/nato-phonetic.gts) · dexie | Radiotelephony alphabet and digit pronunciation |
| Recipe Table | Write a recipe as a Cooking for Engineers table | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/recipe-table.gts) · ember-truth-helpers | Planned |

### Alien Delphi's Experiments

| Tool | Upstream function | Source and imported packages | RockyKit coverage |
| --- | --- | --- | --- |
| Stupid Units | Convert between bananas, Waleses and Warhols | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/stupid-units.gts) · Shared UI / platform | Planned |
| Rhyme Finder | Find English words that rhyme | [Source](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/components/tools/rhyme-finder.gts) · Shared UI / platform | Planned |

## CLI commands

| Command | Upstream function | Rust module and referenced crates | RockyKit coverage |
| --- | --- | --- | --- |
| colour | Convert a colour between formats | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/colour/convert.rs) · serde_json | Hex and RGB input with hex, RGB and HSL output |
| harmony | Generate colour harmonies from a base colour | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/colour/harmony.rs) · serde_json | Analogous, complementary, triadic and tetradic schemes |
| contrast | Check WCAG contrast ratio between two colours | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/colour/contrast.rs) · serde_json | Contrast meter · sRGB and WCAG AA/AAA |
| tailwind-shades | Generate Tailwind CSS colour shades from a base colour | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/colour/shades.rs) · serde_json | Planned |
| palette | Generate colour palettes using 28 strategies across 6 categories | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/colour/palette.rs) · serde_json, rand, rand_chacha, image | Tint and shade, analogous, complementary, triadic and tetradic palettes |
| colorblind | Simulate colour blindness on an image or a colour | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/colour/colorblind.rs) · serde_json, image | Three full-severity sRGB image simulations as PNGs |
| crop | Crop an image to a social media aspect ratio | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/crop.rs) · serde_json, image | Five centred aspect-ratio presets with PNG output |
| matte | Place a non-square image on a square (or aspect-ratio) matte | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/matte.rs) · serde_json, image, imageproc | Fit onto a custom solid-colour or transparent canvas |
| scroll | Split a wide image into carousel tiles for Instagram | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/scroll.rs) · serde_json, image, imageproc | Equal carousel PNGs in a ZIP with three tile aspect ratios |
| watermark | Composite a watermark onto an image | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/watermark.rs) · image | Image watermark with five placements, scale and opacity |
| favicon | Generate multi-size favicons from a source image | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/favicon.rs) · serde_json, image, ico | Six square ICO sizes with transparent padding |
| svgo | Optimise SVG files | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/svgo.rs) · serde_json, quick-xml | Planned |
| split | Split an image into a grid of tiles | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/split.rs) · serde_json, image | Up to 64 PNG tiles in a ZIP |
| convert | Convert images between formats (with optional resize) | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/convert.rs) · serde_json, image, ico | PNG, JPEG, WebP, BMP, GIF and TIFF conversion, plus a separate resizer |
| noise | Add colour noise overlay to artwork | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/noise.rs) · rand, rand_chacha, image | Seeded monochrome or colour noise at an adjustable strength |
| rmbg | Remove background from an image (downloads a ~170 MB Apache-licensed ONNX model on first use) | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/rmbg.rs) · serde_json, image, ort, dirs | Planned |
| trace | Trace raster images to SVG vectors | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/trace.rs) · serde_json, imageproc, vtracer | Planned |
| clip | Trim transparent edges from a PNG | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/image_tools/clip.rs) · serde_json, image | Crop to the alpha bounds and save a PNG |
| px2rem | Convert px to rem | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/text/px2rem.rs) · serde_json | Type scale · both directions |
| rem2px | Convert rem to px | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/text/px2rem.rs) · serde_json | Type scale · both directions |
| line-height | Compute line-height values for a given font size | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/text/line_height.rs) · serde_json | Pixel font size and unitless multiplier |
| typo | Convert between typographic units (pt, px, mm, em, rem, pc, in, cm) | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/text/typo.rs) · serde_json | px, pt, pc, in, cm, mm, em and rem with element and root sizes |
| wc | Count words, characters, sentences, and reading time | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/text/wc.rs) · serde_json | Word counter · words, code points, lines, bytes |
| paper | Look up paper size dimensions | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/text/paper.rs) · serde_json | ISO A0–A10 and common North American sizes |
| glyph | Look up Unicode characters by codepoint, name, range, or search term | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/text/glyph.rs) · serde_json, unicode_names2 | Single-character, code-point, exact-name and up-to-64-point range lookup |
| font-info | Extract metadata from a font file (ttf, otf, woff, woff2) | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/text/font_info.rs) · serde_json, ttf-parser | JSON names, metrics and axes for TrueType/OpenType fonts and collections |
| shavian | Transliterate English text to the Shavian alphabet | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/text/shavian.rs) · serde_json | Planned |
| preflight | Analyse a PDF for print-readiness issues | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/pdf/preflight.rs) · serde_json, lopdf | Text report with page boxes, font embedding and image resolution for up to 64 pages |
| zine | Impose images into a single-sheet folded-zine layout (mini-8 or accordion) | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/pdf/zine.rs) · serde_json, image, lopdf, printpdf | Planned |
| impose | Impose a PDF for booklet/saddle-stitch/n-up printing | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/pdf/impose.rs) · serde_json, lopdf | Saddle-stitch booklets and sequential 2-, 4-, 6- and 9-up layouts on A4 or Letter |
| qr | Generate styled QR codes | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/gen/qr.rs) · serde_json, image, qrcode | Black-and-white QR PNG with adjustable module size |
| barcode | Generate 1D/2D barcodes | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/gen/barcode.rs) · serde_json, image, barcoders | EAN-13, Code 39 and Code 128 PNGs |
| meta | Generate HTML meta tags | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/gen/meta.rs) · serde_json | HTML title, description and two Open Graph tags |
| regex | Test a regex pattern against text | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/text/regex_tool.rs) · serde_json, regex | Rust regex matches with UTF-8 byte offsets |
| calc | Evaluate a mathematical expression | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/calc/calc.rs) · serde_json, evalexpr | Floating-point arithmetic and scientific expression evaluation |
| base | Convert numbers between bases (dec, hex, oct, bin) | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/calc/base.rs) · serde_json | Number bases · signed integers in four bases |
| time | Unix timestamp and date arithmetic | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/calc/time.rs) · serde_json, chrono, chrono-tz | Unix timestamps, RFC 3339, fixed offsets and addition |
| unit | Convert between units (length, weight, data, temperature, volume, speed, pressure, time) | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/calc/unit.rs) · serde_json | Length, mass, volume, speed, time and temperature conversions |
| encode | Encode text (base64, url) | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/calc/encode.rs) · base64, sha2, urlencoding | UTF-8 Base64 and URL encoding |
| decode | Decode text (base64, url) | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/calc/encode.rs) · base64, sha2, urlencoding | UTF-8 Base64 and URL encoding |
| hash | Generate a hash of input text | [Source](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/calc/encode.rs) · base64, sha2, urlencoding | SHA-256 and SHA-512 text digests |

### Storage Analyzer and Duplicate Finder

Open System → Utilities or use Ctrl+K. Folder scans run on demand, skip links and offline entries and stop on navigation. Storage shows logical totals, file types and up to 60 large files and folders each. Duplicate Finder compares nonempty sizes before streaming SHA-256, excludes hard-linked candidates and displays up to 500 matches. Show opens Explorer for review. The scanner has no delete operation.

### Automatic game settings, Audio Switcher and Display Profiles

Game Mode can confine the cursor and temporarily change pointer acceleration, speed, power plan, audio endpoints and saved screen geometry. Load the device choices on demand. The Windows default endpoint control requires PolicyConfig. Manual profiles include supported HDR states and revert after 15 seconds without confirmation. Auto HDR retains ownership during games. Device changes need hardware testing.

### Timers and file tools

Keep Awake and Scheduled Actions use one-shot Workbench timers. A scheduled launch uses a chosen executable. Closing the Workbench clears pending actions. File Locksmith reports Restart Manager results without ending processes. Batch Rename supports number and stem placeholders plus literal replacement. It checks the preview before confirmation and stops on the first error without replacing destination files.

### Screen tools and automation

Screen Colour Picker and Text Extractor capture the monitor under the pointer on demand. The Workbench minimizes before capture and releases its preview on navigation. Automation uses the tray foreground hook. Up to 32 executable rules can keep the screen awake, pin windows or apply temporary input, power, audio and display choices. Game rules take priority over matching actions. The Automation switch is in tray Preferences.

### Windows management

System Information queries WMI on demand. Startup Manager can move user Run entries into a reversible disabled registry key and open Windows startup settings. Uninstaller reviews registered desktop uninstall commands and supports confirmed removal of [selected leftovers](system-tools.md#review-uninstall-leftovers).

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
