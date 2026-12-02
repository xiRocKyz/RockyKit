# Automatic HDR switching

Open **System** in RockyKit’s sidebar. Turn on **Automatic HDR switching** and select the games that should use it. Choose the executable that owns the game window. Once that window has been seen, RockyKit holds HDR across Alt-Tab and releases its change when the game exits.

The Windows tray watcher runs independently of the Workbench. Its menu opens System, pauses switching, or restores HDR and quits. **Start with Windows** is a separate choice. The status can be refreshed from System. RockyKit uses Windows’ HDR setting on the monitor showing the selected window. It records changes it made, preserves displays that were already in HDR and respects a manual switch back to SDR during the same request.

The watcher waits for window and process-exit events. It coalesces bursts from resizing and checks the display driver after a mode change. The Windows display may briefly go black during the transition. [Huedra switching notes](https://github.com/apixelsnet/huedra#frequently-asked-questions)

## Confirmed video playback

RockyKit switches for decoded PQ or HLG video when a supported player publishes its active transfer function. A confirmed SDR result takes precedence over title hints. It keeps the setting while a matching video is paused and releases it at playback end, when the player closes, or when playback changes to SDR. **Video detection** can be disabled independently of games. Your playback title and stream URL stay out of RockyKit’s saved settings and logs. [mpv video parameters](https://mpv.io/manual/stable/#command-interface-video-params)

| Player | Setup |
| --- | --- |
| mpv and mpv.net | Use **Export mpv script…** in System. Put `rockykit-hdr.lua` in the player’s scripts directory and restart the player. Standard mpv uses `%APPDATA%\mpv\scripts`, or `portable_config\scripts` beside a portable copy. |
| Stremio | Export the script from RockyKit. In Windows builds with custom mpv configuration, add `script="C:/path/to/rockykit-hdr.lua"` to the configuration supplied to Stremio, then start playback with the RockyKit watcher enabled. External mpv and the bundled Qt shell source patch are also supported. |
| Nuvio Desktop | Use the bundled native Windows player bridge patch in a source build. An edition that supports external mpv can also use the script. The stock build examined for this integration disables external players and keeps the transfer function inside its Windows player bridge. |
| VLC, MPC-HC, MPC-BE and PotPlayer | Turn on **Player title hints** to let recognizable HDR labels in their window titles request HDR. Titles are approximate. |
| Chromium and Firefox-family browsers | RockyKit recognizes the explicit HDR title marker from Huedra’s browser extension. Fullscreen streaming-site markers alone leave HDR unchanged. |

The display switch and video rendering are independent. A player’s renderer and the monitor determine whether the source is presented as HDR after Windows changes mode. [mpv Windows configuration](https://mpv.io/manual/stable/#files-on-windows)

Stremio Desktop for Windows introduced custom mpv configuration in v5.0.28. RockyKit’s exported script includes a per-profile signal address and sends a single HDR or SDR byte over a local, same-session Windows named pipe. The watcher uses the sender’s process ID to associate it with the player window. [Stremio Desktop release notes](https://blog.stremio.com/stremio-tech-update-90-stremio-desktop-and-stremio-web-update/)

### Internal player integrations

The optional source patches in `extras/hdr` publish a one-word state on the player’s own window and notify Windows when that state changes. Apply the matching patch from the root of the upstream checkout with `git apply`, then build that player using its normal Windows instructions. These patches were checked against the revisions below. The installed versions of either player can remain alongside a source build.

- **Stremio Qt shell** uses `stremio-shell.patch` against revision `c3a8bcb`. [Stremio source](https://github.com/Stremio/stremio-shell/tree/c3a8bcbf857d5569b6ae7444ead0dc0a0814888b)
- **Nuvio Desktop** uses `nuvio-desktop.patch` against revision `2d7f9d9`. [Nuvio source](https://github.com/NuvioMedia/NuvioDesktop/tree/2d7f9d981519112e770d02182b1de44d2cb80682)
