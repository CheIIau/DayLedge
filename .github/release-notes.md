Windows 11 x64 build of DayLedge 0.5.0 — a native Rust/GPUI offline daily task widget with clearer settings, richer calendar/filter views and statistics.

### Highlights

- **Settings:** General is split into Appearance, Tasks and Reminders sections with clear section headings, consistent segmented controls and tooltips for sort modes; shortcut Apply, warnings on top and a focus trap for keyboard navigation
- **All Tasks filters:** status filter (All / Not archived / Archived) plus an Important toggle alongside search and tag filtering; clearing filters resets all of them
- **Calendar:** task dots distinguish days with unfinished tasks from fully completed days and preview upcoming days
- **Statistics:** a new "By tag (this month)" breakdown joins daily, weekly and monthly completion, current and best streak, the 16-week activity heatmap and habit streaks
- **Appearance simplified:** one custom accent color for both themes with contrast correction, Mica or solid window backdrop and Default, Nord, Warm and High contrast palettes
- **Reliability:** unified accent save/rollback handling, safer tray exit and close behaviour, and expanded business-logic tests including the reminder scheduler and calendar markers
- **Existing features:** task context menu, sorting and hiding, notifications with sound/quiet hours/lead time/repeat, configurable compact pill, tray integration, formats (12/24h, first day of week, date formats) and optional GitHub update check
- Existing task data (`%APPDATA%\DayLedge\data.json`) is preserved and migrated automatically; acrylic backdrops become solid and a legacy light accent is carried over to the shared accent when it is empty or the saved theme is Light. Downgrading to 0.4.0 resets the removed appearance options to defaults.

### Assets

- `DayLedge_0.5.0_x64-setup.exe` — per-user installer, no administrator rights required
- `DayLedge.exe` — portable executable

The binaries are not code-signed, so Windows SmartScreen may show a warning on first launch. DayLedge works fully offline; the optional update check contacts GitHub Releases only when requested.
