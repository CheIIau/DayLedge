# DayLedge — Product & Technical Specification

## 1. Overview
**DayLedge** is a lightweight, offline-first Windows 11 desktop task widget and daily checklist built with **Tauri v2 (Rust backend)** and **Vue 3 + TypeScript (frontend)**.

- **App Name:** DayLedge
- **Bundle Identifier / AUMID:** `com.dayledge.app`
- **Target OS:** Windows 11 (x64, build 22000+)
- **Core Goals:** Native Windows 11 Fluent look (dark theme first), near-zero idle CPU (`0%`), fast startup, atomic local persistence, flexible recurrence + calendar scheduling, native Windows 11 Toast notifications, bilingual UI (`en` / `ru`).

---

## 2. Architecture & Responsibilities

Maintain a strict boundary between backend and frontend:

- **Rust Backend (`src-tauri/`)** — single source of truth for:
  - Domain model & recurrence/logical-day evaluation engine
  - Atomic JSON storage in `%APPDATA%\DayLedge\data.json`
  - Background reminder & day-rollover scheduler
  - Native Windows 11 Toast notifications & AUMID shortcut setup
  - Windows DWM integration (rounded corners, Mica/Acrylic, system theme watcher)
  - Window placement (`SPI_GETWORKAREA` + DPI awareness), Always-on-Top / Standard Window mode switching, System Tray, Autostart, Global Hotkey, Single-Instance lock
- **Vue 3 + TypeScript Frontend (`src/`)** — thin reactive UI layer:
  - Renders views from typed Tauri `invoke` commands and listens to backend events (`state-updated`, `theme-changed`, `day-changed`, `focus-task`)
  - No business logic duplication (never recalculate recurrence rules in JS; ask Rust for computed day/month projections)

---

## 3. Window & OS Integration Behavior

### 3.1 Window Modes
Support two independent controls plus a quick preset switch in Settings and Tray:

1. **Window Mode (`window_mode: "widget" | "standard"`):**
   - `widget` (default): Frameless (`decorations: false`), custom compact 32px title bar with drag region, rounded Windows 11 corners via DWM, optional `skip_taskbar: true` (lives in tray + screen corner).
   - `standard`: Native Windows title bar (`decorations: true`), visible in taskbar (`skip_taskbar: false`), behaves like a standard Windows 11 desktop application.
2. **Always on Top (`always_on_top: bool`):**
   - Default `true`. Can be toggled independently in Settings, via a quick pin icon in the widget title bar, or from the Tray menu.
3. **Compact Mode (Widget mode only):**
   - One-click collapse button in the header shrinks the window into a compact floating pill (`~164 × 38 px`) anchored to the bottom-right corner, showing progress (e.g., `2 / 5 ✓`) and an expand button.

### 3.2 Geometry & Positioning
- Default expanded size: `336 × 460 px` (min `290 × 300 px`, resizable).
- First launch position: bottom-right corner of the primary monitor work area (`SPI_GETWORKAREA` minus `16 px` margin from screen edge and taskbar, respecting Windows DPI scaling).
- Persist window `(x, y, width, height)` on move/resize (debounced 500ms).
- On startup, validate saved coordinates against currently connected monitors; if off-screen (e.g., external monitor disconnected), reset to primary monitor bottom-right corner.

### 3.3 System Tray, Hotkey, Autostart & Single Instance
- **Single Instance:** Use `tauri-plugin-single-instance`. Re-launching the `.exe` focuses/unhides the existing window instead of spawning a second process.
- **Close Behavior:** Clicking close (`×`) in `widget` mode hides to tray. In `standard` mode, configurable or hides to tray (actual exit is always available in Tray -> Exit).
- **Tray Menu (localized `en`/`ru`):**
  - Show / Hide Window
  - Always on Top (checkbox)
  - Window Mode: Widget / Standard
  - Launch at Windows Startup (checkbox via `tauri-plugin-autostart`)
  - Separator
  - Exit
