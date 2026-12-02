# Engineering decisions

## Upstream and licensing

The web project uses Ember, Glimmer components, a declarative tool catalog and lazy workspace imports. The CLI dispatches clap commands to Rust modules and writes terminal or JSON results. RockyKit uses their behavior and module boundaries as references. Its first six implementations and visual assets were written for this project. Directly depending on the CLI would also bring in image, PDF and ONNX dependencies. Individual conversion or processing kernels can be evaluated separately when native file work begins. [Web registry](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/app/lib/tools.ts) · [CLI dispatch](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/src/lib.rs)

Both repositories declare 0BSD for first-party code. The web license lists separate terms for third-party material, including MuPDF under AGPL, the fetched Pandoc binary under GPL, separately licensed fonts and artist-owned illustrations. Review the actual files and their licenses before importing any of these components. [Web license](https://github.com/1612elphi/delphitools/blob/a7de1e12cc2dd08d698cf5dff41f0f3f744e0b8d/LICENSE) · [CLI license](https://github.com/1612elphi/delphitools-cli/blob/3d77947a666df8576ee5a2a7ef0584066e5f8470/LICENSE)

## Native migration

The native stack removes the browser runtime and moves UI state and algorithms into Rust. The earlier Rust entry point contained framework initialization only. The six existing algorithms and fixtures were ported, and the vector assets and upstream inventory were retained. Native image decoding uses only PNG/JPEG features. A single standard-library worker handles inspection. Winit and FemtoVG provide native window events and GPU rendering. Software rendering is available as a Cargo feature for comparison. Skia is a heavier alternative with additional build dependencies. Comparative measurements remain open.

Slint 1.19.1 includes GPL, commercial and royalty-free desktop license options. Its bundled royalty-free license specifies attribution. Settings includes an About section using the official AboutSlint widget. Before public distribution review the selected terms and third-party notices. [Slint licensing](https://slint.dev/pricing)
