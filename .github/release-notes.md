Windows 11 x64 build of DayLedge 0.3.0 — a native Rust/GPUI rewrite with one process, no WebView2, no account, cloud or telemetry.

### Highlights

- Native **Rust + GPUI** interface with the compact widget and taskbar **Window** modes
- Collapsible **150×32 px** progress pill, tray menu, configurable global shortcut and autostart hidden in the tray
- Native Windows toast reminders with **Done** and **Snooze 10 min** actions
- Improved mixed-DPI window positioning, keyboard accessibility and safer backup/single-instance handling
- Existing 0.2.0 task data (`%APPDATA%\DayLedge\data.json`) is preserved on upgrade

### Assets

- `DayLedge_0.3.0_x64-setup.exe` — per-user installer, no administrator rights required
- `DayLedge.exe` — portable executable

The binaries are not code-signed, so Windows SmartScreen may show a warning on first launch. DayLedge works fully offline.