- **Left-click on Tray Icon:** Toggles window visibility and brings it to foreground.
- **Global Hotkey:** Default `Ctrl+Alt+T` (via `tauri-plugin-global-shortcut`) toggles window show/focus/hide.

---

## 4. Domain Model & Data Schema

- Stored at `%APPDATA%\DayLedge\data.json`.
- All writes MUST be **atomic**: serialize to `data.json.tmp`, flush/sync, then atomically replace `data.json`. Keep a single rolling backup `data.json.bak` on valid loads/writes in case of corruption.
- On startup and logical-day rollover, `fired_reminders` older than 7 days and `completions`/`skipped` entries older than 365 days are pruned. `one_off_completions` are retained because they hide completed one-off tasks.

```json
{
  "schema_version": 3,
  "settings": {
    "language": "ru",
    "theme": "system",
    "window_mode": "widget",
    "always_on_top": true,
    "skip_taskbar_in_widget": true,
    "backdrop": "mica",
    "day_start_hour": 0,
    "autostart": false,
    "global_shortcut": "Ctrl+Alt+T",
    "notifications_enabled": true,
    "accent_color": "#4cc2ff",
    "window_bounds": {
      "x": null,
      "y": null,
      "width": 336,
      "height": 460,
      "compact": false
    }
  },
  "tasks": [
    {
      "id": "550e8400-e29b-41d4-a716-446655440000",
      "title": "Выпить таблетки",
      "notes": "",
      "recurrence": { "type": "daily" },
      "start_date": "2026-12-12",
      "reminder_time": "09:00",
      "created_at": "2026-12-12T18:00:00Z",
      "archived": false,
      "order": 0,
      "tag_id": null,
      "priority": "normal"
    }
  ],
  "tags": [
    { "id": "00000000-0000-0000-0000-000000000001", "name": "Дом", "icon": "home", "color": "blue", "order": 0 }
  ],
  "completions": {
    "2026-12-12": [
      {
        "task_id": "550e8400-e29b-41d4-a716-446655440000",
        "completed_at": "2026-12-12T09:04:12Z"
      }
    ]
  },
  "skipped": {
    "2026-12-12": ["550e8400-e29b-41d4-a716-446655440000"]
  },
  "one_off_completions": {
    "660e8400-e29b-41d4-a716-446655440001": {
      "logical_date": "2026-12-12",
      "completed_at": "2026-12-12T14:20:00Z"
    }
  },
  "fired_reminders": {
    "2026-12-12": ["550e8400-e29b-41d4-a716-446655440000"]
  }
}
```

### 4.1 Recurrence Variants (`RecurrenceRule`)
Tagged enum serialized with `#[serde(tag = "type", rename_all = "snake_case")]`:

1. **`once`**: `{ "type": "once", "date": "2026-12-15" | null }`
   - If `date == null`: unscheduled task; appears in **Today** every day until completed.
   - If `date == Some(d)`: appears on calendar date `d`. If `d < current_logical_date` and not completed, appears in **Today** marked as **Overdue** (`is_overdue: true`).
   - Once completed, recorded in `one_off_completions` with `logical_date = current_logical_date`. It remains visible (checked & struck-through) for the rest of `current_logical_date`, and disappears automatically on the next logical day.
2. **`daily`**: `{ "type": "daily" }`
   - Active on every logical date `d >= start_date`.
3. **`weekly`**: `{ "type": "weekly", "weekdays": [1, 3, 5] }`
   - ISO weekday numbers (`1 = Mon` ... `7 = Sun`, non-empty). Active when `d >= start_date` and `d.weekday()` is in `weekdays`.
4. **`monthly`**: `{ "type": "monthly", "day": 31 }`
   - `day` in `1..=31`. Active when `d >= start_date` and `d.day() == min(day, days_in_month(d.year(), d.month()))`. (e.g., day `31` triggers on Feb 28 in non-leap years and Feb 29 in leap years).
5. **`yearly`**: `{ "type": "yearly", "month": 2, "day": 29 }`
   - `month` in `1..=12`, `day` in `1..=31`. Active when `d >= start_date`, `d.month() == month`, and `d.day() == min(day, days_in_month(d.year(), month))`.
