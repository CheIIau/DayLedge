Windows 11 x64 build of DayLedge 0.4.0 — a native Rust/GPUI offline daily task widget with more customization, statistics and notification controls.

### Highlights

- **Task context menu:** duplicate, pin/unpin, move to today/tomorrow, postpone to another date and remove recurrence
- **Sorting and filters:** Smart, Manual, Priority and Time sort modes; hide completed, archived tasks and notes
- **Statistics tab:** daily, weekly and monthly completion, current and best streak, a 16-week activity heatmap and habit streaks
- **Notifications:** sound toggle, quiet hours, remind-before lead time, repeat reminders, and snooze that respects quiet hours
- **Pill and tray:** configurable pill content, size and click action; middle-click in the tray starts a new task; closing can hide to tray or quit
- **Appearance:** Default, Nord, Warm and High contrast color presets, Acrylic backdrop, background opacity and separate light/dark accents
- **Formats:** 12/24-hour time, first day of week, and locale, DMY, MDY or YMD date formats
- **Update check:** check GitHub Releases from Settings with an in-app update banner
- Existing task data (`%APPDATA%\DayLedge\data.json`) is preserved and migrated automatically; newer data files stay read-only for older 0.3.0 builds

### Assets

- `DayLedge_0.4.0_x64-setup.exe` — per-user installer, no administrator rights required
- `DayLedge.exe` — portable executable

The binaries are not code-signed, so Windows SmartScreen may show a warning on first launch. DayLedge works fully offline; the optional update check contacts GitHub Releases only when requested.
