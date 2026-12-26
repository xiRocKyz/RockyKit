# System

Use **System** in the top bar or search with Ctrl+K. Back and Forward also navigate between tabs and utilities.

## Utilities

Press Ctrl+U in RockyKit or choose **Open Utilities** on the tray menu. Ctrl+F focuses search. Enter opens the first matching utility. You can also Tab to a button and press Space. **All utilities** returns to the menu. Ctrl+K searches both System and Workbench.

| Tool | How to use it |
| --- | --- |
| Storage Analyzer | Select a drive or folder, then Scan. Bars show shares of logical size. The breakdown includes file categories, the largest 60 top-level folders and 60 largest files. Logical sizes include multiple names for hard links and can differ from allocated space. |
| Duplicate Finder | Choose a folder and scan. Files with the same nonzero size are compared using SHA-256 in 128 KiB blocks. Hard links are skipped. Preview a file or select Show to inspect it in Explorer. Recycle asks you to confirm a single copy and identifies the one to keep. Both files are rehashed and must still match the scan. Only ordinary local files eligible for the Windows Recycle Bin can be moved. |
| Media Duplicate Detection | Scan a folder with up to 50,000 entries. Up to 1,000 media files are compared using small image samples, two video frames or short audio energy samples. Similar scenes or sounds can match by coincidence. Check each group manually. Use Duplicate Finder for exact matches. |
| File Locksmith | Pick a file for a Windows Restart Manager report. Processes are left running. |
| Startup Manager | Review flagged duplicate commands or missing local executables. Disable or restore a sign-in entry from your user Run key. RockyKit keeps its original command in a separate registry key until you restore it. Use Windows startup settings for machine-wide and packaged apps. |
| Uninstaller | Choose Review, confirm the registered desktop uninstaller and [review leftovers](#review-uninstall-leftovers) after it closes. Use Windows Apps for packaged apps. |
| Clipboard Manager | Enable history and copy text as usual. Pin entries to keep them in the 20-item history. Copy plain places plain text on the Windows clipboard. The independent Ctrl+Alt+V shortcut replaces clipboard formatting with plain text and pastes into the current app. Turning off history or closing the Workbench clears the in-memory history. Avoid copying secrets while enabled. |
| Always on Top | Enable Ctrl+Alt+T. Press it in the foreground window to pin or unpin that window. Disabling the shortcut releases RockyKit’s pins. |
| Window Layouts | Save up to eight arrangements of 48 visible, non-minimized windows each. Windows match by executable name and class in stacking order. Restore after opening the same applications. Automation can temporarily place one focused app. |
| Screen Colour Picker | Start capture. Move the pointer onto the desired monitor during the two-second countdown. RockyKit captures that screen once. Click a preview pixel for hex and RGB. This samples the desktop image and is unsuitable for HDR calibration. |
| Text Extractor | Move the pointer to the display to capture, then drag a rectangle in the snapshot and copy the recognized text. Requires a Windows OCR language. Screen tools share a 10 megapixel ceiling. Discard clears the snapshot and results. |
| Screen Recorder | Choose 15 or 30 fps and optionally record the default microphone, system output or both. The recording includes the entire desktop. **Stop and save before leaving** or the recording is discarded. Allow free space for temporary audio and video. Capture stops after 30 minutes or around 8 GiB. |
| System Information | Refresh for a Windows hardware snapshot. Thermal zones and battery health depend on firmware and access to Windows providers. |
| Audio Switcher | Pick an active playback or recording endpoint. Optionally use Ctrl+Alt+F9 to cycle playback devices and Ctrl+Alt+F10 to cycle microphones. Toggle Audio shortcuts in the utility or tray Preferences. The Windows default changes if the system supports PolicyConfig. Communications devices and app-specific routes may differ. |
| Display Profiles | Set up displays in Windows, then save up to eight named layouts here. Try previews the current session’s resolution, rotation, position, refresh rate and supported HDR states. Keep accepts it. Leaving or waiting 15 seconds reverts it. Reconnect the same displays before applying a layout. |
| Keep Awake | Keep Windows awake, optionally with the display on. For a specific program, open App rules and choose Keep awake while app runs. Enter 1–1440 minutes or leave it blank for an indefinite request. |
| Scheduled Actions | Choose a delay of 1–1440 minutes, then confirm Lock, Sleep, Launch, Restart or Shut down. A new timer replaces the previous one. Save work first. Windows can refuse a request. |
| Automation | Choose a temporary action and select an app executable. Enable Automation here or under tray Preferences. Most rules follow the foreground window. A running-app rule starts when a window is detected and continues until process exit. Up to 32 rules are supported. |

Screen recording, video and audio sampling require FFmpeg. Similar-image matching runs natively.

### Review uninstall leftovers

1. Open **Utilities → Uninstaller** and choose **Review** beside the app. Confirm **Uninstall** after checking the command. Keep this utility open while the vendor uninstaller runs. Cancel stops RockyKit’s wait or scan. The uninstaller can continue independently.
2. A scan starts when the process exits. If another installer window opens, finish there and choose **Scan leftovers**. You can also use that button after removing the reviewed app through Windows. RockyKit needs the original review in this session. It stops if the original registration remains or if another desktop registration uses the same product name or install path.
3. Review each full location with **Details**. Use **Check folder…** for a custom location. It replaces the previous additional folder, reruns the review and clears selections. **Nothing starts selected.** Selecting a folder or registry key also checks its listed contents. Clear any items you want to keep. Unchecking an item also unchecks its parents.
4. Choose **Remove selected** and check the counts. Files go to the Windows Recycle Bin when supported. **Selected registry values, empty keys and empty directories are removed permanently.** These locations may contain personal data or settings shared with other products. Back up anything you may need first. RockyKit rechecks each location before removal. It skips files that no longer match, locations that overlap another registered installation and items it cannot verify or access. It then scans again.

Before uninstalling, RockyKit remembers the install folder, registered executable and icon locations, and selected app-specific path settings for this review. It follows those references across fixed local drives. It checks product and publisher/product locations under local and roaming AppData, LocalLow, ProgramData, user installation folders, the desktop and Start menu. It also looks for matching INI, CFG, JSON and log files, and checks the Software branches of the user and machine registry, including the machine’s 32-bit view.

**Check folder…** searches up to eight nested levels and 2,048 entries for individual app files. RockyKit compares file names and, for executables and DLLs, can check Windows product and company metadata. It checks up to 96 binaries per review, reads version resources of up to 256 KiB each and considers at most 128 file or folder locations. It never offers an entire additional directory just because you picked it. Matches are clues to ownership. Other apps may share a name or a component. Unregistered locations, versioned names, protected items and inaccessible data may remain.

The review has no background monitor. After locating candidates, each scan visits up to 4,096 entries across eight levels, reports up to 512 items including up to 256 registry results and reads up to 2 MiB of registry value data for change detection. Individual values over 64 KiB are skipped. The results stay in memory while the utility is open. For a partial scan, review the visible items first and rescan as needed.

### Automation

Enable Automation to run app and device rules. The movie option requests that Windows keep the display and system awake for reported video sessions and playback detected by Auto HDR. Detection depends on the player. Auto HDR is controlled separately and retains its normal evidence requirements. To pause media when headphones disconnect, choose the playback output from the list and click **Pause on disconnect**. This needs a Windows media session that accepts pause requests. The battery rule uses the Windows Power saver plan when available and restores the previous plan on AC power if it still owns the change. The storage warning checks free space on the system drive every five minutes while enabled. It notifies once below 10 GiB until space recovers.

### Scan limits and game actions

Storage scans skip reparse points and offline placeholders. Scans stop at 500,000 entries and descend up to 32 levels. Duplicate scans stop at 80,000 candidates or 12 MiB of path names and show up to 500 matched files. Narrow the folder to inspect more results. The timers persist across navigation and stop when the Workbench closes.

Game Mode also offers cursor confinement, pointer settings, installed power plans, a preferred monitor, audio and display profiles. An eligible windowed game can move to a connected monitor. Exclusive fullscreen games and maximized windows can restrict placement. Use **Load devices and profiles** to list options. Game Mode rules override Automation for the same action. Display geometry follows focus and automatic HDR stays separate. Normal focus loss and orderly watcher shutdown release temporary settings. A crash or forced exit may require manually restoring settings.

## Cleanup

Choose a local drive. C: is selected first when available. RockyKit offers only categories tied to that drive. A secondary drive with no recognized temporary or cache folders may offer only its Recycle Bin. Reopen Cleanup to refresh the drive list.

| Preset | Selection |
| --- | --- |
| Minimal | Older temporary files and logs in the user and Windows Temp folders on the selected drive |
| Full | All available categories, including the entire Recycle Bin on this drive |
| Reset | Clear every checkbox |

Change any checkbox, then choose **Scan selected**. Review the estimates. **Clean up…** asks for confirmation before permanent deletion. Uncheck Recycle Bin before scanning if you want to keep its contents. Closing the tab or changing selections discards the preview. Cancel stops work between items. Files already removed cannot be recovered by cancelling.

| Category | Scope |
| --- | --- |
| Temporary files | Local AppData Temp files with tmp, temp, log or etl extensions older than seven days |
| Windows temporary files | The same extensions in the Windows Temp directory older than 14 days, subject to current permissions |
| Application crash dumps | Local CrashDumps dmp, mdmp and hdmp files older than 30 days |
| Archived error reports | Windows Error Reporting archive files older than 30 days with wer, dmp, mdmp, hdmp, cab, xml or txt extensions |
| DirectX shader cache | Local D3DSCache files unchanged for 14 days. Games may rebuild these shaders. |
| Recycle Bin | The Windows shell empties the current user's bin on the selected drive. This operation covers all items, regardless of age. |

Scans are on demand. Each pass visits up to 50,000 entries and eight directory levels. Its file preview stops at 8,192 files or about 2 MiB of paths. A partial scan can be repeated. Figures are file sizes, so the amount of disk space recovered may differ. RockyKit leaves folders intact, skips reparse points and hard links, and checks identity, age at scan time, write time and location before deleting an ordinary file. The bin has a separate volume, item count and size check. Windows empties the bin as a unit. Two bin inventories with identical totals cannot be distinguished. No administrator elevation is requested.

## Game Mode

Enable **Game Mode** to filter input while a recognized game has focus. Choose a common shortcut or type one and click **Block**. Changes are saved immediately. An empty list blocks nothing.

- **All games** applies to recognized store installations, existing manual HDR game entries, and game profiles you create. Store matching runs when global rules become active. Turn Game Mode off and back on to refresh the store list after installing games.
- **Add game…** takes the game's executable. This creates an independent input profile without adding an HDR request. Choose the running game's executable if it uses a separate launcher.
- **Include global rules** adds local rules to the global list. Switch it off for a replacement list. An empty replacement list exempts that game. To edit a global binding, select All games.
- **Remove profile** discards custom rules. A recognized game then uses the global list again.

Each list supports 24 shortcuts and you can add 24 executable profiles. Supported keys include letters, digits, F1 through F24, Num 0 through Num 9, navigation keys, Caps Lock, Tab, Enter, Space, Print Screen, common punctuation and media keys. Use Ctrl, Alt, Shift or Win before a key, for example **Ctrl+Shift+G**. Combinations match the exact modifiers. **Win** on its own blocks both Windows keys, including their normal shortcut behavior. **Mouse4**, **Mouse5** and **Middle Mouse** also support modifiers. Left and right clicks remain available. Ctrl+Alt+Delete, Ctrl+Shift+Esc and Win+L cannot be added as rules.

The tray watcher installs keyboard or mouse filters only while needed for a matched game. It checks foreground focus before suppressing events and never saves typed input. Game Mode has no effect on the HDR switch. Protected applications, games that use raw input and some Windows shortcuts may bypass these filters. Use the tray switch to disable all blocking.

### Optional game actions

- Choose pointer speed from 1 to 20 and set acceleration independently. Choose an installed power plan, or leave the current plan alone. In a per-game profile, **Keep current** skips the corresponding global action.
- Windows Focus uses the PC’s Focus and notification preferences where supported. RockyKit ends only sessions it started.
- Assign a pair of buttons on the first XInput controller to toggle primary display HDR or pause and resume Auto HDR. Each action is optional. Legacy Back + Y and Back + X assignments still work. RockyKit checks at 125 ms intervals only during a matching foreground session with a controller shortcut configured. The game can still see these buttons.
- Choose a background app only if you want RockyKit to request closure when a matching game gains focus. Save work first. The app can decline the normal window close message. Reopen is optional. It requires the selected process to have exited and the program file to appear unchanged. Reopening starts the executable without any previous arguments. A normal watcher exit or disabling Game Mode releases the session early.

## Auto HDR and the tray

**Refresh status** shows the source of a request, such as a game profile, decoded signal or file metadata. It also reports SDR, unknown formats, fullscreen requirements, background games, manual overrides, Windows refusals and display verification timeouts. Multiple visible players can contribute different signals. No titles or filenames are included. Choose **Audio devices…** in the tray to pick a default without opening the Workbench.

See [Auto HDR and playback](system-hdr.md). Right-click the tray icon for Auto HDR and Game Mode, plus the HDR controls, Video playback, Displays and Preferences submenus. **Restore HDR and quit** stops the watcher and releases its filters. Cleanup runs only from its tab.

## Workbench file tools

Choose a tool under **Files**, **Images** or **Media**. Drop files onto the open tool or use its picker. Drag-and-drop accepts up to 64 items per operation. Folder Comparison expects two directories. Selections and form fields for media exports stay in memory until the tab closes. Leaving the page cancels a running utility job and releases its preview.

| Tool | How to use it |
| --- | --- |
| Quick Preview | Choose a file or enable Ctrl+Alt+Space for one selected file in Explorer. Shows a still image, up to 32 KiB of text or a small binary sample. Poppler supplies the first PDF page. FFmpeg supplies a video frame or a waveform from up to 15 seconds of audio. |
| File Checksum | Select SHA-256 or SHA-512. Optionally enter an expected digest before choosing a file. |
| Batch Rename | Choose up to 500 files. Use {name} for the stem and {n} for three-digit numbering in sorted path order. Find and replace is literal. The preview refreshes after a short typing pause. Check it before confirming. Existing destinations are never overwritten. An error stops the batch and previous changes remain. |
| Folder Comparison | Pick two directories. RockyKit checks relative paths, sizes and SHA-256 for equal-size files. Up to 250 matching files and 250 differences are shown. Each directory tree is limited to 50,000 entries and 32 levels. |
| Bulk Image Processing | Choose the destination format, maximum edge and optional watermark. Choose up to 250 images or a source folder with up to 10,000 images in 50,000 entries. Folder exports preserve subdirectories. Choose a separate output folder. Output names end in -export. Existing files are skipped. JPEG quality applies only to JPEG. |
| Animated WebP and GIF Optimizer | Choose an animated WebP or GIF, width and frame rate. Export the first two minutes to either format. |
| Video Compressor | Set a target in whole MiB. Video bitrate is estimated from duration after allowing for audio and container overhead. Actual size can vary. |
| Video Converter | Choose H.264 MP4, HEVC MKV or VP9 WebM. NVIDIA, Intel and AMD options use hardware H.264 encoders when supported. Video exports keep the first video and optional first audio stream. |
| Video Cropper and Resizer | Enter even x, y, width and height values separated by commas. An optional output width resizes the crop proportionally. |
| Subtitle Synchronization | Open an SRT or WebVTT file up to 8 MiB. Adjust the offset by 100 ms or enter milliseconds. Set a scale such as 1000/1001 for drift. Preview the first 200 cues. To check synchronization visually, select a reference video and click Frame on a cue to inspect its adjusted start. Export includes all valid cues. Cues ending before time zero are dropped. |
| HDR to SDR | Choose Hable, Reinhard or Mobius to map tagged HDR video to BT.709. This file conversion is independent of the Auto HDR display switch. |
| Audio Noise Reduction | Apply 1–30 dB of noise reduction to the first audio track. Export WAV or FLAC. |

Video, animation and audio exports use the optional FFmpeg component. Subtitle timing runs natively. Processing is local.
