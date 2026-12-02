# Security and privacy

The application reads user-selected images and a bounded preference file. Text, paths and clipboard contents are excluded from settings. Image inputs require a recognized PNG or JPEG header, at most 64 MiB of file data and 24 megapixels. The decoder has an allocation budget. A single worker bounds concurrent memory use. Cancellation is cooperative at stage boundaries and during analysis. No shell or network service is used for processing. Future archive extraction and output-writing features require their own validation and overwrite tests.

PDF and media operations invoke a known executable relative to the application using explicit argument arrays. Local media conversion restricts input demuxers and protocols. Export destinations must be new files. Temporary output lives beside the destination and is published only after completion. The component install script verifies each archive against its pinned SHA-256 digest. Preserve each component's licenses when distributing optional packages.

Crop and page numbering read PDFs up to 64 MiB and bound each decoded object stream. They reject documents identified as encrypted or digitally signed. Crop changes page visibility and preserves the underlying content. Raster export checks the requested page and output dimensions. All new exports publish a new file through the shared temporary output workflow.

Multi-page PNG export limits selections to 64 pages, the long edge to 4096 pixels and the combined PNG data to 256 MiB. The ZIP only contains app-generated filenames. Preflight reads the first 64 pages and bounds each captured listing. Poppler processes share a per-export timeout and are terminated on cancellation.
