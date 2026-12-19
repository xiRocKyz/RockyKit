# Design system

Ridgeline uses graphite and cool white surfaces, a mountain silhouette and fine contour lines. Lime is the initial accent. Ice, Ember and Iris each have light and dark variants. The app honours the saved system, light or dark theme. The palette, density, icon sizing, focus outlines and switch visuals live in `ui/controls.slint`. Slint keeps keyboard and accessibility actions in the same controls as pointer input.

The Workbench uses Signal's search-first layout. Ctrl+F focuses the current library filter. Ctrl+K opens the command palette from any view. Both support arrow keys and Enter. Quick access shows up to three pins, otherwise recent tools or starter shortcuts. The full Pinned and Recent views stay available. Compact mode hides the quick row, shortens rows and collapses the category labels. Narrow windows also use the icon rail.

`ui/library.slint` virtualizes results and shares rows with the command palette. `src/icons.rs` maps tool IDs to vector outlines and caches only requested symbols per window. The horizontal tabs show a page at a time. Developer workspaces use monospace text. File workspaces pair the source and export controls with static illustrations for the input family. System uses switches and expandable game and playback settings.

To review the software-rendered layouts, set `ROCKYKIT_UI_SAMPLES` to an existing scratch directory and run the `ui_tests` test filter. Only synthetic test content is rendered.
