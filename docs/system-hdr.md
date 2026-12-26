# Automatic HDR switching

Select **System** in the top bar and turn on **Auto HDR**. Under **Manage games**, **Find installed games** reads local libraries for Steam, Epic Games, GOG, Xbox, Ubisoft Connect, EA, Rockstar, Battle.net, Riot, HoYoPlay, Amazon, itch.io, Heroic and Xbox Game Bar. Use **Add game…** to select a game executable directly. RockyKit holds game HDR across Alt-Tab and releases it when the game exits.

In **Automatic** mode, Steam games in RockyKit’s bundled Windows HDR catalog work from their normal launchers with no per-game setup. RockyKit matches Steam app IDs against local installation manifests. The catalog contains 1,266 games that advertise HDR on Steam. Games outside the catalog require a manual selection. A game can still require its own HDR setting. [Steam Windows HDR catalog](https://store.steampowered.com/search/?category1=998&category2=61&os=win)

**HDR-ready Steam games** defaults to on in both new and existing profiles. Switch it off in System or the tray to stop automatic Steam matching. **Manage games → Review HDR-ready Steam games** lists eligible installed games. Turn individual titles off or back on there. Exceptions use the Steam app ID. Manual selections take precedence, so remove a separate manual entry if you want to disable both paths.

Open **Manage** beside a game to set start and end delays from 0 to 120 seconds. **Start with HDR** requests HDR on the primary display before resuming the game’s process. **Save HDR shortcut…** makes a Windows shortcut for the same action. Games discovered without an executable can choose one inside their install folder. The game’s Windows Auto HDR and NVIDIA RTX HDR buttons cycle through on, off and the system or driver default.

Right-click the RockyKit tray icon to switch **Auto HDR** and **Game Mode** directly. **HDR controls** shows the current status, mode, Steam detection and pause options. **Video playback** groups video detection, media labels, the built-in reader, fullscreen playback, RTX Video HDR and streaming sites. **Displays** lists individual monitor switches. **Preferences** contains global HDR shortcuts and Windows startup. Manual display changes take precedence over the current automatic request. When Auto HDR, Game Mode, global shortcuts and Windows startup are all off, the watcher exits after the Workbench closes and any display restoration completes.

**Automatic** mode follows the game or video to its display. **Always HDR on primary display** and **Always HDR on all displays** hold HDR on the chosen displays while automatic switching is on. The tray can pause until resumed or for 15, 30, 60 or 120 minutes. System lets you edit the three global shortcuts. The defaults are Win+Alt+H for the primary display, Win+Alt+O for modes and Win+Alt+P for pause or resume. Leave an individual shortcut field empty to disable it.

The watcher waits for window and process-exit events. It coalesces bursts from resizing and verifies outstanding display changes together. It preserves displays that were already in HDR and respects a manual switch back to SDR during the same request. The Windows display may briefly go black during the transition. [Huedra switching notes](https://github.com/apixelsnet/huedra#frequently-asked-questions)

## Automatic video playback

Turn on **Auto HDR** with **Video detection** enabled and open your player normally. Decoded PQ or HLG takes precedence over labels, and confirmed SDR keeps the display in its current mode. When the player reports an end-of-file or SDR transition, RockyKit releases its HDR request. For label-based players the request ends when the label changes, the playback window closes, or the window is minimized. **Fullscreen video only** limits video requests to fullscreen playback. Playback labels stay in memory. [mpv video parameters](https://mpv.io/manual/stable/#command-interface-video-params)

With **HDR media labels** enabled, a supported player exposing an absolute fixed-drive video path can also supply direct file evidence. RockyKit inspects at most 512 KiB of container metadata plus bounded box headers in a worker. It recognizes unambiguous PQ or HLG signals in Matroska/WebM and MP4/MOV video tracks and common HEVC sequence headers. File evidence overrides filename hints. The player’s decoded signal takes priority. This works without a separate media executable. A bare filename, hidden stream URL or unsupported header may provide no evidence. No remote media or saved watch history is requested.

**Advanced playback settings** contains the media-label switch, custom players, script export, RTX Video HDR and browser site overrides. The latter two features explicitly permit switching for SDR content when enabled.

| Player | Setup |
| --- | --- |
| mpv and mpv.net | RockyKit places its script in the standard per-user scripts directories. The player loads it at startup and reports decoded PQ, HLG or SDR. A portable or custom directory can use explicit labels or the optional **Export mpv script…** action. |
| Stremio Desktop for Windows 5.0.28 and compatible releases | RockyKit prepares a decoded-playback profile when Stremio has no custom mpv setting. Stremio loads it on the next normal launch. An existing custom configuration takes precedence and can load the exported script. Older Qt shells can use the optional source patch. |
| Nuvio Desktop | On Windows x64, Auto HDR can read the transfer function from the built-in player. Tested with 1.1.44. If a decoded signal is unavailable, RockyKit rechecks eligible playback labels every 1.5 seconds. Unknown formats leave HDR unrequested. See [built-in playback](#nuvio-built-in-playback). |
| VLC, MPC-HC, MPC-BE, PotPlayer, Kodi, SMPlayer, Jellyfin Media Player, Plex, Windows Media Player, KMPlayer and GOM Player | **HDR media labels** is enabled by default. Recognizable labels in the player’s playback title can request HDR. **Add another player…** extends the same rule to an executable you select. Support depends on the player exposing an explicit label. |
| Chromium and Firefox-family browsers | Install the Huedra browser extension to signal YouTube HDR. For Netflix, Disney+, Prime Video, HBO Max and Apple TV, optionally select the individual services in System. The extension can identify fullscreen playback on those sites. That fallback also applies to SDR titles. |

Browser extensions are installed separately. See the [Chrome Web Store listing](https://chromewebstore.google.com/detail/huedra/kilkdlcbhddpigcdffdnmdknjhlddlod) and [Huedra browser extension setup](https://github.com/apixelsnet/huedra/blob/cf794e03f36a52adcf24d44a5c5b4935a6fe8873/docs/SETUP.md).

RockyKit uses dedicated per-user files for the mpv and Stremio setup. Existing scripts and custom settings take precedence. Turning off Automatic HDR or Video detection removes settings files that still match RockyKit’s originals. Players already open pick up file changes the next time they start.

The display switch and video rendering are independent. A player’s renderer and the monitor determine whether the source is presented as HDR after Windows changes mode. [mpv Windows configuration](https://mpv.io/manual/stable/#files-on-windows)

**RTX Video HDR** permits fullscreen playback with active audio to request HDR on a supported player when the NVIDIA driver’s RTX Video HDR setting is on. The setting in RockyKit governs when the display can switch. Enable the driver setting through NVIDIA separately. Nuvio uses its own playback evidence rules.

### Nuvio built-in playback

Turn on **System → Auto HDR** with the default **Video detection** and **Built-in player HDR reader** options. Start Nuvio from your usual shortcut. If it was already running, close it fully and reopen it once. Keep using Nuvio’s internal player. No extra player or download is needed. If Auto HDR was already on when upgrading, enable **Built-in player HDR reader** in System or the tray once. This preserves existing playback settings during upgrades.

Nuvio 1.1.44 supports [selecting its libmpv backend at startup](https://github.com/NuvioMedia/NuvioDesktop/blob/0.1.44-beta/composeApp/src/desktopMain/native/windows/player_bridge.cpp#L586-L614). RockyKit extracts a small reader into `%LOCALAPPDATA%\RockyKit\Playback` and sets the [Windows user environment variable](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-settingchange) `NUVIO_LIBMPV_PATH` to that file. This changes which library Nuvio loads first on future launches for this Windows account. Nuvio’s installation, shortcuts, preferences and bundled decoder stay intact. RockyKit skips setup if it detects a custom selection. When Nuvio is first installed after Auto HDR is enabled, the first launch can prepare detection for the next launch.

The reader uses the existing decoder and playback events. Only an HDR request or release reaches RockyKit through the playback window. No media URL, account information or history is required. Decoded PQ or HLG can trigger HDR even when every episode has the same title. SDR and playback end release the request. The player and display still control rendering. The test used Windows x64 Nuvio 1.1.44. Other versions and individual streaming providers may vary.

**Removal.** Turn off **Built-in player HDR reader**, **Video detection** or **Auto HDR** before deleting the portable app. This removes RockyKit’s selection. Reopen Nuvio to unload the reader. A locked reader can remain until a later cleanup. Closing RockyKit alone preserves the selection. If you removed RockyKit first, open Windows **Edit environment variables for your account** and delete `NUVIO_LIBMPV_PATH` only if it still points to RockyKit’s reader. Reopen Nuvio from Explorer.

Without the reader, Nuvio’s [built-in mpv configuration](https://github.com/NuvioMedia/NuvioDesktop/blob/0.1.44-beta/composeApp/src/desktopMain/native/windows/player_bridge.cpp#L1842-L1848) disables normal mpv scripts. RockyKit can still use explicit HDR labels or supported local file evidence. If all evidence is missing, it leaves the display alone.

### Nuvio playback through mpv

Nuvio Desktop 1.1.44 on Windows can automatically launch mpv when you select a compatible stream. You still choose episodes in Nuvio. The video and playback controls open in mpv. The stock Nuvio executable, native libraries and shortcut stay unchanged.

1. Install [mpv for Windows](https://mpv.io/installation/) with its standard user configuration. In RockyKit, enable **Auto HDR** and leave **Video detection** on.
2. In Nuvio, open **Settings → Playback**. Set **External Player App** to **mpv** and **Player** to **External**. Enable subtitle forwarding there if needed.
3. Start an episode normally. If **Fullscreen video only** is enabled, the display switches once mpv is fullscreen. Use `fullscreen=yes` in your mpv configuration if you want mpv to open fullscreen every time.

RockyKit reads [mpv's decoded transfer function](https://mpv.io/manual/stable/#command-interface-video-params) for each video. PQ and HLG can switch the display even if the title and URL stay identical to an SDR episode. RockyKit receives the format signal without retrieving the stream, reading playback history or storing URLs. Nuvio can keep some sources in its internal player, including streams with special playback keys, media-server targets or unsupported headers. To return to built-in playback, choose **Player → Internal**.

The Windows launcher version 1.1.44 corresponds to [Nuvio Desktop 0.1.44-beta](https://github.com/NuvioMedia/NuvioDesktop/releases/tag/0.1.44-beta). See [external player selection](https://github.com/NuvioMedia/NuvioDesktop/blob/0.1.44-beta/composeApp/src/commonMain/kotlin/com/nuvio/app/StreamDestination.kt#L698-L706) and [mpv launch options](https://github.com/NuvioMedia/NuvioDesktop/blob/0.1.44-beta/composeApp/src/desktopMain/kotlin/com/nuvio/app/features/player/ExternalPlayerPlatform.desktop.kt#L102-L162).

## HDR mods

Select a game with an executable and use **Find or remove HDR mod**. RockyKit fetches the RenoDX and Luma catalogs on demand. The confirmation shows the install folder and source for matching downloadable mods. Before activating the mod, close the game and use it offline. RockyKit checks PCGamingWiki for listed anti-cheat, records the files it places and backs up replacements. **Find or remove HDR mod** also removes tracked mods and restores backups. For a mod installed outside RockyKit, the button recognizes the mod and leaves its files under your control.

Stremio Desktop for Windows introduced custom mpv configuration in v5.0.28. RockyKit’s exported script includes a per-profile signal address and sends a single HDR or SDR byte over a local, same-session Windows named pipe. The watcher uses the sender’s process ID to associate it with the player window. The signed 5.0.28 shell was tested with SDR, HDR10/PQ and HLG fixtures. [Stremio Desktop release notes](https://blog.stremio.com/stremio-tech-update-90-stremio-desktop-and-stremio-web-update/) · [Stremio v5.0.28 Windows shell source](https://github.com/Stremio/stremio-shell-ng/tree/v5.0.28)

### Internal player integrations

The optional source patches in `extras/hdr` publish a one-word state on the player’s own window and notify Windows when that state changes. Apply the matching patch from the root of the upstream checkout with `git apply`, then build that player using its normal Windows instructions. These patches were checked against the revisions below. The installed versions of either player can remain alongside a source build.

- **Stremio Qt shell** uses `stremio-shell.patch` against revision `c3a8bcb`. [Stremio source](https://github.com/Stremio/stremio-shell/tree/c3a8bcbf857d5569b6ae7444ead0dc0a0814888b)
- **Nuvio Desktop** uses `nuvio-desktop.patch` against revision `2d7f9d9`. [Nuvio source](https://github.com/NuvioMedia/NuvioDesktop/tree/2d7f9d981519112e770d02182b1de44d2cb80682)

### Use the HDR bridge with Nuvio 1.1.41 on Windows

The installed Nuvio 1.1.41 launcher can use the bridge compiled from the pinned source. In a separate working directory, put the compiled `player_bridge.dll` and Nuvio’s bundled `WebView2Loader.dll` under `build/native/windows`. Set `NUVIO_LIBMPV_PATH` for that launch to the matching `libmpv-2.dll` from the installed Nuvio bundle. Launch `Nuvio.exe` with the separate directory as its working directory. Close the current Nuvio session first so the new process can load the bridge. Starting Nuvio from its original shortcut uses the stock bridge again. Recheck compatibility before using the override with another Nuvio version.

## Verify physical switching

Run the opt-in test from the signed-in Windows desktop on an HDR-capable primary display. It requests HDR through the tray agent and checks that quitting returns to the original display state.

```powershell
$env:ROCKYKIT_TEST_DISPLAY_SWITCH = '1'
.\scripts\cargo.ps1 test --locked --release primary_mode_restores_the_original_hdr_state_on_quit '--' '--ignored' '--nocapture'
Remove-Item Env:ROCKYKIT_TEST_DISPLAY_SWITCH
```

To repeat the installed Nuvio playback check, set `ROCKYKIT_TEST_DISPLAY_SWITCH=1` and `ROCKYKIT_TEST_NUVIO_EXE` to the installed executable. For a normal launch, set `ROCKYKIT_TEST_STOCK_NUVIO=1` and `ROCKYKIT_TEST_NUVIO_DIR` to Nuvio’s install directory. For the source bridge, set `ROCKYKIT_TEST_NUVIO_DIR` to the bridge working directory and `NUVIO_LIBMPV_PATH` to the matching runtime. Point `ROCKYKIT_TEST_HDR_CLIPS` to seven-second clips named `sdr.mkv`, `pq.mkv` and `hlg.mkv`. Run the command in the signed-in desktop. The test uses a temporary watcher and Nuvio profile to verify HDR activation and display restoration.

For the isolated adapter test, close Nuvio and the regular tray watcher first. Use the same display, fixture and executable variables, set `ROCKYKIT_TEST_NUVIO_DIR` to Nuvio's install directory and leave `ROCKYKIT_TEST_STOCK_NUVIO` unset. Select the reader embedded by the regular Windows x64 build.

```powershell
.\scripts\cargo.ps1 test --locked --release --manifest-path extras/hdr/nuvio-mpv/Cargo.toml --target-dir target
$env:ROCKYKIT_TEST_NUVIO_BACKEND = 'bundled'
```

Run the test below. In adapter mode it sets `NUVIO_LIBMPV_PATH` for the test children only. It disables label detection and serves SDR, PQ, HLG and SDR again from one loopback URL.

```powershell
.\scripts\cargo.ps1 test --locked --release installed_nuvio_switches_and_restores_hdr '--' '--ignored' '--nocapture'
```
