# Implementation Prompt for Coding Agent — DayLedge

Read `SPEC.md` and `UI_DESIGN.md` completely before writing any code. Build **DayLedge**, a native-feeling Windows 11 desktop task widget and daily planner using **Tauri v2 (Rust)** + **Vue 3 (`<script setup lang="ts">`) + TypeScript + Vite**.

## 1. Tech Stack & Dependency Discipline
- **Backend:** Rust (edition 2021+), Tauri v2 (`tauri`), `serde`, `serde_json`, `chrono`, `uuid`, `tokio`, `directories`, `window-vibrancy`, `windows` (minimal feature flags: Win32 DWM, UI, System/Com/Shell for AUMID shortcut), `tauri-plugin-single-instance`, `tauri-plugin-autostart`, `tauri-plugin-global-shortcut`, `tauri-winrt-notification` (or `tauri-plugin-notification`).
- **Frontend:** Vue 3, TypeScript (strict mode), Vite. **Do NOT install heavy UI component libraries** (no Vuetify, Element Plus, PrimeVue, Tailwind bloat). Write clean, modular, token-based Fluent CSS directly matching `UI_DESIGN.md`.
- **Icons:** Lightweight inline SVG icon component (Fluent-style 1.5px stroke icons) — no bloated icon packs.

## 2. Required Project Structure
Organize the repository cleanly with clear domain separation:

```text
dayledge/
├── SPEC.md
├── UI_DESIGN.md
├── package.json
├── tsconfig.json
├── vite.config.ts
├── index.html
├── src/
│   ├── main.ts
│   ├── App.vue
│   ├── styles/
│   │   ├── tokens.css          # Fluent Dark & Light variables
│   │   └── base.css            # Typography, Fluent controls, scrollbars
│   ├── i18n/
│   │   ├── index.ts
│   │   ├── en.ts
│   │   └── ru.ts
│   ├── types/
│   │   └── domain.ts           # Mirrors Rust DTOs 1:1
│   ├── api/
│   │   └── commands.ts         # Typed Tauri invoke wrappers
│   └── components/
│       ├── TitleBar.vue        # Custom frameless Win11 header + compact mode
│       ├── CompactPill.vue     # Collapsed floating pill mode
│       ├── NavTabs.vue         # Today / Calendar / All segmented pivot
│       ├── TodayView.vue       # Checklist + quick add
│       ├── CalendarView.vue    # Month grid + selected day task list
│       ├── AllTasksView.vue    # Manage all recurring & scheduled templates
│       ├── TaskRow.vue         # Single Fluent task row
│       ├── TaskEditorModal.vue # Create/Edit task with recurrence & time
│       ├── SettingsView.vue    # Language, theme, window mode, rollover, notifications
│       └── Icons.vue           # Crisp Fluent SVG icons
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/
    │   └── default.json        # Tauri v2 permissions
    ├── icons/                  # Generate valid placeholder app icons (.ico / .png)
    └── src/
        ├── main.rs             # Windows subsystem attribute (#![cfg_attr(..., windows_subsystem = "windows")])
        ├── lib.rs              # App builder, state, plugins, command registration
        ├── domain/
        │   ├── mod.rs
        │   ├── models.rs       # Task, RecurrenceRule, Settings, AppData, DTOs
        │   └── engine.rs       # Logical date, recurrence matcher, sorting, month dots + unit tests
        ├── storage.rs          # Atomic JSON load/save + backup + schema validation
        ├── scheduler.rs        # 20s background loop for reminders & day rollover
        ├── notifications.rs    # Windows 11 Toast dispatch & click handling
        ├── win_aumid.rs        # Start Menu .lnk AUMID setup for portable exe
        ├── win_dwm.rs          # Rounded corners, dark mode, Mica/Solid, work area positioning
        ├── tray.rs             # Localized system tray menu & events
        └── commands.rs         # Tauri IPC commands
```

## 3. Execution Plan (Build & Verify in Phases)

Work methodically through these phases. Do not skip tests or leave `TODO` stubs.

