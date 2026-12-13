# DayLedge — Windows 11 Fluent UI Specification

## 1. Visual Philosophy
DayLedge must look and feel like a first-party Windows 11 Fluent Design app (comparable to Windows 11 Clock, Calculator, or Sticky Notes refreshed for Win11).
- **Primary focus:** **Fluent Dark** must look razor-sharp, layered, and calm — never pure `#000000` with harsh borders.
- **Secondary:** **Fluent Light** must automatically activate when Windows switches to Light mode (`AppsUseLightTheme == 1`) or when selected in Settings.
- **Typography:** Native Windows 11 system font stack:
  ```css
  font-family: "Segoe UI Variable Text", "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
  ```
  Use `font-variant-numeric: tabular-nums;` for times (`09:00`), counters (`2 / 5`), and calendar dates.

---

## 2. Native Windows 11 Window Chrome (DWM)

Implemented in Rust (`src-tauri/src/win_dwm.rs`):
1. **Rounded Corners:** Apply `DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND` (`2`) so even frameless (`decorations: false`) windows get authentic 8px OS-composited rounded corners and drop shadow.
2. **Immersive Dark Mode:** Set `DWMWA_USE_IMMERSIVE_DARK_MODE` (`20`) to match resolved theme (dark/light) so standard mode title bars and context menus match.
3. **Backdrop Material:**
   - When `backdrop == "mica"`: call `window-vibrancy::apply_mica(&window, Some(is_dark))` (Win11 22000+). Set HTML/body background to `transparent` with a subtle translucent tint layer so text contrast always passes WCAG AA.
   - Automatic fallback to solid Fluent surface (`#202020` / `#F3F3F3`) if `apply_mica` fails or if Windows Transparency Effects are disabled, or when user selects `Solid`.
4. **Live Theme Detection:**
   - Read `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme`.
   - Listen for theme changes (via Tauri window `ThemeChanged` event / `WM_SETTINGCHANGE`) and emit `theme-changed` immediately without restarting.

---

## 3. Design Tokens (CSS Custom Properties)

Define tokens under `:root[data-theme="dark"]` and `:root[data-theme="light"]`.

### 3.1 Fluent Dark (Primary)
| Token | Solid Mode | Mica Overlay Mode | Usage |
| :--- | :--- | :--- | :--- |
| `--bg-app` | `#202020` | `rgba(32, 32, 32, 0.72)` | Window base |
| `--bg-card` | `#2B2B2B` | `rgba(255, 255, 255, 0.051)` | Task rows, cards, inputs |
| `--bg-card-hover` | `#323232` | `rgba(255, 255, 255, 0.083)` | Hovered row/button |
| `--bg-card-active` | `#272727` | `rgba(255, 255, 255, 0.032)` | Pressed state |
| `--bg-elevated` | `#2C2C2C` | `#2C2C2C` | Popovers, modal drawer |
| `--border-subtle` | `rgba(255, 255, 255, 0.075)` | `rgba(255, 255, 255, 0.08)` | Card/input hairlines |
| `--border-strong` | `rgba(255, 255, 255, 0.14)` | `rgba(255, 255, 255, 0.16)` | Focused inputs, active pills |
| `--text-primary` | `#FFFFFF` | `#FFFFFF` | Task titles, headings |
| `--text-secondary` | `#CFCFCF` | `rgba(255, 255, 255, 0.76)` | Dates, metadata, badges |
| `--text-tertiary` | `#8A8A8A` | `rgba(255, 255, 255, 0.45)` | Completed tasks, placeholders |
| `--accent` | `#60CDFF` | `#60CDFF` | Checked checkbox, active tab, primary CTA |
| `--accent-hover` | `#74D4FF` | `#74D4FF` | Primary CTA hover |
| `--accent-text` | `#000000` | `#000000` | Text/checkmark on `--accent` |

The accent trio is overridden at runtime when the user picks a custom accent in Settings. `--accent-text` is chosen from the accent luminance so text and checkmarks stay readable; `--accent-hover` is derived by mixing the accent with white.
| `--danger` | `#FF99A4` | `#FF99A4` | Overdue badge, delete action |
| `--danger-bg` | `rgba(255, 153, 164, 0.14)` | `rgba(255, 153, 164, 0.14)` | Overdue pill fill |

### 3.2 Fluent Light
| Token | Solid Mode | Mica Overlay Mode | Usage |
| :--- | :--- | :--- | :--- |
| `--bg-app` | `#F3F3F3` | `rgba(243, 243, 243, 0.78)` | Window base |
| `--bg-card` | `#FBFBFB` | `rgba(255, 255, 255, 0.70)` | Task rows, cards |
| `--bg-card-hover` | `#F5F5F5` | `rgba(255, 255, 255, 0.90)` | Hovered row/button |
| `--bg-card-active` | `#EFEFEF` | `rgba(255, 255, 255, 0.50)` | Pressed state |
| `--bg-elevated` | `#FFFFFF` | `#FFFFFF` | Popovers, modal drawer |
| `--border-subtle` | `rgba(0, 0, 0, 0.06)` | `rgba(0, 0, 0, 0.07)` | Card hairlines |
| `--border-strong` | `rgba(0, 0, 0, 0.14)` | `rgba(0, 0, 0, 0.15)` | Focused inputs |
| `--text-primary` | `#1A1A1A` | `#1A1A1A` | Task titles, headings |
| `--text-secondary` | `#5C5C5C` | `rgba(0, 0, 0, 0.62)` | Metadata, badges |
| `--text-tertiary` | `#8F8F8F` | `rgba(0, 0, 0, 0.40)` | Completed tasks |
| `--accent` | `#0067C0` | `#0067C0` | Checked checkbox, active tab, primary CTA |
| `--accent-hover` | `#1975C5` | `#1975C5` | Primary CTA hover |
| `--accent-text` | `#FFFFFF` | `#FFFFFF` | Text/checkmark on `--accent` |
| `--danger` | `#C42B1C` | `#C42B1C` | Overdue badge, delete action |
| `--danger-bg` | `rgba(196, 43, 28, 0.10)` | `rgba(196, 43, 28, 0.10)` | Overdue pill fill |

