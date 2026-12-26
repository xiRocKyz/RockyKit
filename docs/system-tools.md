# System

Use **System** in the top bar or search with Ctrl+K. Back and Forward also navigate between tabs and utilities.

## Utilities

Pick a tool from the drop-down. All processing is local.

| Tool | How to use it |
| --- | --- |
| Storage Analyzer | Select a drive or folder, then Scan. Bars show shares of logical size. The breakdown includes file categories, the largest 60 top-level folders and 60 largest files. Logical sizes include multiple names for hard links and can differ from allocated space. |
| Duplicate Finder | Choose a folder and scan. Files with the same nonzero size are compared using SHA-256 in 128 KiB blocks. Hard links are skipped. Review groups with Show in Explorer. RockyKit leaves the originals intact. |
| Audio Switcher | Pick an active playback or recording endpoint. The Windows default changes if the system supports PolicyConfig. Communications devices and app-specific routes may differ. |
| Display Profiles | Set up displays in Windows, then save up to eight named layouts here. Try previews the current session’s resolution, rotation, position, refresh rate and supported HDR states. Keep accepts it. Leaving or waiting 15 seconds reverts it. Reconnect the same displays before applying a layout. |
| Keep Awake | Keep Windows awake, optionally with the display on. Enter 1–1440 minutes or leave it blank for an indefinite request. |
| Scheduled Actions | Choose a delay of 1–1440 minutes, then confirm Lock, Sleep, Launch, Restart or Shut down. A new timer replaces the previous one. Save work first. Windows can refuse a request. |
| File Locksmith | Pick a file for a Windows Restart Manager report. Processes are left running. |
| Batch Rename | Choose up to 500 files. Use {name} for the stem and {n} for three-digit numbering in sorted path order. Find and replace is literal. Check the preview before confirming. Existing destinations are never overwritten. An error stops the batch and previous changes remain. |
| Screen Colour Picker | Start capture. After RockyKit minimizes, the primary screen is captured once. Click a preview pixel for hex and RGB. This samples the desktop image and is unsuitable for HDR calibration. |
| Text Extractor | Drag a rectangle in the snapshot and copy the recognized text. Requires a Windows OCR language. Screen tools share a 10 megapixel ceiling. Discard clears the snapshot and results. |
| Automation | Choose a temporary action and select an app executable. Enable Automation here or under tray Preferences. Rules follow the foreground window. Up to 32 rules are supported. |

Storage scans skip reparse points and offline placeholders. Scans stop at 500,000 entries and descend up to 32 levels. Duplicate scans stop at 80,000 candidates or 12 MiB of path names and show up to 500 matched files. Narrow the folder to inspect more results. The timers persist across navigation and stop when the Workbench closes.

Game Mode also offers cursor confinement, pointer settings, the high performance plan, audio and display profiles. Use **Load devices and profiles** to list options. Game Mode rules override Automation for the same action. Display geometry follows focus and automatic HDR stays separate. Normal focus loss and orderly watcher shutdown release temporary settings. A crash or forced exit may require manually restoring settings.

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

- Windows Focus uses the PC’s Focus and notification preferences where supported. RockyKit ends only sessions it started.
- The first XInput controller supports Back + Y for the primary display HDR toggle and Back + X for pausing or resuming Auto HDR. Each shortcut is opt-in. RockyKit checks at 125 ms intervals only during a matching foreground session with a controller shortcut configured. The game can still see these buttons.
- Choose a background app only if you want RockyKit to request closure when a matching game gains focus. Save work first. The app can decline the normal window close message. Reopen is optional. It requires the selected process to have exited and the program file to appear unchanged. Reopening starts the executable without any previous arguments. A normal watcher exit or disabling Game Mode releases the session early.

## Auto HDR and the tray

**Refresh status** shows the source of a request, such as a game profile, decoded signal or file metadata. It also reports SDR, unknown formats and fullscreen requirements. Multiple visible players can contribute different signals. No titles or filenames are included. Choose **Audio devices…** in the tray to pick a default without opening the Workbench.

See [Auto HDR and playback](system-hdr.md). Right-click the tray icon for Auto HDR and Game Mode, plus the HDR controls, Video playback, Displays and Preferences submenus. **Restore HDR and quit** stops the watcher and releases its filters. Cleanup runs only from its tab.
