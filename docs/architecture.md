# Architecture

Cargo builds a single native executable. build.rs compiles ui/app.slint and embeds Windows icon resources. The shell calls Rust directly. src/state.rs owns navigation history, tabs, bounded drafts, pins and recent tools. src/tools.rs contains the registry and six independent text, colour and numeric utilities. src/images.rs inspects images on a single on-demand worker. Progress and results return through Slint weak handles on the event loop. Closing the image tab requests cancellation and releases its preview. Settings use Serde, a size-limited read and atomic temporary-file replacement.

Winit file-drop events are grouped into a bounded batch on the Slint event loop. File type and the current workspace determine the destination. File picker and drops feed the same staging path. Staged filenames belong to the tool tab and the export worker owns a snapshot of the selected paths.

Rust PDF edits use lopdf. The crop tool resolves inherited page boxes and applies margins in displayed orientation. Numbering adds a footer stream while retaining existing resources and content streams. Image-to-PDF uses the shared image decoder and embeds compressed RGB pixels. The optional Poppler worker renders one page to a bounded PNG and uses the shared export destination and cancellation workflow.

PDF pages to ZIP runs one Poppler render at a time. It stores the resulting PNG by page number and reports progress through the existing worker callback. PDF preflight combines page geometry, font and image listings from the same optional component into a text file.

Export workspaces use shared field labels, format selection, file staging and worker dispatch. Image tools share a bounded orientation-aware decoder. Audio and video tools share the FFmpeg invocation and safe output path. Text tools use the existing local editor and result panel. UUIDs stay in their tab until regenerated or closed.

The export worker also accepts generated images without file staging. Booklet imposition places source pages as PDF Form XObjects to retain vector content. Subtitle conversion and image tiling run in Rust. Audio fades use the same local FFmpeg component as the other audio exports.

Sequential N-up and saddle-stitch booklet exports share the PDF form placement routines. Text extraction groups adjacent selected pages for Poppler and caps the combined output. Subtitle studio stages one video and one subtitle per tab. Rust normalizes captions into a temporary SRT with a fixed filename before handing it to the FFmpeg subtitles filter. Media inspectors export a bounded set of ffprobe fields as JSON.
