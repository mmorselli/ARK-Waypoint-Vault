# Waypoint Vault

A Windows desktop manager for **ARK Survival Ascended**. The app runs locally and includes the map artwork, SQLite and an English interface. You can move the executable without moving your data.

## First use

1. Run `WaypointVault.exe` from the release folder, or `cargo run --release --locked` from source.
2. Check the path at the bottom of the window. The first launch looks for `GameUserSettings.ini` under `T:\giochi\steam\steamapps\common\ARK Survival Ascended\ShooterGame\Saved\Config\Windows`. Open **Settings → Choose game file** to use a different installation. The app remembers your choice.
3. Click **Back up all** to copy every map from **Current** to **Collected**. This leaves your game file untouched. The collection starts empty.
4. **Close ARK before changing Current.** The game can replace its settings when it exits. Use **F5** to refresh both lists after playing.

## Everyday use

| Task | Steps |
| --- | --- |
| Temporarily remove points from the game | In **Current**, choose a map, select points and click **Move**. Check the destination and confirm. |
| Restore points and retain a backup | Select them in **Collected**, then **Copy** to **Current**. |
| Restore and remove the saved copy | Select them in **Collected**, then **Move** to **Current**. |
| Recover from an older file | Click **Import** and choose the INI or a renamed backup, regardless of extension. Valid waypoints from all maps go into **Collected**. |
| Recover from an automatic backup | Choose **Settings → Import backup**. Review the imported points before copying them to **Current**. |
| Save a portable copy | **Export** writes the selection, or the visible list on the current map when nothing is selected. **Settings → Export collection** writes the entire collection. Choose a new filename. |
| Delete points | The trash button removes the selected points from the active tab after confirmation. Deletions from **Collected** are permanent. |

The collection works even when the game file is unavailable. Transfers are applied immediately. The app asks for confirmation before writing the game file or removing anything.

## Map and list

* Select a map on the left. Counts include points whose in-game visibility is off. The eye column shows the saved visibility flag. Cycle **All**, **Shown** and **Hidden** to filter.
* Click a row, a pin or its label. Use checkboxes or Ctrl-click to select several points, Shift-click to select a range and Ctrl+A to select or clear all visible points. Changing maps clears the selection. Filtering removes hidden rows from the selection.
* Ctrl+F searches names, tags and IDs. Click a coordinate header to sort, or **Name** to alternate between alphabetical and file order.
* Drag the map to pan. Scroll to zoom around the pointer. The map toolbar controls grid lines, labels and the expanded view. Press Escape to return. Zoom in to separate nearby markers.
* Double-click a row or click the information button for full coordinates, flags, character, tag, ID and the original INI line. The copy button in the coordinate panel copies full-precision X, Y and Z.
* GPS positions are estimates using per-map bounds. Map updates can affect alignment. Unknown maps use a local X/Y grid fitted to the points. Genesis uses a separate ocean view for high-altitude entries. The app always transfers the original saved coordinates.

## Storage and recovery

* The database and remembered path are stored in `%LOCALAPPDATA%\WaypointVault\waypoints.sqlite3`. Use **Settings → Open data folder** to find them.
* Every actual rewrite first saves a complete timestamped INI in `%LOCALAPPDATA%\WaypointVault\Backups`. These files contain your other settings as well. Keep them private. Automatic backups are retained until you remove them. Use the waypoint-only exports for sharing.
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