6. **`every_n_days`**: `{ "type": "every_n_days", "days": 14 }`
   - `days` in `1..=3650`. Active when `d >= start_date` and `(d - start_date) % days == 0`; the interval is anchored to `start_date`.

### 4.2 Logical Day Boundary (`day_start_hour`)
- Configurable integer `0..=6` (default `0`, meaning `00:00`).
- Formula for current logical date given local time `now`:
  ```rust
  fn logical_date(now: DateTime<Local>, day_start_hour: u8) -> NaiveDate {
      if now.hour() < day_start_hour as u32 {
          now.date_naive() - chrono::Duration::days(1)
      } else {
          now.date_naive()
      }
  }
  ```
- **Sleep / Hibernation Resilience:** Never rely on a countdown timer to midnight. Compare `logical_date(Local::now(), day_start_hour)` against the last observed logical date on every scheduler tick (every 20s). When it changes, emit `day-changed` to the frontend and prune `fired_reminders` entries older than 7 days.

### 4.3 Task Sorting in Views
Within Today / selected date:
1. Uncompleted overdue one-off tasks first (oldest first), important before normal.
2. Uncompleted tasks with `reminder_time` (important first, then chronological ascending)
3. Uncompleted tasks without `reminder_time` (important first, then by `order`, then `created_at`); these rows can be reordered by drag-and-drop.
4. Completed tasks at the bottom (struck-through, dimmed).

---

## 5. Native Windows 11 Notifications

- **Behavior (Iteration 1):** Single native Windows 11 Toast notification when a task's `reminder_time` is reached for an active, uncompleted occurrence. The toast has **Done** and **Snooze 10 min** buttons; snooze re-delivers after 10 minutes. No repeating loops otherwise.
- **Scheduler Loop:**
  - Single lightweight async background task waking every **20 seconds** (`0%` idle CPU).
  - Computes `current_logical_date` and current local `HH:MM`.
  - For each active, non-archived, uncompleted task on `current_logical_date` with `reminder_time = Some(t)`:
    - Determine the reminder's wall-clock `NaiveDateTime` for `current_logical_date`:
      - If `t.hour() < day_start_hour`, reminder wall-clock date is `current_logical_date + 1 day`, else `current_logical_date`.
    - Trigger if `now >= reminder_dt`, `now - reminder_dt <= 15 minutes` (avoids spamming hours-old reminders on wake, while surviving brief sleep/startup), and `task.id` is not in `fired_reminders[current_logical_date]`.
    - Record `task.id` in `fired_reminders[current_logical_date]` and persist atomically.
- **Windows 11 AUMID & Shortcut Requirement:**
  - Windows 11 requires a registered `AppUserModelID` via a Start Menu `.lnk` shortcut to display Toast notifications with the app's own name and icon.
  - Configure Tauri NSIS installer bundle with identifier `com.dayledge.app`.
  - Additionally implement `src-tauri/src/win_aumid.rs`: on Windows startup (if running as a portable `.exe` without an existing Start Menu shortcut), ensure `%APPDATA%\Microsoft\Windows\Start Menu\Programs\DayLedge.lnk` exists with `System.AppUserModel.ID = "com.dayledge.app"` pointing to `current_exe()`.
  - Use `tauri-winrt-notification` (or `windows` WinRT ToastNotificationManager) with `app_id = "com.dayledge.app"`.
  - Notification payload: Title = app name (`DayLedge`) or localized header (`Напоминание` / `Reminder`), Body = `"{reminder_time} · {task.title}"`.
  - Clicking the notification activates/focuses the DayLedge window. Clicking **Done** marks the occurrence complete; **Snooze 10 min** re-delivers the toast after ten minutes.
  - Notification delivery is verified by real reminders; no separate test button in Settings.

---

## 6. Views & User Flows

