# System

Use **System** in the top bar or search for Auto HDR, Game Mode or Cleanup with Ctrl+K. Back and Forward also navigate between tabs.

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

## Auto HDR and the tray

See [Auto HDR and playback](system-hdr.md). Right-click the tray icon for Auto HDR and Game Mode, plus the HDR controls, Video playback, Displays and Preferences submenus. **Restore HDR and quit** stops the watcher and releases its filters. Cleanup runs only from its tab.