### Phase 1: Domain Engine & Atomic Storage (Rust + Unit Tests First)
1. Implement `domain/models.rs`, `domain/engine.rs`, and `storage.rs`.
2. Write comprehensive Rust unit tests (`cargo test`) covering:
   - `logical_date()` with `day_start_hour = 0` and `day_start_hour = 4` (before and after midnight, before and after 04:00).
   - `once` tasks: undated stays active until completed; dated shows on target date and as overdue when past; once completed on day D, stays checked on day D and disappears on day D+1.
   - `daily`, `weekly` (multi-weekday), `monthly` (day 31 clamped to Feb 28/29 and Apr 30), `yearly` (Feb 29 clamped to Feb 28 in non-leap years).
   - Reminder window matching (fires once within 15-minute window, respects `fired_reminders` deduplication, handles `reminder_time < day_start_hour`).
   - Atomic storage write/read roundtrip and recovery from corrupt primary file using `.bak`.
3. Run `cargo test` and ensure 100% pass before moving on.

### Phase 2: Windows 11 Shell, DWM, Tray & Notifications (Rust)
1. Configure `tauri.conf.json` (identifier `com.dayledge.app`, transparent window with `shadow: true`, `decorations: false` default, NSIS bundle target).
2. Implement `win_dwm.rs`:
   - `DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND`
   - `DWMWA_USE_IMMERSIVE_DARK_MODE`
   - Mica backdrop via `window-vibrancy` with clean solid fallback
   - System theme lookup (`AppsUseLightTheme`) + live `ThemeChanged` forwarding
   - Bottom-right work area positioning (`SPI_GETWORKAREA` + DPI scaling) + multi-monitor bounds validation
   - Live switching between `widget` mode (`decorations: false`, optional `skip_taskbar`) and `standard` mode (`decorations: true`, taskbar visible), plus `always_on_top` and `compact` pill resizing.
3. Implement `tray.rs`, `win_aumid.rs`, `notifications.rs`, `scheduler.rs`, and `commands.rs`.
4. Ensure single-instance plugin, autostart plugin, and global shortcut (`Ctrl+Alt+T`) are wired cleanly with graceful error handling (never crash if shortcut is already taken by another app).

### Phase 3: Fluent Design Frontend (Vue 3 + TypeScript)
1. Implement `tokens.css` and `base.css` matching `UI_DESIGN.md` with exact Fluent Dark & Light palettes and Solid/Mica variants.
2. Implement `src/i18n/` with complete, natural `en` and `ru` translations (including date formatting, weekday abbreviations, and human-readable recurrence labels like `"Every Mon, Wed"` / `"Пн, Ср"`).
3. Build all views (`TodayView`, `CalendarView`, `AllTasksView`, `TaskEditorModal`, `SettingsView`, `TitleBar`, `CompactPill`).
4. Ensure keyboard ergonomics: `Enter` quick-adds tasks, `Esc` closes modals/editors, `Tab` navigation works cleanly, checkboxes have `aria-checked`.
5. Subscribe to backend events (`state-updated`, `theme-changed`, `day-changed`) so UI updates immediately on day rollover, Windows theme switch, or tray actions.

### Phase 4: Verification & Hardening
Run and fix all errors/warnings from:
1. `cargo test` (in `src-tauri/`)
2. `cargo clippy --all-targets` (fix warnings, no `.unwrap()` on fallible I/O or user input)
3. `npm run typecheck` (`vue-tsc --noEmit`)
4. `npm run build`
5. `cargo check` / `cargo tauri build --no-bundle` (or full build if toolchain supports NSIS)

## 4. Hard Engineering Guardrails
- **Zero idle polling in frontend:** Never use `setInterval` in Vue to poll Rust. All timer logic lives in Rust's single 20-second `scheduler.rs` task and pushes events to Vue only when something changes.
- **No silent panics:** Handle missing files, locked shortcuts, failed Mica calls, or notification errors gracefully and log/surface non-fatal warnings.
- **No external network calls:** 100% offline. Do not load Google Fonts or external CDN assets.
- **Valid app icons:** Generate proper minimal geometric `.png` and `.ico` icon files in `src-tauri/icons/` so `cargo tauri build` succeeds out of the box.
- **Report at the end:** Summarize what was built, list exact build/run commands (`npm install`, `cargo tauri dev`, `cargo tauri build`), and note any platform/tooling checks performed.