1. **Today (Default View):**
   - Header: Localized date (`12 декабря, Сб` / `Sat, Dec 12`), progress counter (`2 / 5`), compact toggle, pin toggle, settings icon.
   - Quick-add bar at top or bottom (`Enter` adds a quick task for Today; `+` button opens full task editor popover/drawer for recurrence, calendar date, and reminder time).
   - Clean scrollable task list. Clicking a task row toggles completion; `Ctrl+click` selects multiple rows; dragging starts only from the six-dot grip to the left of the checkbox.
   - Subtle recurrence badge (e.g., `Ежедн.` / `Daily`, `Пн, Ср`, `09:00`), overdue pill if applicable, hover edit/delete icons.
   - Deleting shows a 5-second undo toast; right-click opens a custom task context menu (edit, move one-off to today/tomorrow, skip a recurring occurrence, toggle priority, delete) instead of the WebView2 native menu.
   - Each task can have one tag (icon + palette color); important tasks show a flag and sort above normal ones. Tags and priority are edited in the task modal.
   - Ctrl-click selects multiple rows and shows a bulk action bar for completing, un-completing, or deleting the selected tasks. Bulk completion is only available for actionable days (Today and past/today calendar days).
   - All Tasks view has title/notes search, tag filter, and all/active/archived filters.
   - Settings has a compact tag manager: rename, pick an icon, pick a palette color, add/delete tags.
   - Empty state when all tasks are done or none exist.
2. **Calendar / Schedule View:**
   - Compact month grid (Monday-first for `ru`, configurable or Monday-first default) with subtle accent dots on days that have scheduled tasks (one-off or recurring).
   - Clicking any date shows tasks scheduled for that date and allows adding a task directly on that date (`+ Add for 18 Dec`).
   - Quick filter tabs inside Schedule or top nav: **Today** | **Tomorrow** | **Calendar** | **All Tasks** (manage/edit/delete recurring templates and upcoming items).
3. **Task Create / Edit Modal (Inline Drawer):**
   - Title (required, auto-focused)
   - Recurrence selector: `Once` | `Daily` | `Weekly` | `Monthly` | `Yearly` | `Every N days`
   - Contextual recurrence controls:
     - `Once`: optional date picker (with quick buttons: `Today`, `Tomorrow`, `No date`)
     - `Weekly`: 7 weekday toggle pills (`Mon..Sun` / `Пн..Вс`)
     - `Monthly`: day of month picker (`1..31`)
     - `Yearly`: month + day picker
     - `Every N days`: numeric input `1..=3650` plus quick presets (7/14/30/90/180)
   - Reminder time toggle + `HH:MM` 24-hour time input
   - Optional short note
   - Save / Cancel / Delete
4. **Settings View:**
   - Divided into compact tabs: **General**, **Window**, **Tags**, **System**.
   - **Language:** English / Русский (instant live switch; auto-detect Windows locale on first launch)
   - **Theme:** System (Windows 11) / Dark / Light
   - **Accent color:** theme default, six presets, or a custom color picker. The accent drives checkboxes, tabs, CTAs, calendar selection and focus rings with computed readable foreground text.
   - **Window Material:** Mica (Win11) / Solid
   - **Window Mode:** Floating Widget / Standard Window
   - **Always on Top:** Toggle
   - **Hide from Taskbar (Widget mode):** Toggle
   - **Window position:** one-click top-left / top-right / bottom-left / bottom-right placement inside the primary monitor work area.
   - **Day Rollover Hour:** Dropdown `00:00` .. `06:00`
   - **Launch with Windows:** Toggle
   - **Notifications:** Enable toggle
   - **Data folder:** "Open data folder" button (`%APPDATA%\DayLedge`)

---

## 7. Localization (`en` / `ru`)
- Lightweight typed dictionary in `src/i18n/` (`en.ts`, `ru.ts`) — zero heavy i18n dependencies required.
- All UI labels, tooltips, empty states, recurrence summaries, weekdays, months, and tray menu items must be localized.
- Rust Tray menu rebuilds/updates labels immediately when `language` changes in Settings.