---

## 4. Layout & Component Details

### 4.1 Geometry & Spacing
- Outer padding: `12px` horizontal, `10px` vertical.
- Corner radii: cards `6px`, buttons/inputs `4px`, pills `999px`, custom checkboxes `4px` (or `50%` circular Fluent style — prefer `5px` rounded square for checklist clarity).
- Compact, dense spacing so 6–8 tasks fit comfortably inside `336 × 460 px` without clutter.

### 4.2 Custom Title Bar (Widget Mode Only)
- Height: `34px`, full drag region (`data-tauri-drag-region`) on empty space and title.
- Left: Minimal app mark + `DayLedge` (or subtle progress pill `2/5`).
- Right: 4 crisp `28 × 26 px` icon buttons (Fluent 1px stroke SVG icons, `14px`):
  1. Pin (`Always on Top` active indicator with subtle accent tint)
  2. Collapse to compact pill
  3. Settings gear
  4. Close (hide to tray; red hover fill `#C42B1C` with white icon like native Win11)
- In `standard` window mode, hide this custom close/drag bar and place Pin + Settings cleanly in the top nav bar.

### 4.3 Navigation Strip
- Compact segmented control (Fluent Pivot / Pill bar):
  - `Today` / `Сегодня` (with badge count of remaining tasks)
  - `Tomorrow` / `Завтра` (upcoming tasks; completion checkboxes stay disabled until that day)
  - `Calendar` / `Календарь`
  - `All` / `Все`
- Active tab gets a `2px` Fluent accent bottom indicator pill (3px rounded) with smooth `150ms cubic-bezier(0.1, 0.9, 0.2, 1)` transition.

### 4.4 Task Row Anatomy
- Height: auto, min `40px`, padding `8px 10px`, gap `10px`, `1px solid var(--border-subtle)`, `border-radius: 6px`.
- Left: a `14px` drag gutter with a six-dot grip (2×3), then an `18 × 18 px` custom checkbox with a smooth checkmark draw animation (`140ms`). Only the grip starts drag-and-drop; the row itself is clickable.
- Clicking the row (title, metadata, notes or tag chip) toggles completion when the occurrence is actionable. `Ctrl+click` selects the row instead; edit/delete buttons and the grip never toggle it.
- Center:
  - Title (`13.5px`, weight `450`, line-height `1.3`). When completed: `text-decoration: line-through`, color `var(--text-tertiary)`.
  - Optional metadata row (`11.5px`, `var(--text-secondary)`): clock icon + `09:00`, recurrence icon + `Ежедн.` / `Пн, Ср`, or red `Просрочено` / `Overdue` pill.
- Right (visible on row hover/focus-within to keep the widget visually clean): subtle `Edit` and `Delete` icon buttons.
- Right-click opens a custom context menu (`Edit`, `Move to today/tomorrow` for one-off tasks, `Skip today` for recurring tasks, `Mark important/normal`, `Delete`); the native WebView2 menu is suppressed outside text inputs.
- Ctrl-click toggles multi-selection; selected rows get an accent outline and a compact bottom action bar offers bulk complete/undo-complete/delete with a count. Bulk completion is disabled where the occurrence cannot be completed (Tomorrow/future dates and All task templates).
- Active rows without a reminder show a six-dot grip and can be dragged by it to reorder. Completed, overdue, and reminder-timed rows keep their automatic order and show an empty drag gutter instead of a grip.
- One tag per task: a compact icon+name chip plus a subtle row tint from the tag's palette color. Important tasks show a small flag before the title and sort above normal tasks within their group.

### 4.5 Quick-Add Input
- Always accessible in Today view: Fluent text input with `1px` bottom accent border on focus (`border-bottom: 2px solid var(--accent)` — signature Windows 11 Fluent input detail!).
- Pressing `Enter` creates a quick one-off task for Today immediately.
- Right inside/next to input: `+` button to open the full task editor drawer (with recurrence, date picker, and reminder time).

### 4.6 Calendar View
- Compact 7-column grid fitting cleanly inside `336px` width.
- Month header with `<` `Месяц ГГГГ` `>` and `Today` jump button.
- Day cells: `32 × 30 px`, today circled with `--accent` outline, selected day filled with `--accent`, days with scheduled tasks show a small `4px` dot underneath the date number.
- Below the grid: scrollable list of tasks for the selected date + quick "+ Add task for selected date" action.
- All Tasks view: search by title/notes, filter chips for all/active/archived templates, and a tag filter.
- Settings includes a compact tag manager: name, icon, palette color, add/delete.
- Settings is split into General / Window / Tags / System tabs. General holds language, theme, accent presets + custom color picker, material and notifications. Window holds mode, always-on-top, taskbar visibility, day rollover and four one-click corner placement presets. Tags holds the tag manager. System holds autostart, data folder and warnings.
- Deleting a task shows a bottom-center toast with an `Undo` action for five seconds before the delete is committed. Skipping a recurring task shows the same toast pattern.

### 4.7 Scrollbars & Motion
- Thin Fluent overlay scrollbars (`6px` wide, rounded thumb, transparent track).
- Respect `prefers-reduced-motion`.
- No continuous CSS animations in idle state (zero GPU/CPU wakeups).