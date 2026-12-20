<div align="center">

<img src="icons/128x128.png" width="96" alt="DayLedge icon" />

# DayLedge

**A lightweight offline daily task widget for Windows 11.**

[![CI](https://github.com/CheIIau/DayLedge/actions/workflows/ci.yml/badge.svg)](https://github.com/CheIIau/DayLedge/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/CheIIau/DayLedge)](https://github.com/CheIIau/DayLedge/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows%2011-0078D4)](#requirements)
[![License](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

English · [Русский](README.ru.md)

<img src="docs/screenshot.png" width="340" alt="DayLedge widget" />

</div>

---

**DayLedge** is a small desktop planner that keeps today's tasks in sight without getting in the way. Version 0.5.0 is written in **Rust** with a native **GPUI** interface: one process, no WebView2, fully offline, with no account, cloud or telemetry.

### Features

- **Compact window and modes:** a narrow 290×300 px+ window with a custom titlebar, always-on-top pin and one-click corner positioning. In widget mode it stays out of the taskbar, lives in the system tray and collapses from a titlebar button into a compact progress pill whose content, size and click action are configurable. Window mode shows a taskbar button and Alt+Tab entry. Switch modes in Settings or from the tray menu; closing can either hide the window to the tray or quit the app.
- **Tasks:** one-off and recurring — daily, selected weekdays, monthly, yearly and every N days. Notes, priority, colored tags with icons, and reminders. The context menu can duplicate, pin/unpin, move to today/tomorrow, postpone to another date or remove recurrence.
- **Fast completion:** click a row to complete it, `Ctrl+click` to select several tasks, drag by the handle to reorder, and undo deletions or skipped occurrences for 5 seconds. Sort tasks with Smart, Manual, Priority or Time order, and hide completed tasks or notes.
- **Views:** Today, Tomorrow, a month calendar whose dots distinguish unfinished tasks from completed days, All Tasks with search, All/Not archived/Archived status, Important and tag filters plus the task editor, and Statistics with daily, weekly and monthly completion, current and best streak, a 16-week activity heatmap, habit streaks and a monthly breakdown by tag.
- **Windows reminders:** native toast notifications with **Done** and **Snooze 10 min** actions, optional sound, quiet hours, remind-before lead time and repeat reminders.
- **Appearance:** dark, light and system themes; Default, Nord, Warm and High contrast color presets; Mica or solid window backdrop; six accent presets, the Windows accent or a custom color with automatic contrast correction.
- **Formats and localization:** English and Russian UI, including the tray menu, calendar and notifications; 12/24-hour time, first day of week, and locale, DMY, MDY or YMD date formats.
- **Windows integration:** tray icon (middle-click starts a new task), optional launch at startup (starts hidden in the tray, or shows the compact pill without taking focus), configurable global shortcut (default `Ctrl+Alt+T`), single-instance guard with a cross-session data lock and per-monitor DPI-aware window positioning.
- **Accessibility:** buttons, tabs, task rows, calendar cells and checkboxes are keyboard-focusable (`Tab`) and activate with `Enter` / `Space`, with a visible focus highlight.
- **Updates:** optional check for newer GitHub Releases from Settings, with an in-app banner and a link to the release page.
- **Data:** stored locally at `%APPDATA%\DayLedge\data.json` with atomic writes and a `data.json.bak` backup; existing 0.2.0–0.4.0 task data is preserved and migrated automatically on upgrade.

### Install

1. Download `DayLedge_0.5.0_x64-setup.exe` from [**Releases**](https://github.com/CheIIau/DayLedge/releases/latest).
2. Run the installer. It installs per user and needs no administrator rights.
3. Or download the portable `DayLedge.exe` and run it without installing.

> The builds are not code-signed, so Windows SmartScreen may show a warning on first launch. This is expected for an openly built project.

<a id="requirements"></a>

**Requirements:** Windows 11 x64. The app works fully offline.

### Keyboard shortcuts

| Action | Keys |
| --- | --- |
| Move keyboard focus between controls | `Tab` / `Shift+Tab` |
| Activate the focused control | `Enter` / `Space` |
| Show / hide the window | `Ctrl+Alt+T` |
| Add a task from quick input / save the editor | `Enter` |
| Select multiple tasks | `Ctrl+click` |
| Task context menu | `Shift+F10` |
| Close menu, editor or settings | `Esc` |

### Tech stack

| Layer | Technologies |
| --- | --- |
| UI | Rust 2024, GPUI 0.3, gpui-component 1.0 |
| Storage | JSON, `serde_json`, `chrono`, `jiff` |
| Windows | Win32 / DWM, `windows`, WinRT toast notifications |

Recurrence rules, storage, the reminder scheduler and Windows integration all live in Rust.

### Build from source

You need stable Rust, Visual Studio Build Tools with C++ and the Windows SDK (including `fxc.exe`).

```powershell
cargo run                              # run from source
cargo test                             # tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo build --release --locked         # target/release/DayLedge.exe
powershell -File scripts/package.ps1   # + NSIS installer in target/
```

NSIS (`makensis.exe`) is required to build the installer. If the Windows SDK's `fxc.exe` is not discovered automatically, set `GPUI_FXC_PATH` to the x64 `fxc.exe`.

Artifacts:

```text
target/release/DayLedge.exe
target/DayLedge_0.5.0_x64-setup.exe
```

### Project layout

```text
src/                  Rust/GPUI UI, store, tray, notifications, Win32
src/domain/           models, recurrence and date rules
src/storage.rs        atomic JSON storage and backup
icons/                application icon and exe resources
installer/            NSIS installer script
scripts/              release packaging
docs/                 README screenshot
.github/              CI and release workflows
```

### License

[GNU General Public License v3.0](LICENSE).
