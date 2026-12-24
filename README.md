# Waypoint Vault

A Windows desktop manager for **ARK Survival Ascended** waypoints and graphics presets. The app runs locally and includes the map artwork and SQLite. You can move the executable without moving your data.

![Current tab showing two waypoints on The Island and their coordinates](docs/screenshots/current.png)

## First use

1. Run `WaypointVault.exe` from the release folder, or `cargo run --release --locked` from source.
2. The app starts with no game file configured. In **Current**, click **Choose file** and select your `GameUserSettings.ini`. The app remembers your choice. To change it later, open **Settings → Choose game file**.
3. Use **Utility → Back up waypoints** to save a dated copy of every map in **Current**. Use **Copy all** in the map sidebar to add the points to **Collected**, which starts empty. Both actions leave the game file untouched.
4. **Close ARK before changing Current or applying a preset.** The game can replace its settings when it exits. Use **F5** to refresh the app after playing.

## Everyday use

| Task | Steps |
| --- | --- |
| Temporarily remove points from the game | In **Current**, choose a map, select points and click **Move**. Check the destination and confirm. |
| Restore points and retain a backup | Select them in **Collected**, then **Copy** to **Current**. |
| Restore and remove the saved copy | Select them in **Collected**, then **Move** to **Current**. |
| Recover from an older file | Click **Import** and choose the INI or a renamed backup, regardless of extension. Valid waypoints from all maps go into **Collected**. |
| Restore all maps from a backup | Select a manual or automatic backup in **Utility**, choose **Merge** or **Overwrite**, then click **Restore** and confirm. |
| Review a backup in Collected | Select it in **Utility** and click **Import backup**. This adds missing points to **Collected** and leaves **Current** unchanged. |
| Save a portable copy | **Export** writes the selection, or the visible list on the current map when nothing is selected. **Utility → Export collection** writes the entire collection. Choose a new filename. |
| Delete points | The trash button removes the selected points from the active tab after confirmation. Deletions from **Collected** are permanent. |

The collection works even when the game file is unavailable. Transfers are applied immediately. The app asks for confirmation before writing the game file or removing anything.

![Collected tab showing six saved waypoints on The Island and their visibility settings](docs/screenshots/collected.png)

## Preset

1. Choose your graphics options in ARK, exit the game and press **F5** in Waypoint Vault. Open **Preset** to see how many supported settings were found in each file.
2. Click **Save current**, enter a unique name and click **Save**. This stores the supported values from `GameUserSettings.ini` and the optional `Engine.ini` in the same folder. It leaves both files untouched.
3. Select a saved preset to compare its values with the current files. **Changes only** filters the preview. Click **Apply preset**, review the destination and the number of changes per file, then confirm. **Rename** and **Delete** only affect the local preset library.

![Preset showing changes to resolution, quality and fog in both game files](docs/screenshots/preset.png)

Presets cover resolution, frame rate, upscaling, HDR, quality groups, lighting, foliage and other rendering effects. Only [explicitly supported file, section and key combinations](src/ini/graphics.rs) with recognized values are saved and applied. Server rules, audio, waypoints, unknown options and settings absent from the preset stay as they are. Console commands entered during play can only be captured if they are written to a supported INI entry.

Applying a preset edits individual values, keeping comments, formatting and file encoding. For repeated scalar keys in a section, the last assignment is used. **Missing** entries are added in their saved sections. The app creates `Engine.ini` only when a preset supplies settings for it. If an existing value cannot be safely edited or a file changes after the preview, the operation stops. Check the files and press **F5** before retrying.

Before replacing existing files, the app archives the originals in a ZIP under **Utility → Game settings**. These automatic ZIPs contain only the files being changed. For a quick way to switch back, save the current settings as another preset first.

## Utility

**Back up waypoints** saves all valid points from the configured game file, including hidden points, repeated entries and maps outside the current selection. Each click creates a separate waypoint-only INI. The history lists the newest backup first, with local time, source and waypoint count. **F5** refreshes the history and both waypoint lists.

![Utility tab with waypoint backups, game settings archives and the Dragontopia barrier calculator](docs/screenshots/utility.png)

To restore, select a row under **Waypoint backups** and choose a mode.

* **Merge** adds missing waypoints and keeps the current version of each match.
* **Overwrite** replaces all valid waypoints across all maps with the saved list in its original order, including repeated entries.

