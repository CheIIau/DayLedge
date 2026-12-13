<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="DayLedge icon" />

# DayLedge

**A lightweight offline daily task widget for Windows 11.**
**Лёгкий офлайн-виджет задач на день для Windows 11.**

[![CI](https://github.com/CheIIau/DayLedge/actions/workflows/ci.yml/badge.svg)](https://github.com/CheIIau/DayLedge/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/CheIIau/DayLedge)](https://github.com/CheIIau/DayLedge/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows%2011-0078D4)](#requirements)
[![License](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE)

[Русский](#русский) · [English](#english)

<img src="docs/screenshot.png" width="340" alt="DayLedge widget" />

</div>

---

## Русский

**DayLedge** — небольшой виджет для рабочего стола, который держит перед глазами только задачи на сегодня. Бэкенд написан на **Rust** и **Tauri v2**, интерфейс — на **Vue 3**, **TypeScript** и **Vite**. Всё работает локально, без аккаунта, облака и телеметрии.

### Возможности

- **Два режима окна:** компактный виджет в углу экрана и обычное окно Windows. Режим «поверх всех окон», сворачивание в пилюлю с прогрессом, быстрая расстановка по четырём углам рабочего стола.
- **Задачи:** разовые и повторяющиеся — ежедневно, по дням недели, по числу месяца, ежегодно и каждые N дней. Заметки, теги с иконками и цветами, приоритет, напоминания.
- **Быстрое выполнение:** клик по строке задачи отмечает её выполненной, `Ctrl+клик` выделяет несколько задач, а перетаскивание начинается только за шеститочечную ручку слева от чекбокса.
- **Экраны:** Сегодня, Завтра, Календарь с отметками дней и Все задачи с поиском, фильтром по тегу и архивом.
- **Уведомления Windows 11:** нативные toast-уведомления с кнопками «Выполнено» и «Отложить на 10 минут».
- **Массовые действия:** `Ctrl+клик` выделяет несколько задач; их можно выполнить, снять выполнение или удалить. Удаление и пропуск повторяющейся задачи можно отменить в течение 5 секунд.
- **Оформление:** тёмная, светлая и системная темы, Mica или сплошной фон, шесть акцентных цветов или свой цвет с автоматическим подбором контрастного текста.
- **Windows-интеграция:** иконка в трее, автозапуск, глобальный хоткей `Ctrl+Alt+T`, единственный экземпляр приложения, скрытие из панели задач в режиме виджета.
- **Локализация:** русский и английский интерфейс, включая меню трея и названия месяцев.
- **Данные:** только локально, в `%APPDATA%\DayLedge\data.json`. Запись атомарная, есть резервная копия предыдущей версии файла.

### Установка

1. Скачайте установщик со страницы [**Releases**](https://github.com/CheIIau/DayLedge/releases/latest): `DayLedge_0.2.0_x64-setup.exe`.
2. Запустите его. Права администратора не нужны — установка идёт в профиль пользователя.
3. Либо скачайте портативный `DayLedge.exe` и запускайте его без установки.

> Сборки не подписаны кодом, поэтому Windows SmartScreen может показать предупреждение при первом запуске. Это нормально для проекта, который собирается в открытом виде.

<a id="requirements"></a>

**Требования:** Windows 11 x64. WebView2 в Windows 11 уже установлен. Приложение не требует интернета.

### Горячие клавиши

| Действие | Клавиши |
| --- | --- |
| Показать / скрыть окно | `Ctrl+Alt+T` |
| Добавить задачу из поля быстрого ввода | `Enter` |
| Выделить несколько задач | `Ctrl+клик` |
| Контекстное меню задачи | `Shift+F10` |
| Закрыть меню, редактор или настройки | `Esc` |

### Стек

| Слой | Технологии |
| --- | --- |
| Интерфейс | Vue 3, TypeScript, Vite |
| Ядро | Rust 2021, Tauri v2 |
| Хранение | JSON, `serde_json`, `chrono` |
| Windows | Win32 / DWM, `window-vibrancy`, WinRT notifications |

Rust отвечает за модель данных, повторения, хранение, планировщик напоминаний и интеграцию с Windows. Vue-слой только отображает состояние и вызывает типизированные Tauri-команды — правила повторения не дублируются на фронтенде.

### Сборка из исходников

Нужны Node.js 20+, стабильный Rust, Visual Studio Build Tools с C++ и WebView2 (в Windows 11 уже есть).

```bash
npm install
npm run tauri dev      # запуск в режиме разработки
npm run tauri build    # release-сборка и NSIS-установщик
```

Готовые файлы:

```text
src-tauri/target/release/DayLedge.exe
src-tauri/target/release/bundle/nsis/DayLedge_0.2.0_x64-setup.exe
```

### Проверки

```bash
npm run typecheck
npm test

cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

В проекте 110 frontend-тестов и 73 Rust-теста.

### Структура

```text
src/                      Vue 3 UI, компоненты, composables, i18n
src-tauri/src/            Rust: домен, хранилище, планировщик, команды, Win32
src-tauri/icons/          Иконки приложения
docs/                     Скриншоты для README
SPEC.md                   Продуктовая и техническая спецификация
UI_DESIGN.md              Дизайн-система и правила интерфейса
```

### Лицензия

[GNU General Public License v3.0](LICENSE).

---

## English

**DayLedge** is a small desktop widget that keeps today's tasks in sight without getting in the way. The backend is written in **Rust** with **Tauri v2**; the UI uses **Vue 3**, **TypeScript** and **Vite**. Everything runs locally — no account, cloud or telemetry.

### Features

- **Two window modes:** a compact always-available widget and a regular Windows window. Always-on-top, collapse into a progress pill, and one-click placement in any screen corner.
- **Tasks:** one-off and recurring — daily, selected weekdays, monthly, yearly, and every N days. Notes, colored tags with icons, priority, and reminders.
- **Fast completion:** click a task row to complete it, `Ctrl+click` to select several tasks, and drag only by the six-dot handle to the left of the checkbox.
- **Views:** Today, Tomorrow, a month calendar with task dots, and All Tasks with search, tag filter and archive.
- **Windows 11 notifications:** native toasts with **Done** and **Snooze 10 min** actions.
- **Bulk actions:** `Ctrl+click` selects multiple tasks to complete, un-complete or delete. Deletions and skipped recurring occurrences can be undone for 5 seconds.
- **Appearance:** dark, light and system themes, Mica or solid backdrop, six accent presets or a custom color with automatic contrast for text.
- **Windows integration:** tray icon, launch at startup, global `Ctrl+Alt+T` hotkey, single-instance lock, and an optional taskbar-less widget mode.
- **Localization:** English and Russian UI, including the tray menu and month names.
- **Data:** stored locally at `%APPDATA%\DayLedge\data.json` with atomic writes and a backup of the previous file.

### Install

1. Download `DayLedge_0.2.0_x64-setup.exe` from [**Releases**](https://github.com/CheIIau/DayLedge/releases/latest).
2. Run the installer. No administrator rights are required — it installs per user.
3. Or download the portable `DayLedge.exe` and run it without installing.

> The builds are not code-signed, so Windows SmartScreen may show a warning on first launch. This is expected for a project built openly from source.

**Requirements:** Windows 11 x64. WebView2 ships with Windows 11, and the app works fully offline.

### Keyboard shortcuts

| Action | Keys |
| --- | --- |
| Show / hide the window | `Ctrl+Alt+T` |
| Add a task from quick input | `Enter` |
| Select multiple tasks | `Ctrl+click` |
| Task context menu | `Shift+F10` |
| Close menu, editor or settings | `Esc` |

### Tech stack

| Layer | Technologies |
| --- | --- |
| UI | Vue 3, TypeScript, Vite |
| Core | Rust 2021, Tauri v2 |
| Storage | JSON, `serde_json`, `chrono` |
| Windows | Win32 / DWM, `window-vibrancy`, WinRT notifications |

Rust owns the domain model, recurrence, storage, reminder scheduler and Windows integration. The Vue layer renders state and calls typed Tauri commands; recurrence rules are never reimplemented in JavaScript.

### Build from source

You need Node.js 20+, stable Rust, Visual Studio Build Tools with C++, and WebView2 (already present on Windows 11).

```bash
npm install
npm run tauri dev      # development
npm run tauri build    # release build + NSIS installer
```

Artifacts:

```text
src-tauri/target/release/DayLedge.exe
src-tauri/target/release/bundle/nsis/DayLedge_0.2.0_x64-setup.exe
```

### Checks

```bash
npm run typecheck
npm test

cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

The project has 110 frontend tests and 73 Rust tests.

### Project layout

```text
src/                      Vue 3 UI, components, composables, i18n
src-tauri/src/            Rust domain, storage, scheduler, commands, Win32
src-tauri/icons/          Application icons
docs/                     README screenshots
SPEC.md                   Product and technical specification
UI_DESIGN.md              Design system and UI rules
```

### License

[GNU General Public License v3.0](LICENSE).