Click **Restore** and check the source and destination before confirming. Both modes preserve other settings, malformed lines and **Collected**. Before a waypoint change to the game file, the app saves a complete copy of the original INI. To undo a waypoint restore, select that **Automatic** entry and use **Overwrite**.

**Create ZIP** saves every INI file directly inside the folder containing the selected game file. It includes uppercase extensions and skips subfolders. Each ZIP appears in the separate **Game settings** history. Use **Open data folder** and open `Backups` to access the archives. **Open game settings folder** opens the directory containing the configured INI.

### Dragontopia Elemental Island barrier calculator

Open the [barrier calculator](docs/screenshots/barrier.png) at the bottom left of **Utility**. Enter the in-game day and time (`HH:MM`) to see whether the barrier is open, when it will next open or close, and how much time remains in-game and in real life. The result updates as you type. No game file is required.

Use the arrows beside **In-game day** to go forward or back one day. The app remembers the last valid day even after a restart. The time and server settings are kept for the current session.

The v104.5 defaults use a 3-day cycle, with the barrier open for 1.75 days and an opening at day 4, 12:00. One game day takes 60 real minutes. At day 10, 12:00, for example, the barrier is open and closes on day 12 at 06:00, in 1 hour and 45 real minutes.

Expand **Server settings** to adjust the cycle, open duration, reference opening or real minutes per game day. Use a period or comma for decimals. **Reset defaults** restores the four server values and keeps your day and time.

## Map and list

* Select a map on the left. Counts include points whose in-game visibility is off. The eye column shows the saved visibility flag. Cycle **All**, **Shown** and **Hidden** to filter.
* Click a row, a pin or its label. Use checkboxes or Ctrl-click to select several points, Shift-click to select a range and Ctrl+A to select or clear all visible points. Changing maps clears the selection. Filtering removes hidden rows from the selection.
* Ctrl+F searches names, tags and IDs. Click a coordinate header to sort, or **Name** to alternate between alphabetical and file order.
* Drag the map to pan. Scroll to zoom around the pointer. The map toolbar controls grid lines, labels and the expanded view. Press Escape to return. Zoom in to separate nearby markers.
* Double-click a row or click the information button for full coordinates, flags, character, tag, ID and the original INI line. The copy button in the coordinate panel copies full-precision X, Y and Z.
* GPS positions are estimates using per-map bounds. Map updates can affect alignment. Unknown maps use a local X/Y grid fitted to the points. Genesis uses a separate ocean view for high-altitude entries. The app always transfers the original saved coordinates.

## Storage and recovery

* The waypoint collection, graphics presets, remembered path and last barrier calculator day are stored in `%LOCALAPPDATA%\WaypointVault\waypoints.sqlite3`. Use **Utility → Open data folder** to find them.
* All backups are kept in `%LOCALAPPDATA%\WaypointVault\Backups` until you remove them. The file prefixes are `Waypoints-` for manual waypoint backups, `GameUserSettings-` for automatic copies and `GameSettings-` for ZIP archives. Leave the UTC timestamp and item count in the filename so the app can list each backup.
* Automatic INIs and ZIP files contain other game settings. Keep them private. Use waypoint-only backups or exports for sharing.
* Active-file writes check for external changes, validate the revised document and use a temporary file in the same folder. A failed transfer can leave an extra copy at the destination. Refresh before retrying.
* The app reads one `SavedMinimapMarks` record per line in any section. Other lines, including malformed waypoint records, are retained. The app supports UTF-8 with or without a BOM and UTF-16 with a BOM. The file size limit is 64 MiB.
* Duplicate matching uses map name (case-insensitive), exact waypoint name, numeric X/Y/Z and CharacterID. ID and CustomTag can recur. Import and copy keep an existing match. Moving a match removes the source only when the stored lines are identical. If the lines differ, both copies stay in place and the app reports the conflict.
* Restores insert the original line in the ShooterGame user settings section when present. Exports contain only a section header and selected waypoint lines.

## Development

Build with stable Rust, the MSVC toolchain and the Windows SDK. SQLite is compiled into the executable.

```powershell
cargo fmt --check
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
cargo build --release --locked
```

Cargo creates `target\release\waypoint-vault.exe`. The [map credits](assets/SOURCES.md) list each included image and coordinate reference. This is an unofficial fan utility.
