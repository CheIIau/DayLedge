use crate::date_mask::{DateMask, DateSegment};
use crate::domain::models::{
    AppData, Backdrop, DateFormat, DayView, FirstDayOfWeek, Language, PillClickAction, PillContent,
    PillSize, Priority, RecurrenceRule, Settings, SortMode, Tag, Task, TaskInput, TaskView,
    ThemePreset, ThemeSetting, TimeFormat, WindowAnchor, WindowBounds, WindowMode,
};
use crate::i18n::{
    Lang, calendar_add_label_with, date_invalid_message, format_completion_percent,
    format_long_date_with, format_month_year, format_progress, format_streak_days,
    format_time_with, heatmap_day_tooltip, progress_tooltip, recurrence_label_with,
    remaining_tooltip, remind_before_label, reminder_at_label_with, repeat_interval_label,
    selection_count, strings, tag_color_label, tag_delete_confirmation, tag_icon_label,
    update_available_message, weekday_order, weekday_short,
};
use crate::store::{SharedStore, Store};
use crate::theme::Palette;
use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, DragMoveEvent, ElementId, Empty, Entity,
    FocusHandle, Focusable as _, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, Render, Role, ScrollHandle,
    StatefulInteractiveElement as _, Styled, Toggled, WeakEntity, Window, WindowAppearance,
    WindowControlArea, deferred, div, linear_color_stop, linear_gradient, point, px, relative, rgb,
    rgba, size,
};
use gpui_base::TimeField as BaseTimeField;
use gpui_component::{
    ElementExt as _, FocusTrapElement, Icon, IndexPath, Sizable as _, Size,
    button::{Button, ButtonVariants as _},
    calendar::{Calendar, CalendarEvent, CalendarState, Date as CalendarDate},
    color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState},
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    popover::Popover,
    scroll::{ScrollableElement as _, Scrollbar, ScrollbarMode},
    searchable_list::{SearchableListItem, SearchableVec},
    select::{Select, SelectEvent, SelectState},
    theme::{Theme, ThemeMode},
    time_field::{HourCycle, TimeFieldEvent, TimeFieldState, TimePrecision},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

/// Compact pill height in logical pixels (width comes from `PillSize`).
pub const COMPACT_HEIGHT: u32 = 32;
const COMPACT_MARGIN: i32 = 12;
const EXPANDED_MARGIN: i32 = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MainView {
    Today,
    Tomorrow,
    Calendar,
    All,
    Statistics,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    General,
    Window,
    Tags,
    System,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GeneralSection {
    Appearance,
    Tasks,
    Reminders,
}

struct TagDraft {
    tag_id: Option<Uuid>,
    name: Entity<InputState>,
    icon: String,
    color: String,
    confirm_delete: bool,
    _subscription: gpui::Subscription,
}

const TAG_ICON_KEYS: [&str; 12] = [
    "home",
    "heart",
    "briefcase",
    "tag",
    "star",
    "book",
    "cart",
    "dumbbell",
    "plane",
    "code",
    "music",
    "coffee",
];
const TAG_COLOR_KEYS: [&str; 8] = [
    "blue", "green", "amber", "rose", "violet", "teal", "orange", "gray",
];

fn tag_icon(name: &str) -> IconName {
    match name {
        "home" => IconName::House,
        "heart" => IconName::Heart,
        "briefcase" => IconName::Briefcase,
        "star" => IconName::Star,
        "book" => IconName::BookOpen,
        "cart" => IconName::ShoppingCart,
        "dumbbell" => IconName::Dumbbell,
        "plane" => IconName::Plane,
        "code" => IconName::Code,
        "music" => IconName::Music,
        "coffee" => IconName::Coffee,
        _ => IconName::Tag,
    }
}

struct DragGhost {
    title: String,
    palette: Palette,
}

#[derive(Clone)]
struct TagFilterChoice {
    value: String,
    title: String,
}

impl SearchableListItem for TagFilterChoice {
    type Value = String;

    fn title(&self) -> gpui::SharedString {
        self.title.clone().into()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

impl Render for DragGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        div()
            .id("drag-ghost")
            .flex()
            .items_center()
            .gap_2()
            .max_w(px(240.))
            .px_2()
            .py(px(7.))
            .rounded(px(6.))
            .border_1()
            .border_color(p.accent)
            .bg(p.elevated)
            .shadow_lg()
            .child(
                Icon::new(IconName::GripVertical)
                    .size(px(12.))
                    .text_color(p.accent),
            )
            .child(
                div()
                    .min_w_0()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text_primary)
                    .text_ellipsis()
                    .child(self.title.clone()),
            )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TagFilter {
    All,
    None,
    Tag(Uuid),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AllStatusFilter {
    All,
    Active,
    Archived,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CalendarMarker {
    Upcoming,
    Pending,
    Done,
}

struct ContextMenuState {
    task: Task,
    x: f32,
    y: f32,
    selected: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ContextMenuAction {
    Edit,
    Duplicate,
    TogglePin,
    MoveToday,
    MoveTomorrow,
    Postpone,
    Skip,
    RemoveRecurrence,
    Priority,
    Delete,
}

struct PendingDelete {
    task: Task,
    token: u64,
}

struct SkipToast {
    task: Task,
    date: NaiveDate,
    token: u64,
}

enum PlatformAction {
    Menu(String),
    NewTask,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum UpdateUiState {
    Checking,
    UpToDate,
    Available { version: String, url: String },
    Failed,
}

const NO_HOTKEY: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RecurrenceKind {
    Once,
    Daily,
    Weekly,
    Monthly,
    Yearly,
    EveryN,
}

impl RecurrenceKind {
    fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (RecurrenceKind::Once, Lang::En) => "Once",
            (RecurrenceKind::Once, Lang::Ru) => "Один раз",
            (RecurrenceKind::Daily, Lang::En) => "Daily",
            (RecurrenceKind::Daily, Lang::Ru) => "Ежедневно",
            (RecurrenceKind::Weekly, Lang::En) => "Weekly",
            (RecurrenceKind::Weekly, Lang::Ru) => "Еженедельно",
            (RecurrenceKind::Monthly, Lang::En) => "Monthly",
            (RecurrenceKind::Monthly, Lang::Ru) => "Ежемесячно",
            (RecurrenceKind::Yearly, Lang::En) => "Yearly",
            (RecurrenceKind::Yearly, Lang::Ru) => "Ежегодно",
            (RecurrenceKind::EveryN, Lang::En) => "Every N",
            (RecurrenceKind::EveryN, Lang::Ru) => "Каждые N",
        }
    }
}

struct PostponeState {
    task: Task,
    occurrence_date: Option<NaiveDate>,
    date: DateMask,
    focus: FocusHandle,
    calendar: Entity<CalendarState>,
    date_picker_open: bool,
    error: Option<String>,
    _subscription: gpui::Subscription,
}

struct EditorState {
    lang: Lang,
    task_id: Option<Uuid>,
    date_format: DateFormat,
    title: Entity<InputState>,
    notes: Entity<TextareaState>,
    recurrence: RecurrenceKind,
    once_date: DateMask,
    once_date_focus: FocusHandle,
    once_calendar: Entity<CalendarState>,
    weekdays: Vec<u8>,
    monthly_day: Entity<InputState>,
    yearly_month: Entity<InputState>,
    yearly_day: Entity<InputState>,
    interval_days: Entity<InputState>,
    reminder: bool,
    reminder_time: Entity<TimeFieldState>,
    tag_id: Option<Uuid>,
    priority: Priority,
    start_date: NaiveDate,
    logical_today: NaiveDate,
    quick_source: Option<MainView>,
    date_picker_open: bool,
    time_picker_open: bool,
    time_hour_scroll: ScrollHandle,
    time_minute_scroll: ScrollHandle,
    scroll: ScrollHandle,
    error: Option<String>,
    _subscriptions: Vec<gpui::Subscription>,
}

impl EditorState {
    #[allow(clippy::too_many_arguments)]
    fn new(
        window: &mut Window,
        cx: &mut Context<DayLedgeApp>,
        task: Option<&Task>,
        base_date: NaiveDate,
        logical_today: NaiveDate,
        lang: Lang,
        date_format: DateFormat,
        time_format: TimeFormat,
        initial_title: Option<&str>,
    ) -> Self {
        let recurrence = match task.map(|task| &task.recurrence) {
            Some(RecurrenceRule::Once { .. }) | None => RecurrenceKind::Once,
            Some(RecurrenceRule::Daily) => RecurrenceKind::Daily,
            Some(RecurrenceRule::Weekly { .. }) => RecurrenceKind::Weekly,
            Some(RecurrenceRule::Monthly { .. }) => RecurrenceKind::Monthly,
            Some(RecurrenceRule::Yearly { .. }) => RecurrenceKind::Yearly,
            Some(RecurrenceRule::EveryNDays { .. }) => RecurrenceKind::EveryN,
        };

        let seed_date = task.map(|task| task.start_date).unwrap_or(base_date);
        let once_default = match task.map(|task| &task.recurrence) {
            Some(RecurrenceRule::Once { date }) => *date,
            _ => Some(base_date),
        };
        let weekdays = match task.map(|task| &task.recurrence) {
            Some(RecurrenceRule::Weekly { weekdays }) if !weekdays.is_empty() => weekdays.clone(),
            _ => vec![seed_date.weekday().number_from_monday() as u8],
        };
        let monthly_default = match task.map(|task| &task.recurrence) {
            Some(RecurrenceRule::Monthly { day }) => *day,
            _ => seed_date.day(),
        };
        let (yearly_month_default, yearly_day_default) = match task.map(|task| &task.recurrence) {
            Some(RecurrenceRule::Yearly { month, day }) => (*month, *day),
            _ => (seed_date.month(), seed_date.day()),
        };
        let interval_default = match task.map(|task| &task.recurrence) {
            Some(RecurrenceRule::EveryNDays { days }) => *days,
            _ => 14,
        };
        let reminder_default_time = task
            .and_then(|task| task.reminder_time)
            .unwrap_or_else(|| NaiveTime::from_hms_opt(9, 0, 0).expect("valid default time"));

        let title = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(strings(lang).title_placeholder)
                .default_value(
                    task.map(|task| task.title.clone())
                        .or_else(|| initial_title.map(str::to_owned))
                        .unwrap_or_default(),
                )
        });
        let notes = cx.new(|cx| {
            TextareaState::new(window, cx)
                .indent_with_tab(false)
                .placeholder(strings(lang).notes_placeholder)
                .default_value(task.map(|task| task.notes.clone()).unwrap_or_default())
        });
        let once_date =
            DateMask::from_date_with_order(once_default, date_mask_order(lang, date_format));
        let once_date_focus = cx.focus_handle();
        let once_calendar = cx.new(|cx| {
            let mut state = CalendarState::new(window, cx);
            state.set_date(
                CalendarDate::Single(once_default.and_then(to_jiff_date)),
                window,
                cx,
            );
            state
        });
        let monthly_day = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("1-31")
                .default_value(monthly_default.to_string())
        });
        let yearly_month = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("1-12")
                .default_value(yearly_month_default.to_string())
        });
        let yearly_day = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("1-31")
                .default_value(yearly_day_default.to_string())
        });
        let interval_days = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("1-3650")
                .default_value(interval_default.to_string())
        });
        let reminder_time = cx.new(|cx| {
            let hour_cycle = if time_format == TimeFormat::H12 {
                HourCycle::H12
            } else {
                HourCycle::H23
            };
            let mut state = TimeFieldState::new(window, cx)
                .precision(TimePrecision::Minute)
                .hour_cycle(hour_cycle);
            if let Some(time) = to_jiff_time(reminder_default_time) {
                state.set_time(time, window, cx);
            }
            state
        });

        let mut subscriptions = Vec::new();
        for input in [
            &title,
            &monthly_day,
            &yearly_month,
            &yearly_day,
            &interval_days,
        ] {
            subscriptions.push(cx.subscribe_in(
                input,
                window,
                |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        if let Some(editor) = this.editor.as_mut() {
                            editor.error = None;
                        }
                        cx.notify();
                    }
                    InputEvent::PressEnter {
                        secondary: false,
                        shift: false,
                    } => {
                        cx.defer_in(window, |this, window, cx| this.save_editor(window, cx));
                    }
                    _ => {}
                },
            ));
        }
        subscriptions.push(cx.subscribe_in(
            &notes,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    if let Some(editor) = this.editor.as_mut() {
                        editor.error = None;
                    }
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &once_calendar,
            window,
            |this, _, event: &CalendarEvent, _, cx| {
                let CalendarEvent::Selected(date) = event;
                if let Some(date) = date.start().and_then(from_jiff_date) {
                    if let Some(editor) = this.editor.as_mut() {
                        editor.error = None;
                        editor.once_date.set_date(Some(date));
                        editor.date_picker_open = false;
                    }
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &reminder_time,
            window,
            |this, _, event: &TimeFieldEvent, _, cx| {
                let TimeFieldEvent::Change(time) = event;
                if let Some(editor) = this.editor.as_mut() {
                    editor.error = None;
                    scroll_time_column(&editor.time_hour_scroll, time.hour() as usize, 24);
                    scroll_time_column(&editor.time_minute_scroll, time.minute() as usize, 60);
                }
                cx.notify();
            },
        ));

        Self {
            lang,
            task_id: task.map(|task| task.id),
            date_format,
            title,
            notes,
            recurrence,
            once_date,
            once_date_focus,
            once_calendar,
            weekdays,
            monthly_day,
            yearly_month,
            yearly_day,
            interval_days,
            reminder: task.and_then(|task| task.reminder_time).is_some(),
            reminder_time,
            tag_id: task.and_then(|task| task.tag_id),
            priority: task.map(|task| task.priority).unwrap_or(Priority::Normal),
            start_date: task.map(|task| task.start_date).unwrap_or(base_date),
            logical_today,
            quick_source: None,
            date_picker_open: false,
            time_picker_open: false,
            time_hour_scroll: ScrollHandle::new(),
            time_minute_scroll: ScrollHandle::new(),
            scroll: ScrollHandle::new(),
            error: None,
            _subscriptions: subscriptions,
        }
    }

    fn build_input(&self, cx: &App) -> Result<TaskInput, String> {
        let s = strings(self.lang);
        let title = self.title.read(cx).value().trim().to_string();
        if title.is_empty() {
            return Err(s.title_required.to_string());
        }

        let once_date = if self.recurrence == RecurrenceKind::Once {
            if self.once_date.is_empty() {
                None
            } else {
                Some(
                    self.once_date
                        .date()
                        .ok_or_else(|| date_invalid_message(self.lang, self.date_format))?,
                )
            }
        } else {
            None
        };

        let recurrence = match self.recurrence {
            RecurrenceKind::Once => RecurrenceRule::Once { date: once_date },
            RecurrenceKind::Daily => RecurrenceRule::Daily,
            RecurrenceKind::Weekly => {
                if self.weekdays.is_empty() {
                    return Err(s.weekdays_required.to_string());
                }
                RecurrenceRule::Weekly {
                    weekdays: self.weekdays.clone(),
                }
            }
            RecurrenceKind::Monthly => {
                let day = parse_u32(&self.monthly_day.read(cx).value(), 1, 31)
                    .map_err(|_| s.day_invalid.to_string())?;
                RecurrenceRule::Monthly { day }
            }
            RecurrenceKind::Yearly => {
                let month = parse_u32(&self.yearly_month.read(cx).value(), 1, 12)
                    .map_err(|_| s.month_invalid.to_string())?;
                let day = parse_u32(&self.yearly_day.read(cx).value(), 1, 31)
                    .map_err(|_| s.day_invalid.to_string())?;
                RecurrenceRule::Yearly { month, day }
            }
            RecurrenceKind::EveryN => {
                let days = parse_u32(&self.interval_days.read(cx).value(), 1, 3650)
                    .map_err(|_| s.interval_invalid.to_string())?;
                RecurrenceRule::EveryNDays { days }
            }
        };
        recurrence.validate()?;

        let reminder_time = if self.reminder {
            let time = self.reminder_time.read(cx).time();
            Some(
                NaiveTime::from_hms_opt(time.hour() as u32, time.minute() as u32, 0)
                    .ok_or_else(|| s.time_invalid.to_string())?,
            )
        } else {
            None
        };

        let start_date = match recurrence {
            RecurrenceRule::Once { date: Some(date) } => Some(self.start_date.min(date)),
            RecurrenceRule::Once { date: None } => Some(if self.task_id.is_some() {
                self.start_date.min(self.logical_today)
            } else {
                self.logical_today
            }),
            _ => Some(self.start_date),
        };

        Ok(TaskInput {
            title,
            notes: self.notes.read(cx).value().trim().to_string(),
            recurrence,
            start_date,
            reminder_time,
            tag_id: self.tag_id,
            priority: self.priority,
        })
    }
}

fn sync_component_theme(cx: &mut App, p: Palette) {
    Theme::update(cx, |theme| {
        theme.focus_ring = false;
        theme.ring = p.accent;
        theme.foreground = p.text_primary;
        theme.muted_foreground = p.text_tertiary;
        theme.border = p.border_strong;
        theme.input = p.border_strong;
        theme.popover = p.elevated;
        theme.popover_foreground = p.text_primary;
        theme.accent = p.accent.opacity(0.16);
        theme.accent_foreground = p.text_primary;
        theme.primary = p.accent;
        theme.primary_hover = p.accent_hover;
        theme.primary_active = p.accent;
        theme.primary_foreground = p.accent_text;
        theme.secondary = p.card;
        theme.secondary_hover = p.card_hover;
        theme.secondary_active = p.card_active;
        theme.secondary_foreground = p.text_primary;
        theme.colors.list = p.elevated;
        theme.colors.list_hover = p.card_hover;
        theme.colors.list_even = p.elevated;
        theme.colors.list_head = p.elevated;
        theme.scrollbar_thumb = p.scrollbar_thumb;
        theme.scrollbar_thumb_hover = p.scrollbar_thumb;
    });
}

fn register_global_hotkey(
    shortcut: &str,
) -> Result<
    (
        global_hotkey::GlobalHotKeyManager,
        global_hotkey::hotkey::HotKey,
    ),
    String,
> {
    let hotkey = crate::tray::parse_hotkey(shortcut)
        .ok_or_else(|| "invalid global shortcut setting".to_string())?;
    let manager = global_hotkey::GlobalHotKeyManager::new()
        .map_err(|error| format!("global shortcuts unavailable: {error}"))?;
    manager
        .register(hotkey)
        .map_err(|error| format!("could not register global shortcut: {error}"))?;
    Ok((manager, hotkey))
}

pub struct DayLedgeApp {
    store: SharedStore,
    last_store_revision: u64,
    last_known_today: NaiveDate,
    view: MainView,
    calendar_date: NaiveDate,
    calendar_month: NaiveDate,
    lang: Lang,
    dark: bool,
    pinned: bool,
    compact: bool,
    expanded_size: (f32, f32),
    bounds_save_generation: u64,
    bounds_save_task: Option<gpui::Task<()>>,
    hwnd: Option<isize>,
    tray: Option<crate::tray::TrayController>,
    tray_active: bool,
    hotkey_manager: Option<global_hotkey::GlobalHotKeyManager>,
    hotkey_id: Arc<AtomicU32>,
    _instance: crate::instance::SingleInstance,
    shortcut_input: Entity<InputState>,
    accent_picker: Entity<ColorPickerState>,
    system_accent: Option<String>,
    pending_accent: Option<String>,
    accent_save_generation: u64,
    day_start_select: Entity<SelectState<SearchableVec<String>>>,
    quiet_start_select: Entity<SelectState<SearchableVec<String>>>,
    quiet_end_select: Entity<SelectState<SearchableVec<String>>>,
    all_tag_select: Entity<SelectState<SearchableVec<TagFilterChoice>>>,
    task_scroll: ScrollHandle,
    drag_source: Option<Uuid>,
    drag_hover: Option<Uuid>,
    drag_insert_before: bool,
    drag_autoscroll: f32,
    drag_rows: HashMap<Uuid, (f32, f32)>,
    drag_pointer_y: f32,
    settings_open: bool,
    settings_tab: SettingsTab,
    settings_section: GeneralSection,
    tag_draft: Option<TagDraft>,
    editor: Option<EditorState>,
    quick_today: Entity<InputState>,
    quick_tomorrow: Entity<InputState>,
    all_search: Entity<InputState>,
    all_status: AllStatusFilter,
    all_important_only: bool,
    all_tag: TagFilter,
    selection: Vec<Uuid>,
    context_menu: Option<ContextMenuState>,
    postpone: Option<PostponeState>,
    pending_new_task: bool,
    update_state: Option<UpdateUiState>,
    update_dismissed: bool,
    pending_deletes: Vec<PendingDelete>,
    skip_toasts: Vec<SkipToast>,
    hidden: HashSet<Uuid>,
    toast_token: u64,
    error: Option<String>,
    overlay_focus: FocusHandle,
    previous_focus: Option<FocusHandle>,
}

impl DayLedgeApp {
    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock()
    }

    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        mut store: Store,
        instance: crate::instance::SingleInstance,
        launched_from_autostart: bool,
    ) -> Self {
        let lang = Lang::from(store.data.settings.language);
        let today = store.today;
        let calendar_month = first_of_month(today);
        let pinned = store.data.settings.always_on_top;
        let autostart = store.data.settings.autostart;
        let mode = store.data.settings.window_mode;
        let pill_width = store.data.settings.pill_size.width();
        let compact = store.data.settings.window_bounds.compact && mode == WindowMode::Widget;
        let expanded_size = (
            store.data.settings.window_bounds.width.max(290) as f32,
            store.data.settings.window_bounds.height.max(300) as f32,
        );
        let saved_position = (
            store.data.settings.window_bounds.x,
            store.data.settings.window_bounds.y,
        );
        let hwnd = crate::win32::window_hwnd(window);
        if let Some(hwnd) = hwnd {
            crate::win32::set_compact_width(pill_width);
            crate::win32::install_grab_cursor(hwnd);
            crate::win32::install_caption_resize_guard(hwnd);
            crate::win32::set_compact_mode(compact);
        }
        let instance_event = instance.event_handle();
        let tray = match crate::tray::TrayController::setup(lang, pinned, autostart, mode) {
            Ok(tray) => Some(tray),
            Err(error) => {
                store.warnings.push(error);
                None
            }
        };
        let tray_active = tray.is_some();
        if let Some(hwnd) = hwnd {
            if mode == WindowMode::Standard {
                crate::win32::show_in_taskbar_hwnd(hwnd);
            } else if tray_active {
                crate::win32::hide_from_taskbar_hwnd(hwnd);
            }
            crate::win32::ensure_round_corners_hwnd(hwnd);
        }
        let (hotkey_manager, hotkey_id) =
            match register_global_hotkey(&store.data.settings.global_shortcut) {
                Ok((manager, hotkey)) => (Some(manager), Arc::new(AtomicU32::new(hotkey.id()))),
                Err(error) => {
                    store.warnings.push(error);
                    (None, Arc::new(AtomicU32::new(NO_HOTKEY)))
                }
            };
        let quick_today =
            cx.new(|cx| InputState::new(window, cx).placeholder(strings(lang).quick_today));
        cx.subscribe_in(
            &quick_today,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.quick_add(false, window, cx),
                _ => {}
            },
        )
        .detach();
        let quick_tomorrow =
            cx.new(|cx| InputState::new(window, cx).placeholder(strings(lang).quick_tomorrow));
        cx.subscribe_in(
            &quick_tomorrow,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.quick_add(true, window, cx),
                _ => {}
            },
        )
        .detach();

        let all_search =
            cx.new(|cx| InputState::new(window, cx).placeholder(strings(lang).all_search));
        cx.subscribe_in(&all_search, window, |_this, _, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();

        let shortcut_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(store.data.settings.global_shortcut.clone())
                .placeholder(strings(lang).shortcut_hint)
        });
        cx.subscribe_in(
            &shortcut_input,
            window,
            |this, _, event, _, cx| match event {
                InputEvent::Change => {
                    this.error = None;
                    cx.notify();
                }
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.apply_shortcut(cx),
                _ => {}
            },
        )
        .detach();

        let day_items: Vec<String> = (0..=6).map(|hour| format!("{hour:02}:00")).collect();
        let day_start_hour = store.data.settings.day_start_hour.min(6) as usize;
        let day_start_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(day_items),
                Some(IndexPath::new(day_start_hour)),
                window,
                cx,
            )
        });
        cx.subscribe_in(
            &day_start_select,
            window,
            |this, _, event: &SelectEvent<SearchableVec<String>>, window, cx| match event {
                SelectEvent::Confirm(Some(value)) => {
                    if let Ok(hour) = value.chars().take(2).collect::<String>().parse::<u8>() {
                        this.set_day_start_hour(hour, cx);
                    }
                    this.sync_day_start_select(window, cx);
                }
                SelectEvent::Confirm(None) => this.sync_day_start_select(window, cx),
            },
        )
        .detach();

        let quiet_items: Vec<String> = (0..24).map(|hour| format!("{hour:02}:00")).collect();
        let quiet_start_hour = store.data.settings.quiet_hours_start.min(23) as usize;
        let quiet_start_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(quiet_items.clone()),
                Some(IndexPath::new(quiet_start_hour)),
                window,
                cx,
            )
        });
        cx.subscribe_in(
            &quiet_start_select,
            window,
            |this, _, event: &SelectEvent<SearchableVec<String>>, window, cx| match event {
                SelectEvent::Confirm(Some(value)) => {
                    if let Ok(hour) = value.chars().take(2).collect::<String>().parse::<u8>() {
                        this.update_settings(cx, |settings| settings.quiet_hours_start = hour);
                    }
                    this.sync_quiet_hour_selects(window, cx);
                }
                SelectEvent::Confirm(None) => this.sync_quiet_hour_selects(window, cx),
            },
        )
        .detach();
        let quiet_end_hour = store.data.settings.quiet_hours_end.min(23) as usize;
        let quiet_end_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(quiet_items),
                Some(IndexPath::new(quiet_end_hour)),
                window,
                cx,
            )
        });
        cx.subscribe_in(
            &quiet_end_select,
            window,
            |this, _, event: &SelectEvent<SearchableVec<String>>, window, cx| match event {
                SelectEvent::Confirm(Some(value)) => {
                    if let Ok(hour) = value.chars().take(2).collect::<String>().parse::<u8>() {
                        this.update_settings(cx, |settings| settings.quiet_hours_end = hour);
                    }
                    this.sync_quiet_hour_selects(window, cx);
                }
                SelectEvent::Confirm(None) => this.sync_quiet_hour_selects(window, cx),
            },
        )
        .detach();

        let tag_filter_items = tag_filter_choices(strings(lang), &store.data.tags);
        let all_tag_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(tag_filter_items),
                Some(IndexPath::new(0)),
                window,
                cx,
            )
        });
        cx.subscribe_in(
            &all_tag_select,
            window,
            |this, _, event: &SelectEvent<SearchableVec<TagFilterChoice>>, _, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.all_tag = parse_tag_filter(value);
                    cx.notify();
                }
            },
        )
        .detach();

        let dark = resolve_dark(store.data.settings.theme, window);
        gpui_component::set_locale(if lang.is_ru() { "ru" } else { "en" });
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
        Theme::set_scrollbar_mode(ScrollbarMode::Always, cx);
        sync_component_theme(cx, Palette::from_settings(dark, &store.data.settings));
        crate::win32::set_dark_mode(window, dark);

        let accent_picker_color = hex_color(&effective_accent_hex(
            dark,
            &store.data.settings.accent_color,
        ));
        let accent_picker =
            cx.new(|cx| ColorPickerState::new(window, cx).default_value(accent_picker_color));
        cx.subscribe_in(
            &accent_picker,
            window,
            |this, _, event: &ColorPickerEvent, window, cx| {
                if let ColorPickerEvent::Change(Some(color)) = event {
                    this.apply_picker_accent(*color, window, cx);
                }
            },
        )
        .detach();

        let weak = cx.entity().downgrade();
        window
            .observe_window_appearance(move |window, cx| {
                let _ = weak.update(cx, |this, cx| this.on_appearance_changed(window, cx));
            })
            .detach();
        cx.observe_window_activation(window, |this, _window, cx| {
            this.refresh_system_accent();
            if this.settings_open {
                cx.notify();
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                if this
                    .update(cx, |this, cx| {
                        let previous_today = this.store().today;
                        if this.store().refresh_today() {
                            this.sync_after_rollover(previous_today);
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        cx.observe_window_bounds(window, |this, window, cx| {
            if crate::win32::is_window_iconic(window)
                || crate::win32::is_window_zoomed(window)
                || !crate::win32::is_window_visible(window)
                || this.compact
            {
                return;
            }
            let (width, height) = if let Some(size) = logical_client_size(window) {
                size
            } else {
                let bounds = window.bounds();
                (bounds.size.width.into(), bounds.size.height.into())
            };
            if width < 290. || height < 300. {
                window.resize(size(px(290.), px(300.)));
                return;
            }
            this.expanded_size = (width, height);
            let Some((x, y, width, height)) = crate::win32::window_geometry(window) else {
                return;
            };
            let generation = this.bounds_save_generation.wrapping_add(1);
            this.bounds_save_generation = generation;
            this.bounds_save_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(400))
                    .await;
                let _ = this.update(cx, |this, _cx| {
                    if this.bounds_save_generation != generation || this.store().read_only {
                        return;
                    }
                    let _ = this.store().set_window_geometry(x, y, width, height);
                    this.expanded_size = (width as f32, height as f32);
                });
            }));
        })
        .detach();

        let platform_queue: Arc<Mutex<Vec<PlatformAction>>> = Arc::new(Mutex::new(Vec::new()));
        let exit_requested = Arc::new(AtomicBool::new(false));
        if let Some(hwnd) = hwnd {
            let queue = platform_queue.clone();
            let exit = exit_requested.clone();
            let hotkey_id = hotkey_id.clone();
            std::thread::spawn(move || {
                loop {
                    if crate::instance::wait_event(instance_event, 30) {
                        crate::win32::focus_visible_hwnd(hwnd);
                    }
                    while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                        match event.id.0.as_str() {
                            "toggle_window" => crate::win32::toggle_visible_hwnd(hwnd),
                            "toggle_always_on_top"
                            | "toggle_autostart"
                            | "mode_widget"
                            | "mode_window" => {
                                if let Ok(mut queue) = queue.lock() {
                                    queue.push(PlatformAction::Menu(event.id.0.clone()));
                                }
                            }
                            "exit" => {
                                exit.store(true, Ordering::SeqCst);
                                crate::win32::close_hwnd(hwnd);
                            }
                            _ => {}
                        }
                    }
                    while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
                        match event {
                            tray_icon::TrayIconEvent::Click {
                                button: tray_icon::MouseButton::Left,
                                button_state: tray_icon::MouseButtonState::Up,
                                ..
                            } => crate::win32::toggle_visible_hwnd(hwnd),
                            tray_icon::TrayIconEvent::Click {
                                button: tray_icon::MouseButton::Middle,
                                button_state: tray_icon::MouseButtonState::Up,
                                ..
                            } => {
                                crate::win32::focus_visible_hwnd(hwnd);
                                if let Ok(mut queue) = queue.lock() {
                                    queue.push(PlatformAction::NewTask);
                                }
                            }
                            _ => {}
                        }
                    }
                    while let Ok(event) = global_hotkey::GlobalHotKeyEvent::receiver().try_recv() {
                        if event.state() == global_hotkey::HotKeyState::Pressed
                            && event.id() == hotkey_id.load(Ordering::SeqCst)
                        {
                            crate::win32::toggle_visible_hwnd(hwnd);
                        }
                    }
                }
            });
        }

        let queue = platform_queue.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let actions = match queue.lock() {
                    Ok(mut queue) => std::mem::take(&mut *queue),
                    Err(_) => Vec::new(),
                };
                if this
                    .update_in(cx, |this, window, cx| {
                        let mut dirty = false;
                        for action in actions {
                            this.handle_platform_action(action, window, cx);
                            dirty = true;
                        }
                        let revision = this.store.revision();
                        if revision != this.last_store_revision {
                            this.last_store_revision = revision;
                            let current_today = this.store().today;
                            if this.last_known_today != current_today {
                                let previous = this.last_known_today;
                                this.last_known_today = current_today;
                                this.sync_after_rollover(previous);
                            }
                            dirty = true;
                        }
                        if this.drag_source.is_some() && this.drag_autoscroll != 0.0 {
                            let offset = this.task_scroll.offset();
                            let max_y = f32::from(this.task_scroll.max_offset().y).abs();
                            let current_y = f32::from(offset.y);
                            let next_y =
                                (current_y - this.drag_autoscroll * 18.0).clamp(-max_y, 0.0);
                            let delta = next_y - current_y;
                            if delta.abs() > 0.05 {
                                this.task_scroll.set_offset(point(offset.x, px(next_y)));
                                for bounds in this.drag_rows.values_mut() {
                                    bounds.0 += delta;
                                    bounds.1 += delta;
                                }
                                let pointer_y = this.drag_pointer_y;
                                let source = this.drag_source;
                                let (tasks, mode): (HashMap<Uuid, (Priority, bool)>, SortMode) = {
                                    let store = this.store();
                                    (
                                        store
                                            .data
                                            .tasks
                                            .iter()
                                            .map(|task| (task.id, (task.priority, task.pinned)))
                                            .collect(),
                                        store.settings().sort_mode,
                                    )
                                };
                                let source_info = source.and_then(|id| tasks.get(&id).copied());
                                let mut hover = None;
                                let mut insert_before = this.drag_insert_before;
                                let mut best_top = f32::NEG_INFINITY;
                                for (id, (top, bottom)) in &this.drag_rows {
                                    let matching_priority = source_info
                                        .zip(tasks.get(id).copied())
                                        .is_some_and(|((sp, spinned), (tp, tpinned))| {
                                            spinned == tpinned
                                                && match mode {
                                                    SortMode::Manual => true,
                                                    SortMode::Smart => sp == tp,
                                                    SortMode::Priority | SortMode::Time => false,
                                                }
                                        });
                                    if *top > best_top
                                        && pointer_y >= *top
                                        && pointer_y < *bottom
                                        && Some(*id) != source
                                        && matching_priority
                                    {
                                        best_top = *top;
                                        hover = Some(*id);
                                        insert_before = pointer_y < (*top + *bottom) / 2.0;
                                    }
                                }
                                if this.drag_hover != hover
                                    || (hover.is_some() && this.drag_insert_before != insert_before)
                                {
                                    this.drag_hover = hover;
                                    if hover.is_some() {
                                        this.drag_insert_before = insert_before;
                                    }
                                }
                                dirty = true;
                            }
                        }
                        if dirty {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        let weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            let mut allow = true;
            let exit = exit_requested.load(Ordering::SeqCst);
            let _ = weak.update(cx, |this, cx| {
                this.flush_pending_accent(window, cx);
                if this.tray_active && this.store().settings().close_to_tray && !exit {
                    this.capture_window_layout(window);
                    if let Some(hwnd) = this.hwnd {
                        crate::win32::hide_hwnd(hwnd);
                    }
                    allow = false;
                } else {
                    this.capture_window_layout(window);
                    this.flush_pending_deletes();
                }
            });
            allow
        });

        crate::win32::set_always_on_top(window, pinned);
        if compact {
            crate::win32::place_bottom_right(
                window,
                pill_width as i32,
                COMPACT_HEIGHT as i32,
                COMPACT_MARGIN,
            );
        } else {
            crate::win32::restore_window_position(
                window,
                saved_position.0,
                saved_position.1,
                expanded_size.0.round() as i32,
                expanded_size.1.round() as i32,
                EXPANDED_MARGIN,
            );
        }
        if launched_from_autostart
            && tray_active
            && !compact
            && let Some(hwnd) = hwnd
        {
            crate::win32::hide_hwnd(hwnd);
        }

        let shared_store = SharedStore::new(store);
        let last_store_revision = shared_store.revision();
        crate::notifications::start_scheduler(shared_store.clone(), hwnd.unwrap_or(0));
        let system_accent = crate::win32::system_accent_color();
        let overlay_focus = cx.focus_handle();
        let update_weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let _ = update_weak.update(cx, |this, cx| {
                if this.store().settings().check_updates && this.update_state.is_none() {
                    this.start_update_check(cx);
                }
            });
        })
        .detach();
        Self {
            store: shared_store,
            last_store_revision,
            last_known_today: today,
            view: MainView::Today,
            calendar_date: today,
            calendar_month,
            lang,
            dark,
            pinned,
            compact,
            expanded_size,
            bounds_save_generation: 0,
            bounds_save_task: None,
            hwnd,
            tray,
            tray_active,
            hotkey_manager,
            hotkey_id,
            _instance: instance,
            shortcut_input,
            accent_picker,
            system_accent,
            pending_accent: None,
            accent_save_generation: 0,
            day_start_select,
            quiet_start_select,
            quiet_end_select,
            all_tag_select,
            task_scroll: ScrollHandle::new(),
            drag_source: None,
            drag_hover: None,
            drag_insert_before: true,
            drag_autoscroll: 0.0,
            drag_rows: HashMap::new(),
            drag_pointer_y: 0.0,
            settings_open: false,
            settings_tab: SettingsTab::General,
            settings_section: GeneralSection::Appearance,
            tag_draft: None,
            editor: None,
            quick_today,
            quick_tomorrow,
            all_search,
            all_status: AllStatusFilter::All,
            all_important_only: false,
            all_tag: TagFilter::All,
            selection: Vec::new(),
            context_menu: None,
            postpone: None,
            pending_new_task: false,
            update_state: None,
            update_dismissed: false,
            pending_deletes: Vec::new(),
            skip_toasts: Vec::new(),
            hidden: HashSet::new(),
            toast_token: 0,
            error: None,
            overlay_focus,
            previous_focus: None,
        }
    }

    fn on_appearance_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.store().settings().theme != ThemeSetting::System {
            return;
        }
        let dark = resolve_dark(ThemeSetting::System, window);
        if dark == self.dark {
            return;
        }
        let accent_failed = self.flush_pending_accent(window, cx);
        self.dark = dark;
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
        Theme::set_scrollbar_mode(ScrollbarMode::Always, cx);
        self.sync_component_theme(cx);
        crate::win32::set_dark_mode(window, dark);
        self.sync_active_accent_picker(window, cx);
        if !accent_failed {
            self.error = None;
        }
        cx.notify();
    }

    fn restore_focus(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(handle) = self.previous_focus.take() {
            window.focus(&handle, cx);
        }
    }

    fn localize_error(&self, error: &str) -> String {
        localize_error_message(self.lang, error)
    }

    fn localize_warning(&self, warning: &str) -> String {
        localize_warning_message(self.lang, warning)
    }

    fn sync_after_rollover(&mut self, previous_today: NaiveDate) {
        let current_today = self.store().today;
        if self.calendar_date == previous_today {
            self.calendar_date = current_today;
            self.calendar_month = first_of_month(current_today);
        }
        self.last_known_today = current_today;
        self.selection.clear();
    }

    fn base_date(&self) -> NaiveDate {
        match self.view {
            MainView::Today | MainView::All | MainView::Statistics => self.store().today,
            MainView::Tomorrow => self.store().tomorrow(),
            MainView::Calendar => self.calendar_date,
        }
    }

    fn filter_hidden_day(&self, day: DayView) -> DayView {
        filter_hidden_day_view(day, &self.hidden)
    }

    /// Applies user display preferences while preserving progress counters.
    fn display_day(&self, day: DayView) -> DayView {
        let mut day = self.filter_hidden_day(day);
        if self.store().settings().hide_completed {
            day.tasks.retain(|item| !item.completed);
        }
        day
    }

    fn visible_day(&self, date: NaiveDate) -> DayView {
        let day = self.store().day(date);
        self.display_day(day)
    }

    fn visible_all_tasks(&self) -> Vec<Task> {
        self.store()
            .all_tasks()
            .into_iter()
            .filter(|task| !self.hidden.contains(&task.id))
            .collect()
    }

    fn selection_contains(&self, id: Uuid) -> bool {
        self.selection.contains(&id)
    }

    fn toggle_selection(&mut self, id: Uuid) {
        if let Some(index) = self.selection.iter().position(|selected| *selected == id) {
            self.selection.remove(index);
        } else {
            self.selection.push(id);
        }
    }

    fn clear_selection(&mut self) {
        self.selection.clear();
    }

    fn prune_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let today = self.store().today;
        let tomorrow = self.store().tomorrow();
        let available: HashSet<Uuid> = match self.view {
            MainView::Today => self
                .visible_day(today)
                .tasks
                .into_iter()
                .map(|item| item.task.id)
                .collect(),
            MainView::Tomorrow => self
                .visible_day(tomorrow)
                .tasks
                .into_iter()
                .map(|item| item.task.id)
                .collect(),
            MainView::Calendar => self
                .visible_day(self.calendar_date)
                .tasks
                .into_iter()
                .map(|item| item.task.id)
                .collect(),
            MainView::All => self
                .visible_all_tasks()
                .into_iter()
                .map(|task| task.id)
                .collect(),
            MainView::Statistics => HashSet::new(),
        };
        self.selection.retain(|id| available.contains(id));
    }

    fn selection_actionable(&self) -> Vec<TaskView> {
        let date = match self.view {
            MainView::Today => self.store().today,
            MainView::Calendar => self.calendar_date,
            _ => return Vec::new(),
        };
        self.visible_day(date)
            .tasks
            .into_iter()
            .filter(|item| self.selection_contains(item.task.id))
            .filter(|item| {
                self.view == MainView::Today
                    || !matches!(item.task.recurrence, RecurrenceRule::Once { .. })
            })
            .collect()
    }

    fn selection_can_complete(&self) -> bool {
        let actionable = self.selection_actionable();
        !actionable.is_empty()
            && (self.view == MainView::Today
                || (self.view == MainView::Calendar && self.calendar_date <= self.store().today))
    }

    fn selection_all_completed(&self) -> bool {
        let actionable = self.selection_actionable();
        !actionable.is_empty() && actionable.iter().all(|item| item.completed)
    }

    fn complete_selection(&mut self, cx: &mut Context<Self>) {
        self.store().refresh_today();
        if !self.selection_can_complete() {
            return;
        }
        let date = match self.view {
            MainView::Today => self.store().today,
            MainView::Calendar => self.calendar_date,
            _ => return,
        };
        let ids: Vec<Uuid> = self
            .selection_actionable()
            .into_iter()
            .map(|item| item.task.id)
            .collect();
        if ids.is_empty() {
            self.clear_selection();
            cx.notify();
            return;
        }
        let completed = !self.selection_all_completed();
        let result = self.store().set_tasks_completed(&ids, date, completed);
        match result {
            Ok(_) => {
                self.clear_selection();
                self.error = None;
            }
            Err(error) => {
                let message = self.localize_error(&error);
                self.error = Some(message);
            }
        }
        cx.notify();
    }

    fn delete_selection(&mut self, cx: &mut Context<Self>) {
        self.store().refresh_today();
        if self.store().read_only {
            self.error = Some(strings(self.lang).read_only.to_string());
            cx.notify();
            return;
        }
        let ids: Vec<Uuid> = std::mem::take(&mut self.selection);
        for id in ids {
            let task = self.store().data.task(id).cloned();
            if let Some(task) = task {
                self.start_delete(task, cx);
            }
        }
        self.context_menu = None;
        cx.notify();
    }

    fn next_token(&mut self) -> u64 {
        self.toast_token = self.toast_token.wrapping_add(1);
        self.toast_token
    }

    fn flush_pending_deletes(&mut self) {
        let pending = std::mem::take(&mut self.pending_deletes);
        for entry in pending {
            let result = self.store().delete_task(entry.task.id);
            if let Err(error) = result {
                eprintln!("[app] pending delete failed: {error}");
                self.store().warnings.push(error);
            }
        }
        self.hidden.clear();
    }

    fn capture_window_layout(&mut self, window: &Window) {
        if self.compact
            || crate::win32::is_window_iconic(window)
            || crate::win32::is_window_zoomed(window)
            || !crate::win32::is_window_visible(window)
        {
            return;
        }
        if let Some((x, y, width, height)) = crate::win32::window_geometry(window) {
            if width >= 290 && height >= 300 {
                self.expanded_size = (width as f32, height as f32);
                let _ = self.store().set_window_geometry(x, y, width, height);
            }
            return;
        }
        let size = if let Some(size) = logical_client_size(window) {
            size
        } else {
            let bounds = window.bounds();
            (bounds.size.width.into(), bounds.size.height.into())
        };
        if size.0 >= 290. && size.1 >= 300. {
            self.expanded_size = size;
            let _ = self
                .store()
                .set_window_size(size.0.round() as u32, size.1.round() as u32);
        }
    }

    fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_pending_accent(window, cx);
        self.capture_window_layout(window);
        self.flush_pending_deletes();
        window.remove_window();
    }

    fn start_delete(&mut self, task: Task, cx: &mut Context<Self>) {
        if self.store().read_only {
            self.error = Some(strings(self.lang).read_only.to_string());
            cx.notify();
            return;
        }
        if self
            .pending_deletes
            .iter()
            .any(|pending| pending.task.id == task.id)
        {
            return;
        }
        self.error = None;
        let id = task.id;
        self.hidden.insert(id);
        self.selection.retain(|selected| *selected != id);
        self.skip_toasts.retain(|toast| toast.task.id != id);
        if self
            .context_menu
            .as_ref()
            .is_some_and(|menu| menu.task.id == id)
        {
            self.context_menu = None;
        }
        if self.editor.as_ref().and_then(|editor| editor.task_id) == Some(id) {
            self.editor = None;
        }
        let token = self.next_token();
        self.pending_deletes.push(PendingDelete { task, token });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = this.update(cx, |this, cx| this.commit_delete(id, token, cx));
        })
        .detach();
        cx.notify();
    }

    fn commit_delete(&mut self, id: Uuid, token: u64, cx: &mut Context<Self>) {
        let Some(index) = self
            .pending_deletes
            .iter()
            .position(|pending| pending.task.id == id && pending.token == token)
        else {
            return;
        };
        self.pending_deletes.remove(index);
        self.hidden.remove(&id);
        self.selection.retain(|selected| *selected != id);
        self.skip_toasts.retain(|toast| toast.task.id != id);
        let result = self.store().delete_task(id);
        if let Err(error) = result {
            let message = self.localize_error(&error);
            self.error = Some(message);
        }
        cx.notify();
    }

    fn undo_delete(&mut self, id: Uuid, cx: &mut Context<Self>) {
        if let Some(index) = self
            .pending_deletes
            .iter()
            .position(|pending| pending.task.id == id)
        {
            self.pending_deletes.remove(index);
        }
        self.hidden.remove(&id);
        self.selection.retain(|selected| *selected != id);
        cx.notify();
    }

    fn push_skip_toast(&mut self, task: Task, date: NaiveDate, cx: &mut Context<Self>) {
        let id = task.id;
        self.skip_toasts.retain(|toast| toast.task.id != id);
        let token = self.next_token();
        self.skip_toasts.push(SkipToast { task, date, token });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(index) = this
                    .skip_toasts
                    .iter()
                    .position(|toast| toast.task.id == id && toast.token == token)
                {
                    this.skip_toasts.remove(index);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn undo_skip(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let Some(index) = self
            .skip_toasts
            .iter()
            .position(|toast| toast.task.id == id)
        else {
            return;
        };
        let toast = self.skip_toasts.remove(index);
        let result = self.store().set_skipped(id, toast.date, false);
        match result {
            Ok(_) => {
                self.error = None;
            }
            Err(error) => {
                let message = self.localize_error(&error);
                self.error = Some(message);
                self.push_skip_toast(toast.task, toast.date, cx);
            }
        }
        cx.notify();
    }

    fn open_context_menu(
        &mut self,
        task: Task,
        x: f32,
        y: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let size = window.viewport_size();
        let max_x: f32 = size.width.into();
        let max_y: f32 = size.height.into();
        let today = self.store().today;
        let tomorrow = self.store().tomorrow();
        let completed = self.context_task_completed(task.id);
        let actions_count =
            context_menu_actions_for(self.view, &task, today, tomorrow, completed).len() as f32;
        let menu_height = actions_count * 28.0 + 22.0;
        let x = x.clamp(8.0, (max_x - 214.0).max(8.0));
        let y = y.clamp(8.0, (max_y - menu_height).max(8.0));
        if self.context_menu.is_none() && self.postpone.is_none() {
            self.previous_focus = window.focused(cx);
        }
        self.context_menu = Some(ContextMenuState {
            task,
            x,
            y,
            selected: 0,
        });
        window.focus(&self.overlay_focus, cx);
        cx.notify();
    }

    fn close_context_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.context_menu = None;
        self.restore_focus(window, cx);
        cx.notify();
    }

    fn context_menu_actions(&self, menu: &ContextMenuState) -> Vec<ContextMenuAction> {
        let today = self.store().today;
        let tomorrow = self.store().tomorrow();
        let completed = self.context_task_completed(menu.task.id);
        context_menu_actions_for(self.view, &menu.task, today, tomorrow, completed)
    }

    fn handle_context_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.context_menu.as_ref() else {
            return;
        };
        let actions = self.context_menu_actions(menu);
        if actions.is_empty() {
            return;
        }
        let len = actions.len();
        let selected = menu.selected.min(len - 1);
        match event.keystroke.key.as_str() {
            "escape" => self.close_context_menu(window, cx),
            "down" | "arrowdown" => {
                if let Some(menu) = self.context_menu.as_mut() {
                    menu.selected = (selected + 1) % len;
                }
                cx.notify();
            }
            "up" | "arrowup" => {
                if let Some(menu) = self.context_menu.as_mut() {
                    menu.selected = (selected + len - 1) % len;
                }
                cx.notify();
            }
            "home" => {
                if let Some(menu) = self.context_menu.as_mut() {
                    menu.selected = 0;
                }
                cx.notify();
            }
            "end" => {
                if let Some(menu) = self.context_menu.as_mut() {
                    menu.selected = len - 1;
                }
                cx.notify();
            }
            "tab" => {
                let backward = event.keystroke.modifiers.shift;
                if let Some(menu) = self.context_menu.as_mut() {
                    menu.selected = if backward {
                        (selected + len - 1) % len
                    } else {
                        (selected + 1) % len
                    };
                }
                cx.notify();
            }
            "enter" | "space" => match actions[selected] {
                ContextMenuAction::Edit => self.edit_context_task(window, cx),
                ContextMenuAction::Duplicate => self.duplicate_context_task(window, cx),
                ContextMenuAction::TogglePin => self.toggle_context_pin(window, cx),
                ContextMenuAction::MoveTomorrow => {
                    let target = self.store().tomorrow();
                    self.move_context_task(target, window, cx);
                }
                ContextMenuAction::MoveToday => {
                    let target = self.store().today;
                    self.move_context_task(target, window, cx);
                }
                ContextMenuAction::Postpone => self.postpone_context_task(window, cx),
                ContextMenuAction::Skip => self.skip_context_task(window, cx),
                ContextMenuAction::RemoveRecurrence => self.remove_context_recurrence(window, cx),
                ContextMenuAction::Priority => self.toggle_context_priority(window, cx),
                ContextMenuAction::Delete => self.delete_context_task(window, cx),
            },
            _ => {}
        }
    }

    fn edit_context_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        self.restore_focus(window, cx);
        let Some(task) = self.store().data.task(menu.task.id).cloned() else {
            self.error = Some(strings(self.lang).task_not_found.to_string());
            cx.notify();
            return;
        };
        self.open_editor(Some(task), None, window, cx);
    }

    fn reject_read_only_context(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.store().read_only {
            return false;
        }
        self.context_menu = None;
        self.restore_focus(window, cx);
        self.error = Some(strings(self.lang).read_only.to_string());
        cx.notify();
        true
    }

    fn duplicate_context_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reject_read_only_context(window, cx) {
            return;
        }
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        self.restore_focus(window, cx);
        let result = self.store().duplicate_task(menu.task.id);
        match result {
            Ok(_) => {
                self.error = None;
            }
            Err(error) => {
                self.error = Some(self.localize_error(&error));
            }
        }
        cx.notify();
    }

    fn toggle_context_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reject_read_only_context(window, cx) {
            return;
        }
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        self.restore_focus(window, cx);
        let Some(mut updated) = self.store().data.task(menu.task.id).cloned() else {
            self.error = Some(strings(self.lang).task_not_found.to_string());
            cx.notify();
            return;
        };
        updated.pinned = !updated.pinned;
        let result = self.store().update_task(updated);
        match result {
            Ok(_) => {
                self.error = None;
            }
            Err(error) => {
                self.error = Some(self.localize_error(&error));
            }
        }
        cx.notify();
    }

    fn remove_context_recurrence(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reject_read_only_context(window, cx) {
            return;
        }
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        self.restore_focus(window, cx);
        let Some(task) = self.store().data.task(menu.task.id).cloned() else {
            self.error = Some(strings(self.lang).task_not_found.to_string());
            cx.notify();
            return;
        };
        let target = {
            let store = self.store();
            let today = store.today;
            let view_date = match self.view {
                MainView::Today | MainView::All | MainView::Statistics => today,
                MainView::Tomorrow => store.tomorrow(),
                MainView::Calendar => self.calendar_date.max(today),
            };
            next_active_occurrence_date(&store.data, &task, view_date.max(today))
        };
        let result = self.store().convert_to_once(menu.task.id, target);
        match result {
            Ok(()) => {
                self.error = None;
            }
            Err(error) => {
                self.error = Some(self.localize_error(&error));
            }
        }
        cx.notify();
    }

    fn postpone_context_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reject_read_only_context(window, cx) {
            return;
        }
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        let today = self.store().today;
        let tomorrow = self.store().tomorrow();
        let once = matches!(menu.task.recurrence, RecurrenceRule::Once { .. });
        let occurrence_date = if once {
            None
        } else {
            match self.view {
                MainView::Today => Some(today),
                MainView::Tomorrow => Some(tomorrow),
                MainView::Calendar => Some(self.calendar_date),
                MainView::All | MainView::Statistics => None,
            }
        };
        let base = match self.view {
            MainView::Today | MainView::All | MainView::Statistics => today,
            MainView::Tomorrow => tomorrow,
            MainView::Calendar => self.calendar_date.max(today),
        };
        let default_target = if base < tomorrow {
            tomorrow
        } else {
            base.succ_opt().unwrap_or(base)
        };
        let date_format = self.store().settings().date_format;
        let calendar = cx.new(|cx| {
            let mut state = CalendarState::new(window, cx);
            state.set_date(
                CalendarDate::Single(to_jiff_date(default_target)),
                window,
                cx,
            );
            state
        });
        let subscription = cx.subscribe_in(
            &calendar,
            window,
            |this, _, event: &CalendarEvent, _, cx| {
                let CalendarEvent::Selected(date) = event;
                if let Some(date) = date.start().and_then(from_jiff_date) {
                    if let Some(state) = this.postpone.as_mut() {
                        state.error = None;
                        state.date.set_date(Some(date));
                        state.date_picker_open = false;
                    }
                    cx.notify();
                }
            },
        );
        let focus = cx.focus_handle();
        self.postpone = Some(PostponeState {
            task: menu.task,
            occurrence_date,
            date: DateMask::from_date_with_order(
                Some(default_target),
                date_mask_order(self.lang, date_format),
            ),
            focus: focus.clone(),
            calendar,
            date_picker_open: false,
            error: None,
            _subscription: subscription,
        });
        window.focus(&focus, cx);
        cx.notify();
    }

    fn close_postpone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.postpone = None;
        self.restore_focus(window, cx);
        cx.notify();
    }

    fn set_postpone_date(
        &mut self,
        date: Option<NaiveDate>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(state) = self.postpone.as_mut() {
            state.date.set_date(date);
            state.date_picker_open = false;
            state.error = None;
            let calendar = state.calendar.clone();
            calendar.update(cx, |state, cx| {
                state.set_date(
                    CalendarDate::Single(date.and_then(to_jiff_date)),
                    window,
                    cx,
                );
            });
        }
        cx.notify();
    }

    fn sync_postpone_calendar_from_mask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(state) = self.postpone.as_mut() {
            let date = state.date.date();
            let calendar = state.calendar.clone();
            calendar.update(cx, |state, cx| {
                state.set_date(
                    CalendarDate::Single(date.and_then(to_jiff_date)),
                    window,
                    cx,
                );
            });
        }
    }

    fn confirm_postpone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut state) = self.postpone.take() else {
            return;
        };
        if self.store().read_only {
            state.error = Some(strings(self.lang).read_only.to_string());
            self.postpone = Some(state);
            cx.notify();
            return;
        }
        let Some(target) = state.date.date() else {
            state.error = Some(date_invalid_message(
                self.lang,
                self.store().settings().date_format,
            ));
            self.postpone = Some(state);
            cx.notify();
            return;
        };
        let result = self
            .store()
            .postpone_task(state.task.id, state.occurrence_date, target);
        match result {
            Ok(()) => {
                self.selection.retain(|id| *id != state.task.id);
                self.error = None;
                self.restore_focus(window, cx);
            }
            Err(error) => {
                state.error = Some(self.localize_error(&error));
                self.postpone = Some(state);
            }
        }
        cx.notify();
    }

    fn handle_postpone_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = &event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let key = event.keystroke.key.as_str();
        let mut confirm = false;
        let mut close = false;
        let handled;
        {
            let Some(state) = self.postpone.as_mut() else {
                return;
            };
            handled = match key {
                "up" | "arrowup" => {
                    state.date.step(1);
                    true
                }
                "down" | "arrowdown" => {
                    state.date.step(-1);
                    true
                }
                "left" | "arrowleft" => {
                    state.date.move_segment(-1);
                    true
                }
                "right" | "arrowright" => {
                    state.date.move_segment(1);
                    true
                }
                "backspace" | "delete" => {
                    state.date.clear_segment();
                    true
                }
                "escape" => {
                    close = true;
                    true
                }
                "enter" => {
                    confirm = true;
                    true
                }
                _ => {
                    let mut chars = event.keystroke.key.chars();
                    match (chars.next(), chars.next()) {
                        (Some(ch), None) if ch.is_ascii_digit() => {
                            state.date.input_digit(ch as u32 - '0' as u32);
                            true
                        }
                        _ => false,
                    }
                }
            };
        }
        if handled {
            window.prevent_default();
            cx.stop_propagation();
            if let Some(state) = self.postpone.as_mut() {
                state.error = None;
            }
            if confirm {
                cx.defer_in(window, |this, window, cx| this.confirm_postpone(window, cx));
            } else if close {
                cx.defer_in(window, |this, window, cx| this.close_postpone(window, cx));
            } else {
                self.sync_postpone_calendar_from_mask(window, cx);
                cx.notify();
            }
        }
    }

    fn move_context_task(
        &mut self,
        target: NaiveDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.reject_read_only_context(window, cx) {
            return;
        }
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        self.restore_focus(window, cx);
        let Some(mut updated) = self.store().data.task(menu.task.id).cloned() else {
            self.error = Some(strings(self.lang).task_not_found.to_string());
            cx.notify();
            return;
        };
        updated.recurrence = RecurrenceRule::Once { date: Some(target) };
        updated.start_date = target;
        let result = self.store().update_task(updated);
        match result {
            Ok(_) => {
                self.selection.retain(|id| *id != menu.task.id);
                self.error = None;
            }
            Err(error) => {
                let message = self.localize_error(&error);
                self.error = Some(message);
            }
        }
        cx.notify();
    }

    fn skip_context_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        self.restore_focus(window, cx);
        self.store().refresh_today();
        let Some(task) = self.store().data.task(menu.task.id).cloned() else {
            self.error = Some(strings(self.lang).task_not_found.to_string());
            cx.notify();
            return;
        };
        let date = self.store().today;
        let result = self.store().set_skipped(task.id, date, true);
        match result {
            Ok(_) => {
                self.selection.retain(|id| *id != task.id);
                self.error = None;
                self.push_skip_toast(task, date, cx);
            }
            Err(error) => {
                let message = self.localize_error(&error);
                self.error = Some(message);
            }
        }
        cx.notify();
    }

    fn toggle_context_priority(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        self.restore_focus(window, cx);
        let Some(mut updated) = self.store().data.task(menu.task.id).cloned() else {
            self.error = Some(strings(self.lang).task_not_found.to_string());
            cx.notify();
            return;
        };
        updated.priority = if updated.priority == Priority::Important {
            Priority::Normal
        } else {
            Priority::Important
        };
        let result = self.store().update_task(updated);
        match result {
            Ok(_) => {
                self.error = None;
            }
            Err(error) => {
                let message = self.localize_error(&error);
                self.error = Some(message);
            }
        }
        cx.notify();
    }

    fn delete_context_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        self.restore_focus(window, cx);
        let Some(task) = self.store().data.task(menu.task.id).cloned() else {
            self.error = Some(strings(self.lang).task_not_found.to_string());
            cx.notify();
            return;
        };
        self.start_delete(task, cx);
    }

    fn shift_calendar_month(&mut self, delta: i32, cx: &mut Context<Self>) {
        let (year, month) = shifted_month(
            self.calendar_month.year(),
            self.calendar_month.month(),
            delta,
        );
        let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(self.calendar_month);
        self.calendar_month = first;
        self.calendar_date =
            if self.store().today.year() == year && self.store().today.month() == month {
                self.store().today
            } else {
                first
            };
        self.selection.clear();
        self.context_menu = None;
        cx.notify();
    }

    fn select_calendar_date(&mut self, date: NaiveDate, cx: &mut Context<Self>) {
        self.calendar_date = date;
        self.calendar_month = first_of_month(date);
        self.selection.clear();
        self.context_menu = None;
        cx.notify();
    }

    fn toggle_task(&mut self, id: Uuid, date: NaiveDate, cx: &mut Context<Self>) {
        self.store().refresh_today();
        if self.store().read_only {
            self.error = Some(strings(self.lang).read_only.to_string());
            cx.notify();
            return;
        }
        if self.view == MainView::Today && date != self.store().today {
            cx.notify();
            return;
        }
        let result = self.store().toggle_task(id, date);
        match result {
            Ok(_) => {
                self.error = None;
            }
            Err(error) => {
                let message = self.localize_error(&error);
                self.error = Some(message);
            }
        }
        cx.notify();
    }

    fn clear_drag_state(&mut self) {
        crate::win32::set_grab_cursor_dragging(false);
        self.drag_source = None;
        self.drag_hover = None;
        self.drag_insert_before = true;
        self.drag_autoscroll = 0.0;
        self.drag_rows.clear();
        self.drag_pointer_y = 0.0;
    }

    fn drop_task(
        &mut self,
        source: Uuid,
        target: Uuid,
        date: NaiveDate,
        before: bool,
        cx: &mut Context<Self>,
    ) {
        self.clear_drag_state();
        self.store().refresh_today();
        if source == target {
            return;
        }
        if self.store().read_only {
            self.error = Some(strings(self.lang).read_only.to_string());
            cx.notify();
            return;
        }
        let mode = self.store().settings().sort_mode;
        let Some(source_task) = self.store().data.task(source).cloned() else {
            return;
        };
        let today = self.store().today;
        let day = self.visible_day(date);
        let mut sortable: Vec<TaskView> = day
            .tasks
            .into_iter()
            .filter(|item| {
                date <= today
                    && !item.completed
                    && drag_compatible(
                        &source_task,
                        item.task.priority,
                        item.task.pinned,
                        item.task.reminder_time.is_some(),
                        item.is_overdue,
                        mode,
                    )
            })
            .collect();
        if !sortable.iter().any(|item| item.task.id == source) {
            return;
        }
        let ids: Vec<Uuid> = sortable.drain(..).map(|item| item.task.id).collect();
        let Some(ids) = reorder_ids(ids, source, target, before) else {
            return;
        };
        let result = self.store().reorder(ids);
        match result {
            Ok(()) => self.error = None,
            Err(error) => {
                let message = self.localize_error(&error);
                self.error = Some(message);
            }
        }
        cx.notify();
    }

    fn quick_input(&self, tomorrow: bool) -> Entity<InputState> {
        if tomorrow {
            self.quick_tomorrow.clone()
        } else {
            self.quick_today.clone()
        }
    }

    fn quick_add(&mut self, tomorrow: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.store().refresh_today();
        self.error = None;
        if self.store().read_only {
            self.error = Some(strings(self.lang).read_only.to_string());
            cx.notify();
            return;
        }
        let quick = self.quick_input(tomorrow);
        let title = quick.read(cx).value().trim().to_string();
        if title.is_empty() {
            cx.notify();
            return;
        }
        let date = if tomorrow {
            self.store().tomorrow()
        } else {
            self.base_date()
        };
        let input = TaskInput {
            title,
            notes: String::new(),
            recurrence: RecurrenceRule::Once { date: Some(date) },
            start_date: Some(date),
            reminder_time: None,
            tag_id: None,
            priority: Priority::Normal,
        };
        let result = self.store().create_task(input);
        match result {
            Ok(_) => {
                self.error = None;
                quick.update(cx, |state, cx| state.set_value("", window, cx));
            }
            Err(error) => {
                let message = self.localize_error(&error);
                self.error = Some(message);
            }
        }
        cx.notify();
    }

    fn open_editor(
        &mut self,
        task: Option<Task>,
        initial_title: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let base_date = self.base_date();
        let logical_today = self.store().today;
        let existing_task = task.is_some();
        if self.context_menu.take().is_some() {
            self.restore_focus(window, cx);
        }
        self.previous_focus = window.focused(cx);
        if existing_task {
            self.clear_selection();
        }
        let (date_format, time_format) = {
            let store = self.store();
            (store.settings().date_format, store.settings().time_format)
        };
        let mut editor = EditorState::new(
            window,
            cx,
            task.as_ref(),
            base_date,
            logical_today,
            self.lang,
            date_format,
            time_format,
            initial_title.as_deref(),
        );
        editor.quick_source = if initial_title.is_some() {
            match self.view {
                MainView::Today => Some(MainView::Today),
                MainView::Tomorrow => Some(MainView::Tomorrow),
                MainView::Calendar | MainView::All | MainView::Statistics => None,
            }
        } else {
            None
        };
        editor.title.update(cx, |state, cx| {
            state.focus(window, cx);
            if existing_task {
                state.select_all(window, cx);
            }
        });
        self.editor = Some(editor);
        self.settings_open = false;
        self.error = None;
        cx.notify();
    }

    fn close_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editor = None;
        self.error = None;
        self.restore_focus(window, cx);
        cx.notify();
    }

    fn save_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let read_only = self.store().read_only;
        if read_only {
            if let Some(editor) = self.editor.as_mut() {
                editor.error = Some(strings(self.lang).read_only.to_string());
            }
            cx.notify();
            return;
        }
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let input = match editor.build_input(cx) {
            Ok(input) => input,
            Err(error) => {
                if let Some(editor) = self.editor.as_mut() {
                    editor.error = Some(error);
                }
                cx.notify();
                return;
            }
        };
        let task_id = editor.task_id;
        let start_date = editor.start_date;
        let quick_source = editor.quick_source;

        let result = if let Some(id) = task_id {
            let result = self.store().data.task(id).cloned();
            match result {
                Some(existing) => {
                    let mut updated = existing;
                    updated.title = input.title;
                    updated.notes = input.notes;
                    updated.recurrence = input.recurrence;
                    updated.start_date = input.start_date.unwrap_or(start_date);
                    updated.reminder_time = input.reminder_time;
                    updated.tag_id = input.tag_id;
                    updated.priority = input.priority;
                    self.store().update_task(updated)
                }
                None => Err("task not found".to_string()),
            }
        } else {
            self.store().create_task(input)
        };

        match result {
            Ok(_) => {
                if let Some(source) = quick_source {
                    let quick = match source {
                        MainView::Tomorrow => self.quick_tomorrow.clone(),
                        _ => self.quick_today.clone(),
                    };
                    quick.update(cx, |state, cx| state.set_value("", window, cx));
                }
                self.editor = None;
                self.error = None;
                self.restore_focus(window, cx);
            }
            Err(error) => {
                let message = self.localize_error(&error);
                if let Some(editor) = self.editor.as_mut() {
                    editor.error = Some(message);
                }
            }
        }
        cx.notify();
    }

    fn delete_editor_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let read_only = self.store().read_only;
        if read_only {
            if let Some(editor) = self.editor.as_mut() {
                editor.error = Some(strings(self.lang).read_only.to_string());
            }
            cx.notify();
            return;
        }
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let task = editor
            .task_id
            .and_then(|id| self.store().data.task(id).cloned());
        self.editor = None;
        self.restore_focus(window, cx);
        if let Some(task) = task {
            self.start_delete(task, cx);
        }
        cx.notify();
    }

    fn set_editor_date(
        &mut self,
        date: Option<NaiveDate>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(editor) = self.editor.as_mut() {
            editor.once_date.set_date(date);
            editor.date_picker_open = false;
            editor.error = None;
            let calendar = editor.once_calendar.clone();
            calendar.update(cx, |state, cx| {
                state.set_date(
                    CalendarDate::Single(date.and_then(to_jiff_date)),
                    window,
                    cx,
                );
            });
        }
        cx.notify();
    }

    fn sync_editor_calendar_from_mask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.editor.as_mut() {
            let date = editor.once_date.date();
            let calendar = editor.once_calendar.clone();
            calendar.update(cx, |state, cx| {
                state.set_date(
                    CalendarDate::Single(date.and_then(to_jiff_date)),
                    window,
                    cx,
                );
            });
        }
    }

    fn handle_editor_date_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = &event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let key = event.keystroke.key.as_str();
        let mut save = false;
        let handled;
        {
            let Some(editor) = self.editor.as_mut() else {
                return;
            };
            handled = match key {
                "up" | "arrowup" => {
                    editor.once_date.step(1);
                    true
                }
                "down" | "arrowdown" => {
                    editor.once_date.step(-1);
                    true
                }
                "left" | "arrowleft" => {
                    editor.once_date.move_segment(-1);
                    true
                }
                "right" | "arrowright" => {
                    editor.once_date.move_segment(1);
                    true
                }
                "backspace" | "delete" => {
                    editor.once_date.clear_segment();
                    true
                }
                "enter" => {
                    save = true;
                    true
                }
                _ => {
                    let mut chars = event.keystroke.key.chars();
                    match (chars.next(), chars.next()) {
                        (Some(ch), None) if ch.is_ascii_digit() => {
                            editor.once_date.input_digit(ch as u32 - '0' as u32);
                            true
                        }
                        _ => false,
                    }
                }
            };
        }
        if handled {
            window.prevent_default();
            cx.stop_propagation();
            if let Some(editor) = self.editor.as_mut() {
                editor.error = None;
            }
            if !save {
                self.sync_editor_calendar_from_mask(window, cx);
            }
            cx.notify();
        }
        if save {
            cx.defer_in(window, |this, window, cx| this.save_editor(window, cx));
        }
    }

    fn render_editor_date_field(
        &self,
        editor: &EditorState,
        p: Palette,
        s: &'static crate::i18n::Strings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = editor.once_date_focus.is_focused(window);
        let selected = editor.once_date.segment();
        let day_text = editor.once_date.day_text();
        let month_text = editor.once_date.month_text();
        let year_text = editor.once_date.year_text();
        let day_placeholder = day_text.is_none();
        let month_placeholder = month_text.is_none();
        let year_placeholder = year_text.is_none();
        let day_width = if day_placeholder { 23. } else { 19. };
        let month_width = if month_placeholder { 23. } else { 19. };
        let year_width = if year_placeholder { 36. } else { 32. };
        let field_focus = editor.once_date_focus.clone();
        let weak = cx.entity().downgrade();
        let calendar = editor.once_calendar.clone();
        let calendar_trigger = Button::new("once-date-trigger")
            .ghost()
            .xsmall()
            .rounded(px(4.))
            .cursor_pointer()
            .icon(Icon::new(IconName::Calendar).size(px(13.)))
            .accessibility_label(s.choose_date)
            .tooltip(s.choose_date)
            .text_color(p.text_tertiary);
        let calendar_first_day =
            if self.store().settings().first_day_of_week == FirstDayOfWeek::Sunday {
                jiff::civil::Weekday::Sunday
            } else {
                jiff::civil::Weekday::Monday
            };
        let date_popover = Popover::new("once-date-popover")
            .anchor(gpui::Anchor::BottomRight)
            .w(px(244.))
            .open(editor.date_picker_open)
            .on_open_change({
                let weak = weak.clone();
                move |open: &bool, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if let Some(editor) = this.editor.as_mut() {
                            editor.error = None;
                            editor.date_picker_open = *open;
                        }
                        cx.notify();
                    });
                }
            })
            .trigger(calendar_trigger)
            .content(move |_, _, _| {
                Calendar::new(&calendar)
                    .first_day_of_week(calendar_first_day)
                    .with_size(Size::Small)
                    .border_0()
                    .rounded_none()
                    .p_0()
            });
        let separator = date_separator(self.lang, editor.date_format);
        let mut segments_row = div().flex().items_center();
        for (index, segment) in editor.once_date.order().into_iter().enumerate() {
            if index > 0 {
                segments_row =
                    segments_row.child(div().text_color(p.text_tertiary).child(separator));
            }
            let (segment_id, text, placeholder, width) = match segment {
                DateSegment::Day => (
                    "date-segment-day",
                    day_text
                        .clone()
                        .unwrap_or_else(|| s.date_day_short.to_string()),
                    day_placeholder,
                    day_width,
                ),
                DateSegment::Month => (
                    "date-segment-month",
                    month_text
                        .clone()
                        .unwrap_or_else(|| s.date_month_short.to_string()),
                    month_placeholder,
                    month_width,
                ),
                DateSegment::Year => (
                    "date-segment-year",
                    year_text
                        .clone()
                        .unwrap_or_else(|| s.date_year_short.to_string()),
                    year_placeholder,
                    year_width,
                ),
            };
            segments_row = segments_row.child(date_mask_segment(
                segment_id,
                text,
                placeholder,
                focused && selected == segment,
                width,
                editor.once_date_focus.clone(),
                segment,
                p,
                cx,
            ));
        }
        div()
            .id("once-date-field")
            .track_focus(&editor.once_date_focus)
            .flex()
            .items_center()
            .h(px(32.))
            .w_full()
            .px(px(9.))
            .rounded(px(4.))
            .border_1()
            .border_color(if focused { p.accent } else { p.border_strong })
            .bg(p.elevated)
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_this, _, window, cx| {
                    window.focus(&field_focus, cx);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_editor_date_key(event, window, cx);
            }))
            .child(segments_row)
            .child(div().flex_1())
            .child(date_popover)
    }

    fn render_editor_time_field(
        &self,
        editor: &EditorState,
        p: Palette,
        s: &'static crate::i18n::Strings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = editor
            .reminder_time
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        let weak = cx.entity().downgrade();
        let time_entity = editor.reminder_time.clone();
        let time_hour_scroll = editor.time_hour_scroll.clone();
        let time_minute_scroll = editor.time_minute_scroll.clone();
        let time_format = self.store().settings().time_format;
        let lang = self.lang;
        let trigger = Button::new("reminder-time-trigger")
            .ghost()
            .xsmall()
            .rounded(px(4.))
            .cursor_pointer()
            .icon(Icon::new(IconName::Clock).size(px(13.)))
            .accessibility_label(s.choose_time)
            .tooltip(s.choose_time)
            .text_color(p.text_tertiary);
        let popover = Popover::new("reminder-time-popover")
            .anchor(gpui::Anchor::BottomRight)
            .w(px(152.))
            .open(editor.time_picker_open)
            .on_open_change({
                let weak = weak.clone();
                move |open: &bool, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if let Some(editor) = this.editor.as_mut() {
                            editor.error = None;
                            let was_open = editor.time_picker_open;
                            editor.time_picker_open = *open;
                            if *open && !was_open {
                                let time = editor.reminder_time.read(cx).time();
                                scroll_time_column(
                                    &editor.time_hour_scroll,
                                    time.hour() as usize,
                                    24,
                                );
                                scroll_time_column(
                                    &editor.time_minute_scroll,
                                    time.minute() as usize,
                                    60,
                                );
                            }
                        }
                        cx.notify();
                    });
                }
            })
            .trigger(trigger)
            .content(move |_, _, cx| {
                let time = time_entity.read(cx).time();
                time_picker_popup(
                    p,
                    s,
                    lang,
                    time_format,
                    time.hour() as u32,
                    time.minute() as u32,
                    time_entity.clone(),
                    weak.clone(),
                    &time_hour_scroll,
                    &time_minute_scroll,
                )
            });
        let accent = p.accent;
        let text_primary = p.text_primary;
        let time_field = BaseTimeField::new("editor-reminder-time", &editor.reminder_time)
            .flex()
            .items_center()
            .h_full()
            .flex_1()
            .min_w_0()
            .pl(px(9.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text_tertiary)
            .cursor_text()
            .render_segment(move |segment, state, _, _| {
                segment
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(24.))
                    .w(px(19.))
                    .rounded(px(3.))
                    .text_color(text_primary)
                    .when(state.is_selected(), |el| el.bg(accent.opacity(0.22)))
                    .into_any_element()
            });
        div()
            .id("editor-reminder-time-field")
            .flex()
            .items_center()
            .h(px(32.))
            .w_full()
            .pr(px(9.))
            .rounded(px(4.))
            .border_1()
            .border_color(if focused { p.accent } else { p.border_strong })
            .bg(p.elevated)
            .on_key_down(cx.listener(|_this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" && !event.keystroke.modifiers.modified() {
                    window.prevent_default();
                    cx.stop_propagation();
                    cx.defer_in(window, |this, window, cx| this.save_editor(window, cx));
                }
            }))
            .child(time_field)
            .child(popover)
    }

    fn set_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.store().set_language(language);
        if let Err(error) = result {
            let message = self.localize_error(&error);
            self.error = Some(message);
        } else {
            self.lang = Lang::from(language);
            gpui_component::set_locale(if self.lang.is_ru() { "ru" } else { "en" });
            self.quick_today.update(cx, |state, cx| {
                state.set_placeholder(strings(self.lang).quick_today, window, cx);
            });
            self.quick_tomorrow.update(cx, |state, cx| {
                state.set_placeholder(strings(self.lang).quick_tomorrow, window, cx);
            });
            self.all_search.update(cx, |state, cx| {
                state.set_placeholder(strings(self.lang).all_search, window, cx);
            });
            self.shortcut_input.update(cx, |state, cx| {
                state.set_placeholder(strings(self.lang).shortcut_hint, window, cx);
            });
            self.sync_all_tag_select(window, cx);
            let autostart = self.store().settings().autostart;
            let mode = self.store().settings().window_mode;
            if let Some(tray) = self.tray.as_mut() {
                let _ = tray.refresh_menu(self.lang, self.pinned, autostart, mode);
            }
            self.error = None;
        }
        cx.notify();
    }

    fn set_theme(&mut self, theme: ThemeSetting, window: &mut Window, cx: &mut Context<Self>) {
        let accent_failed = self.flush_pending_accent(window, cx);
        let result = self.store().set_theme(theme);
        if let Err(error) = result {
            if !accent_failed {
                let message = self.localize_error(&error);
                self.error = Some(message);
            }
            cx.notify();
            return;
        }
        self.dark = resolve_dark(theme, window);
        Theme::change(
            if self.dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
        Theme::set_scrollbar_mode(ScrollbarMode::Always, cx);
        self.sync_component_theme(cx);
        crate::win32::set_dark_mode(window, self.dark);
        self.sync_active_accent_picker(window, cx);
        if !accent_failed {
            self.error = None;
        }
        cx.notify();
    }

    fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let had_editor = self.editor.take().is_some();
        if had_editor {
            self.restore_focus(window, cx);
        }
        self.clear_selection();
        if self.context_menu.take().is_some() {
            self.restore_focus(window, cx);
        }
        self.previous_focus = window.focused(cx);
        self.settings_open = true;
        self.tag_draft = None;
        self.error = None;
        self.flush_pending_accent(window, cx);
        self.refresh_system_accent();
        self.sync_day_start_select(window, cx);
        self.sync_quiet_hour_selects(window, cx);
        let shortcut = self.store().settings().global_shortcut.clone();
        self.shortcut_input.update(cx, |state, cx| {
            state.set_value(shortcut, window, cx);
        });
        self.sync_active_accent_picker(window, cx);
        window.focus(&self.overlay_focus, cx);
        cx.notify();
    }

    fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_open = false;
        self.tag_draft = None;
        self.error = None;
        self.flush_pending_accent(window, cx);
        self.sync_all_tag_select(window, cx);
        self.restore_focus(window, cx);
        cx.notify();
    }

    fn set_pinned(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.pinned == enabled {
            if let Some(tray) = self.tray.as_ref() {
                tray.set_pinned(self.pinned);
            }
            cx.notify();
            return;
        }
        let result = self.store().set_always_on_top(enabled);
        if let Err(error) = result {
            if let Some(tray) = self.tray.as_ref() {
                tray.set_pinned(self.pinned);
            }
            let message = self.localize_error(&error);
            self.error = Some(message);
            cx.notify();
            return;
        }
        self.pinned = enabled;
        if let Some(hwnd) = self.hwnd {
            crate::win32::set_always_on_top_hwnd(hwnd, enabled);
        }
        if let Some(tray) = self.tray.as_ref() {
            tray.set_pinned(enabled);
        }
        self.error = None;
        cx.notify();
    }

    fn toggle_pin(&mut self, cx: &mut Context<Self>) {
        let next = !self.pinned;
        self.set_pinned(next, cx);
    }

    fn collapse_to_pill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.compact {
            return;
        }
        if self.store().read_only {
            self.error = Some(strings(self.lang).read_only.to_string());
            cx.notify();
            return;
        }
        self.flush_pending_accent(window, cx);
        if self.editor.take().is_some() {
            self.restore_focus(window, cx);
        }
        self.settings_open = false;
        self.tag_draft = None;
        if self.context_menu.take().is_some() {
            self.restore_focus(window, cx);
        }
        self.clear_selection();
        self.clear_drag_state();
        self.capture_window_layout(window);
        let result = self.store().set_window_compact(true);
        if let Err(error) = result {
            self.error = Some(self.localize_error(&error));
            cx.notify();
            return;
        }
        self.compact = true;
        self.bounds_save_generation = self.bounds_save_generation.wrapping_add(1);
        self.bounds_save_task = None;
        self.previous_focus = None;
        self.error = None;
        let pill_width = self.store().settings().pill_size.width();
        crate::win32::set_compact_width(pill_width);
        crate::win32::set_compact_mode(true);
        if let Some(hwnd) = self.hwnd {
            cx.spawn(async move |this, cx| {
                // Resize outside the entity update so GPUI's resize callback can
                // refresh the viewport size instead of failing re-entrantly.
                cx.background_executor()
                    .timer(Duration::from_millis(1))
                    .await;
                crate::win32::apply_window_rect_hwnd(
                    hwnd,
                    None,
                    None,
                    pill_width,
                    COMPACT_HEIGHT,
                    COMPACT_MARGIN,
                );
                let _ = this.update(cx, |_this, cx| cx.notify());
            })
            .detach();
        }
        window.focus(&self.overlay_focus, cx);
        cx.notify();
    }

    fn expand_from_pill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.compact {
            return;
        }
        let result = self.store().set_window_compact(false);
        let mut persist_error = None;
        if let Err(error) = result {
            let read_only = self.store().read_only;
            if !read_only {
                self.error = Some(self.localize_error(&error));
                cx.notify();
                return;
            }
            // In read-only mode the expanded size cannot be persisted, but we
            // still let the user leave the pill and keep the reason visible.
            persist_error = Some(strings(self.lang).read_only.to_string());
        }
        self.error = persist_error;
        let bounds = self.store().data.settings.window_bounds;
        let width = bounds.width.max(290);
        let height = bounds.height.max(300);
        self.resize_to_expanded_async(cx, bounds, width, height);
        window.focus(&self.overlay_focus, cx);
        cx.notify();
    }

    /// Restores the expanded window size/position outside the current entity
    /// update so GPUI's resize callback can refresh the viewport afterwards.
    fn resize_to_expanded_async(
        &mut self,
        cx: &mut Context<Self>,
        bounds: WindowBounds,
        width: u32,
        height: u32,
    ) {
        self.bounds_save_generation = self.bounds_save_generation.wrapping_add(1);
        self.bounds_save_task = None;
        if let Some(hwnd) = self.hwnd {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(1))
                    .await;
                crate::win32::set_compact_mode(false);
                crate::win32::apply_window_rect_hwnd(
                    hwnd,
                    bounds.x,
                    bounds.y,
                    width,
                    height,
                    EXPANDED_MARGIN,
                );
                let _ = this.update_in(cx, |this, window, cx| {
                    this.compact = false;
                    this.expanded_size = (width as f32, height as f32);
                    if this.pending_new_task {
                        this.pending_new_task = false;
                        this.open_editor(None, None, window, cx);
                    }
                    cx.notify();
                });
            })
            .detach();
        } else {
            self.compact = false;
            self.pending_new_task = false;
            self.expanded_size = (width as f32, height as f32);
        }
    }

    fn set_window_mode(&mut self, mode: WindowMode, cx: &mut Context<Self>) {
        if self.store().settings().window_mode == mode {
            // Native check menu items flip themselves on activation; rebuild the
            // menu so clicking the already active mode leaves the checkmark intact.
            let autostart = self.store().settings().autostart;
            if let Some(tray) = self.tray.as_mut() {
                let _ = tray.refresh_menu(self.lang, self.pinned, autostart, mode);
            }
            cx.notify();
            return;
        }
        let target_pinned = mode == WindowMode::Widget;
        let result = self.store().set_window_mode_and_pin(mode, target_pinned);
        if let Err(error) = result {
            self.error = Some(self.localize_error(&error));
            cx.notify();
            return;
        }
        self.error = None;
        self.pinned = target_pinned;
        if let Some(hwnd) = self.hwnd {
            crate::win32::set_always_on_top_hwnd(hwnd, target_pinned);
            match mode {
                WindowMode::Widget => {
                    crate::win32::restore_if_maximized_hwnd(hwnd);
                    if self.tray_active {
                        crate::win32::hide_from_taskbar_hwnd(hwnd);
                    }
                }
                WindowMode::Standard => crate::win32::show_in_taskbar_hwnd(hwnd),
            }
            crate::win32::ensure_round_corners_hwnd(hwnd);
        }
        if mode == WindowMode::Standard && self.compact {
            let bounds = self.store().data.settings.window_bounds;
            let width = bounds.width.max(290);
            let height = bounds.height.max(300);
            self.resize_to_expanded_async(cx, bounds, width, height);
        }
        let autostart = self.store().settings().autostart;
        if let Some(tray) = self.tray.as_mut() {
            let _ = tray.refresh_menu(self.lang, self.pinned, autostart, mode);
        }
        cx.notify();
    }

    fn place_window(&mut self, anchor: WindowAnchor, window: &mut Window, cx: &mut Context<Self>) {
        let (width, height) = logical_client_size(window).unwrap_or(self.expanded_size);
        let Some((x, y)) = crate::win32::move_to_anchor(
            window,
            anchor,
            width.round() as i32,
            height.round() as i32,
            16,
        ) else {
            self.error = Some(strings(self.lang).window_move_failed.to_string());
            cx.notify();
            return;
        };
        if !self.store().read_only {
            let _ = self.store().set_window_geometry(
                x,
                y,
                width.round().max(290.0) as u32,
                height.round().max(300.0) as u32,
            );
        }
        self.expanded_size = (width, height);
        self.error = None;
        cx.notify();
    }

    fn set_day_start_hour(&mut self, hour: u8, cx: &mut Context<Self>) {
        let previous_today = self.store().today;
        let result = self.store().set_day_start_hour(hour);
        if let Err(error) = result {
            self.error = Some(self.localize_error(&error));
            cx.notify();
            return;
        }
        if self.store().today != previous_today {
            self.sync_after_rollover(previous_today);
        }
        self.error = None;
        cx.notify();
    }

    fn refresh_system_accent(&mut self) {
        self.system_accent = crate::win32::system_accent_color();
    }

    fn cancel_pending_accent(&mut self) {
        self.accent_save_generation = self.accent_save_generation.wrapping_add(1);
        self.pending_accent = None;
    }

    fn flush_pending_accent(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.accent_save_generation = self.accent_save_generation.wrapping_add(1);
        let Some(color) = self.pending_accent.take() else {
            return false;
        };
        let result = self.store().set_accent_color(color);
        if let Err(error) = result {
            self.error = Some(self.localize_error(&error));
            self.sync_active_accent_picker(window, cx);
            self.sync_component_theme(cx);
            true
        } else {
            false
        }
    }

    fn current_palette(&self) -> Palette {
        let store = self.store();
        let settings = store.settings();
        let translucent = settings.backdrop == Backdrop::Mica;
        let accent = self
            .pending_accent
            .clone()
            .unwrap_or_else(|| settings.accent_color.clone());
        Palette::custom(self.dark, translucent, &accent, settings.theme_preset)
    }

    fn sync_component_theme(&self, cx: &mut Context<Self>) {
        sync_component_theme(cx, self.current_palette());
    }

    fn sync_day_start_select(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.store().settings().day_start_hour.min(6) as usize;
        self.day_start_select.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::new(index)), window, cx);
        });
    }

    fn sync_quiet_hour_selects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (start, end) = {
            let store = self.store();
            (
                store.settings().quiet_hours_start.min(23) as usize,
                store.settings().quiet_hours_end.min(23) as usize,
            )
        };
        self.quiet_start_select.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::new(start)), window, cx);
        });
        self.quiet_end_select.update(cx, |state, cx| {
            state.set_selected_index(Some(IndexPath::new(end)), window, cx);
        });
    }

    fn sync_accent_picker_for(
        &mut self,
        theme_dark: bool,
        color: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let color = hex_color(&effective_accent_hex(theme_dark, color));
        self.accent_picker.update(cx, |state, cx| {
            state.set_value(color, window, cx);
        });
    }

    fn sync_active_accent_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let stored = self.store().settings().accent_color.clone();
        self.sync_accent_picker_for(self.dark, &stored, window, cx);
    }

    fn set_accent_color(&mut self, color: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_pending_accent();
        let result = self.store().set_accent_color(color.to_string());
        if let Err(error) = result {
            self.error = Some(self.localize_error(&error));
            let stored = self.store().settings().accent_color.clone();
            self.sync_accent_picker_for(self.dark, &stored, window, cx);
            self.sync_component_theme(cx);
            cx.notify();
            return;
        }
        let stored = self.store().settings().accent_color.clone();
        self.sync_accent_picker_for(self.dark, &stored, window, cx);
        self.sync_component_theme(cx);
        self.error = None;
        cx.notify();
    }

    fn apply_picker_accent(
        &mut self,
        color: gpui::Hsla,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store().read_only {
            self.error = Some(strings(self.lang).read_only.to_string());
            let stored = self.store().settings().accent_color.clone();
            self.sync_accent_picker_for(self.dark, &stored, window, cx);
            cx.notify();
            return;
        }
        let hex = hsla_to_hex_rgb(color);
        let current = match &self.pending_accent {
            Some(pending) => pending.clone(),
            None => effective_accent_hex(self.dark, &self.store().settings().accent_color)
                .to_ascii_lowercase(),
        };
        if hex == current {
            return;
        }
        self.pending_accent = Some(hex.clone());
        self.sync_component_theme(cx);
        let generation = self.accent_save_generation.wrapping_add(1);
        self.accent_save_generation = generation;
        self.error = None;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.accent_save_generation != generation {
                    return;
                }
                this.flush_pending_accent(window, cx);
                this.sync_component_theme(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn update_settings(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        let result = self.store().update_settings(change);
        match result {
            Ok(()) => {
                self.error = None;
                self.after_settings_changed(cx);
            }
            Err(error) => {
                self.error = Some(self.localize_error(&error));
            }
        }
        cx.notify();
    }

    fn after_settings_changed(&mut self, cx: &mut Context<Self>) {
        let pill_width = self.store().settings().pill_size.width();
        crate::win32::set_compact_width(pill_width);
        self.sync_component_theme(cx);
    }

    fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if matches!(self.update_state, Some(UpdateUiState::Checking)) {
            return;
        }
        self.update_state = Some(UpdateUiState::Checking);
        cx.notify();
        let current = env!("CARGO_PKG_VERSION").to_string();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::updates::check_for_update(&current) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.update_state = Some(match result {
                    Ok(crate::updates::UpdateStatus::UpToDate) => UpdateUiState::UpToDate,
                    Ok(crate::updates::UpdateStatus::Available { version, url }) => {
                        this.update_dismissed = false;
                        UpdateUiState::Available { version, url }
                    }
                    Err(error) => {
                        eprintln!("[updates] {error}");
                        UpdateUiState::Failed
                    }
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn set_check_updates(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let result = self
            .store()
            .update_settings(|settings| settings.check_updates = enabled);
        match result {
            Ok(()) => {
                self.error = None;
                if enabled && self.update_state.is_none() {
                    self.start_update_check(cx);
                }
            }
            Err(error) => {
                self.error = Some(self.localize_error(&error));
            }
        }
        cx.notify();
    }

    fn open_update_url(&mut self, url: String, cx: &mut Context<Self>) {
        match crate::updates::open_url(&url) {
            Ok(()) => self.error = None,
            Err(_) => self.error = Some(strings(self.lang).update_open_failed.to_string()),
        }
        cx.notify();
    }

    fn set_notifications_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let result = self.store().set_notifications_enabled(enabled);
        if let Err(error) = result {
            self.error = Some(self.localize_error(&error));
            cx.notify();
            return;
        }
        self.error = None;
        cx.notify();
    }

    fn open_data_folder(&mut self, cx: &mut Context<Self>) {
        let result = std::process::Command::new("explorer")
            .arg(&self.store().paths.data_dir)
            .spawn();
        match result {
            Ok(_) => self.error = None,
            Err(error) => {
                self.error =
                    Some(self.localize_error(&format!("could not open data folder: {error}")));
            }
        }
        cx.notify();
    }

    fn open_tag_draft(
        &mut self,
        tag_id: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing = tag_id.and_then(|id| self.store().data.tag(id).cloned());
        if tag_id.is_some() && existing.is_none() {
            self.error = Some(strings(self.lang).tag_not_found.to_string());
            cx.notify();
            return;
        }
        let name_value = existing
            .as_ref()
            .map(|tag| tag.name.clone())
            .unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(strings(self.lang).tag_name)
                .default_value(name_value)
        });
        let subscription = cx.subscribe_in(
            &name,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    if let Some(draft) = this.tag_draft.as_mut() {
                        draft.confirm_delete = false;
                    }
                    this.error = None;
                    cx.notify();
                }
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => {
                    cx.defer_in(window, |this, window, cx| this.save_tag_draft(window, cx));
                }
                _ => {}
            },
        );
        name.update(cx, |state, cx| state.focus(window, cx));
        self.tag_draft = Some(TagDraft {
            tag_id,
            name,
            icon: existing
                .as_ref()
                .map(|tag| tag.icon.clone())
                .unwrap_or_else(|| "tag".to_string()),
            color: existing
                .as_ref()
                .map(|tag| tag.color.clone())
                .unwrap_or_else(|| "gray".to_string()),
            confirm_delete: false,
            _subscription: subscription,
        });
        self.error = None;
        cx.notify();
    }

    fn save_tag_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.tag_draft.as_ref() else {
            return;
        };
        let name = draft.name.read(cx).value().trim().to_string();
        let icon = draft.icon.clone();
        let color = draft.color.clone();
        let tag_id = draft.tag_id;
        let result = if let Some(id) = tag_id {
            self.store()
                .update_tag(id, &name, &icon, &color)
                .map(|_| ())
        } else {
            self.store().create_tag(&name, &icon, &color).map(|_| ())
        };
        match result {
            Ok(()) => {
                self.tag_draft = None;
                self.error = None;
                window.focus(&self.overlay_focus, cx);
            }
            Err(error) => {
                self.error = Some(self.localize_error(&error));
            }
        }
        cx.notify();
    }

    fn delete_tag_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.tag_draft.as_mut() else {
            return;
        };
        let Some(tag_id) = draft.tag_id else {
            return;
        };
        if !draft.confirm_delete {
            draft.confirm_delete = true;
            cx.notify();
            return;
        }
        let result = self.store().delete_tag(tag_id);
        match result {
            Ok(()) => {
                self.tag_draft = None;
                if self.all_tag == TagFilter::Tag(tag_id) {
                    self.all_tag = TagFilter::All;
                }
                self.error = None;
                window.focus(&self.overlay_focus, cx);
            }
            Err(error) => {
                self.error = Some(self.localize_error(&error));
            }
        }
        cx.notify();
    }

    fn set_autostart(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let previous = self.store().settings().autostart;
        let read_only = self.store().read_only;
        if read_only {
            if let Some(tray) = self.tray.as_ref() {
                tray.set_autostart(previous);
            }
            self.error = Some(strings(self.lang).read_only.to_string());
            cx.notify();
            return;
        }
        if let Err(error) = crate::autostart::sync(enabled) {
            if let Some(tray) = self.tray.as_ref() {
                tray.set_autostart(previous);
            }
            self.error = Some(self.localize_error(&error));
            cx.notify();
            return;
        }
        let result = self.store().set_autostart(enabled);
        if let Err(error) = result {
            let _ = crate::autostart::sync(previous);
            if let Some(tray) = self.tray.as_ref() {
                tray.set_autostart(previous);
            }
            self.error = Some(self.localize_error(&error));
            cx.notify();
            return;
        }
        if let Some(tray) = self.tray.as_ref() {
            tray.set_autostart(enabled);
        }
        self.error = None;
        cx.notify();
    }

    fn toggle_autostart(&mut self, cx: &mut Context<Self>) {
        let next = !self.store().settings().autostart;
        self.set_autostart(next, cx);
    }

    fn apply_shortcut(&mut self, cx: &mut Context<Self>) {
        if self.store().read_only {
            self.error = Some(strings(self.lang).read_only.to_string());
            cx.notify();
            return;
        }
        let raw = self.shortcut_input.read(cx).value().trim().to_string();
        let current = self.store().settings().global_shortcut.clone();
        let Some(new_hotkey) = crate::tray::parse_hotkey(&raw) else {
            self.error = Some(strings(self.lang).shortcut_invalid.to_string());
            cx.notify();
            return;
        };
        let new_id = new_hotkey.id();
        let active_id = self.hotkey_id.load(Ordering::SeqCst);
        if new_id == active_id {
            if raw != current {
                let result = self.store().set_global_shortcut(raw);
                if let Err(error) = result {
                    self.error = Some(self.localize_error(&error));
                } else {
                    self.error = None;
                }
            } else {
                self.error = None;
            }
            cx.notify();
            return;
        }

        if self.hotkey_manager.is_none() {
            match global_hotkey::GlobalHotKeyManager::new() {
                Ok(manager) => self.hotkey_manager = Some(manager),
                Err(error) => {
                    self.error = Some(
                        self.localize_error(&format!("global shortcuts unavailable: {error}")),
                    );
                    cx.notify();
                    return;
                }
            }
        }
        let manager = self
            .hotkey_manager
            .as_ref()
            .expect("hotkey manager initialized");
        if let Err(error) = manager.register(new_hotkey) {
            self.error =
                Some(self.localize_error(&format!("could not register global shortcut: {error}")));
            cx.notify();
            return;
        }

        let previous =
            crate::tray::parse_hotkey(&current).filter(|previous| previous.id() != new_id);
        if active_id != NO_HOTKEY
            && let Some(previous) = previous
        {
            let _ = manager.unregister(previous);
        }
        let result = self.store().set_global_shortcut(raw);
        if let Err(error) = result {
            let _ = manager.unregister(new_hotkey);
            if active_id != NO_HOTKEY
                && let Some(previous) = previous
            {
                let _ = manager.register(previous);
            }
            self.error = Some(self.localize_error(&error));
            cx.notify();
            return;
        }

        self.hotkey_id.store(new_id, Ordering::SeqCst);
        self.store().warnings.retain(|warning| {
            !(warning.contains("global shortcut")
                || warning.contains("global shortcuts")
                || warning.contains("hotkey"))
        });
        self.error = None;
        cx.notify();
    }

    fn handle_platform_action(
        &mut self,
        action: PlatformAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            PlatformAction::Menu(id) => match id.as_str() {
                "toggle_always_on_top" => self.toggle_pin(cx),
                "toggle_autostart" => self.toggle_autostart(cx),
                "mode_widget" => self.set_window_mode(WindowMode::Widget, cx),
                "mode_window" => self.set_window_mode(WindowMode::Standard, cx),
                _ => {}
            },
            PlatformAction::NewTask => self.start_new_task_from_tray(window, cx),
        }
    }

    fn start_new_task_from_tray(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings_open {
            self.settings_open = false;
            self.tag_draft = None;
            self.flush_pending_accent(window, cx);
        }
        if self.postpone.is_some() {
            self.postpone = None;
        }
        if self.editor.is_some() {
            // Never replace an editor with unsaved changes.
            return;
        }
        if self.compact {
            self.pending_new_task = true;
            self.expand_from_pill(window, cx);
        } else {
            self.open_editor(None, None, window, cx);
        }
    }

    fn close_requested(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_pending_accent(window, cx);
        if self.tray_active
            && self.store().settings().close_to_tray
            && let Some(hwnd) = self.hwnd
        {
            self.capture_window_layout(window);
            crate::win32::hide_hwnd(hwnd);
            return;
        }
        self.close_window(window, cx);
    }

    fn set_backdrop(&mut self, backdrop: Backdrop, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.store().set_backdrop(backdrop);
        if let Err(error) = result {
            let message = self.localize_error(&error);
            self.error = Some(message);
            cx.notify();
            return;
        }
        let stored = self.store().settings().backdrop;
        window.set_background_appearance(crate::theme::window_background_appearance(stored));
        self.sync_component_theme(cx);
        self.error = None;
        cx.notify();
    }

    fn toggle_selected_view(
        &mut self,
        view: MainView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.view = view;
        self.clear_selection();
        self.context_menu = None;
        self.previous_focus = None;
        window.focus(&self.overlay_focus, cx);
        self.task_scroll.set_offset(point(px(0.), px(0.)));
        if view == MainView::Calendar {
            self.calendar_month = first_of_month(self.calendar_date);
        }
        self.quick_today.update(cx, |state, cx| {
            state.set_placeholder(strings(self.lang).quick_today, window, cx);
        });
        self.quick_tomorrow.update(cx, |state, cx| {
            state.set_placeholder(strings(self.lang).quick_tomorrow, window, cx);
        });
        self.error = None;
        cx.notify();
    }
}

impl Render for DayLedgeApp {
    #[allow(refining_impl_trait)]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !cx.has_active_drag() {
            self.clear_drag_state();
        }
        let current_today = self.store().today;
        if self.last_known_today != current_today {
            let previous = self.last_known_today;
            self.last_known_today = current_today;
            self.sync_after_rollover(previous);
        }
        if !self.selection.is_empty() {
            self.prune_selection();
        }
        let p = self.current_palette();
        let s = strings(self.lang);
        if self.compact {
            set_tooltips_suppressed(false);
            return self.render_compact_pill(p, s, cx).into_any_element();
        }
        let today = self.store().today;
        let tomorrow = self.store().tomorrow();
        let today_day = self.filter_hidden_day(self.store().today_view());
        let (date, day) = match self.view {
            MainView::Today | MainView::All | MainView::Statistics => {
                (today, self.display_day(today_day.clone()))
            }
            MainView::Tomorrow => (tomorrow, self.visible_day(tomorrow)),
            MainView::Calendar => (self.calendar_date, self.visible_day(self.calendar_date)),
        };

        let mut root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.app_bg)
            .text_color(p.text_primary)
            .border_1()
            .border_color(p.border_subtle)
            .overflow_hidden()
            .child({
                set_tooltips_suppressed(
                    self.editor.is_some() || self.context_menu.is_some() || self.settings_open,
                );
                self.render_titlebar(&today_day, p, s, cx)
            });
        if self.settings_open {
            set_tooltips_suppressed(false);
            root = root.child(self.render_settings(p, s, cx));
        } else {
            set_tooltips_suppressed(self.editor.is_some() || self.context_menu.is_some());
            root = root.child(self.render_nav(p, s, cx));
            if !self.update_dismissed
                && matches!(self.update_state, Some(UpdateUiState::Available { .. }))
            {
                root = root.child(self.render_update_banner(p, s, cx));
            }
            root = root.child(self.render_content(date, &day, p, s, cx));
            set_tooltips_suppressed(false);
        }

        if !self.selection.is_empty() {
            root = root.child(self.render_selection_bar(p, s, cx));
        }
        if !self.pending_deletes.is_empty() || !self.skip_toasts.is_empty() {
            root = root.child(self.render_toasts(p, s, cx));
        }
        if let Some(editor) = self.editor.as_ref() {
            root = root.child(deferred(self.render_editor(editor, p, s, window, cx)).priority(10));
        }
        if self.context_menu.is_some() {
            root = root.child(deferred(self.render_context_menu(p, s, cx)).priority(30));
        }
        if let Some(state) = self.postpone.as_ref() {
            root = root.child(deferred(self.render_postpone(state, p, s, window, cx)).priority(40));
        }

        root.into_any_element()
    }
}

impl DayLedgeApp {
    fn render_compact_pill(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let day = self.filter_hidden_day(self.store().today_view());
        let pill_content = self.store().settings().pill_content;
        let click_action = self.store().settings().pill_click_action;
        let next_title = day
            .tasks
            .iter()
            .find(|item| !item.completed)
            .map(|item| item.task.title.clone());
        let progress_text = format!("{}/{}", day.completed_count, day.total_count);
        let aria_label = next_title
            .clone()
            .map(|title| format!("{progress_text} · {title}"))
            .unwrap_or_else(|| format!("{progress_text} {}", s.compact_done));
        let content = div()
            .id("compact-content")
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(5.));
        let content = match pill_content {
            PillContent::Progress => content
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(progress_text),
                )
                .child(
                    div()
                        .relative()
                        .top(px(-2.))
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(p.text_tertiary)
                        .child(s.compact_done),
                ),
            PillContent::NextTask => content.child(
                div()
                    .min_w_0()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_ellipsis()
                    .when(next_title.is_none(), |el| el.text_color(p.text_tertiary))
                    .child(
                        next_title
                            .clone()
                            .unwrap_or_else(|| s.compact_done.to_string()),
                    ),
            ),
            PillContent::Both => content
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(progress_text),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(11.5))
                        .text_color(p.text_secondary)
                        .text_ellipsis()
                        .child(
                            next_title
                                .clone()
                                .unwrap_or_else(|| s.compact_done.to_string()),
                        ),
                ),
        };
        let content = match click_action {
            PillClickAction::Expand => content
                .role(Role::Button)
                .tab_index(0)
                .focus_visible(move |style| style.bg(p.card_hover))
                .aria_label(aria_label)
                .cursor_pointer()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.expand_from_pill(window, cx);
                })),
            PillClickAction::CompleteNext => content
                .role(Role::Button)
                .tab_index(0)
                .focus_visible(move |style| style.bg(p.card_hover))
                .aria_label(aria_label)
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.complete_next_from_pill(cx))),
            PillClickAction::None => content.window_control_area(WindowControlArea::Drag),
        };
        div()
            .id("compact-pill")
            .size_full()
            .flex()
            .items_center()
            .gap(px(4.))
            .pl(px(6.))
            .pr(px(4.))
            .bg(p.app_bg)
            .text_color(p.text_primary)
            .border_1()
            .border_color(p.border_subtle)
            .overflow_hidden()
            .child(
                div()
                    .id("compact-drag")
                    .window_control_area(WindowControlArea::Drag)
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(22.))
                    .h_full()
                    .child(
                        div()
                            .size(px(18.))
                            .rounded(px(5.))
                            .bg(p.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(IconName::Check)
                                    .size(px(11.))
                                    .text_color(p.accent_text),
                            ),
                    ),
            )
            .child(content)
            .child(
                // No tooltip here: GPUI tooltips render inside the window and
                // would be clipped by the compact pill's 32 px height.
                div()
                    .id("expand-pill")
                    .role(Role::Button)
                    .tab_index(0)
                    .focus_visible(move |style| style.bg(p.card_hover))
                    .aria_label(s.expand_pill)
                    .flex_none()
                    .w(px(24.))
                    .h(px(22.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |el| el.bg(p.card_active))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.expand_from_pill(window, cx);
                    }))
                    .child(
                        Icon::new(IconName::ChevronUp)
                            .size(px(13.))
                            .text_color(p.text_secondary),
                    ),
            )
    }

    fn complete_next_from_pill(&mut self, cx: &mut Context<Self>) {
        self.store().refresh_today();
        if self.store().read_only {
            self.error = Some(strings(self.lang).read_only.to_string());
            cx.notify();
            return;
        }
        let today = self.store().today;
        let Some(item) = self
            .visible_day(today)
            .tasks
            .into_iter()
            .find(|item| !item.completed)
        else {
            cx.notify();
            return;
        };
        let result = self.store().toggle_task(item.task.id, today);
        match result {
            Ok(_) => self.error = None,
            Err(error) => self.error = Some(self.localize_error(&error)),
        }
        cx.notify();
    }

    fn render_titlebar(
        &self,
        day: &DayView,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let close_label = if self.tray_active && self.store().settings().close_to_tray {
            s.hide_to_tray
        } else {
            s.close
        };
        let widget_mode = self.store().settings().window_mode == WindowMode::Widget;
        div()
            .id("titlebar")
            .h(px(34.))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .pl(px(10.))
            .pr(px(5.))
            .child(
                div()
                    .id("brand-drag")
                    .window_control_area(WindowControlArea::Drag)
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .child(
                        div()
                            .size(px(16.))
                            .rounded(px(4.))
                            .bg(p.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(IconName::Check)
                                    .size(px(10.))
                                    .text_color(p.accent_text),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(s.app_name),
                    )
                    .child(with_tooltip(
                        div()
                            .id("title-progress")
                            .h(px(18.))
                            .px(px(6.))
                            .rounded(px(999.))
                            .bg(p.card)
                            .text_size(px(11.))
                            .text_color(p.text_secondary)
                            .flex()
                            .items_center()
                            .child(format!("{} / {}", day.completed_count, day.total_count)),
                        progress_tooltip(self.lang, day.completed_count, day.total_count),
                    )),
            )
            .child(
                div()
                    .id("titlebar-drag")
                    .flex_1()
                    .self_stretch()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .child(icon_toggle_button(
                        "pin-window",
                        IconName::Pin,
                        s.pin,
                        self.pinned,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.toggle_pin(cx);
                        }),
                    ))
                    .when(widget_mode, |el| {
                        el.child(icon_button(
                            "collapse-window",
                            IconName::ChevronDown,
                            s.collapse_to_pill,
                            p,
                            cx.listener(|this, _, window, cx| {
                                this.collapse_to_pill(window, cx);
                            }),
                        ))
                    })
                    .child(icon_button(
                        "open-settings",
                        IconName::Settings,
                        s.settings,
                        p,
                        cx.listener(|this, _, window, cx| {
                            if this.settings_open {
                                this.close_settings(window, cx);
                            } else {
                                this.open_settings(window, cx);
                            }
                        }),
                    ))
                    .child(icon_button(
                        "close-window",
                        IconName::X,
                        close_label,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.close_requested(window, cx);
                        }),
                    )),
            )
    }

    fn render_nav(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let today_day = self.filter_hidden_day(self.store().today_view());
        let remaining = today_day
            .total_count
            .saturating_sub(today_day.completed_count);
        div()
            .h(px(38.))
            .flex_none()
            .flex()
            .items_stretch()
            .gap(px(1.))
            .px(px(4.))
            .border_b_1()
            .border_color(p.border_subtle)
            .child(self.nav_tab("today", s.today, MainView::Today, Some(remaining), p, cx))
            .child(self.nav_tab("tomorrow", s.tomorrow, MainView::Tomorrow, None, p, cx))
            .child(self.nav_tab("calendar", s.calendar, MainView::Calendar, None, p, cx))
            .child(self.nav_tab("all", s.all, MainView::All, None, p, cx))
            .child(self.nav_tab("stats", s.stats, MainView::Statistics, None, p, cx))
    }

    fn nav_tab(
        &self,
        id: &'static str,
        label: &'static str,
        view: MainView,
        badge: Option<u32>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.view == view;
        div()
            .id(id)
            .role(Role::Tab)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_selected(active)
            .aria_label(label)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .px(px(5.))
            .border_b_2()
            .border_color(if active { p.accent } else { p.app_bg })
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .text_color(if active {
                p.text_primary
            } else {
                p.text_secondary
            })
            .hover(move |el| el.text_color(p.text_primary))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_selected_view(view, window, cx);
            }))
            .child(label)
            .when_some(badge.filter(|count| *count > 0), |el, count| {
                el.child(with_tooltip(
                    div()
                        .id(format!("{id}-badge"))
                        .min_w(px(18.))
                        .h(px(18.))
                        .px(px(4.))
                        .rounded(px(999.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(if active {
                            p.accent.opacity(0.18)
                        } else {
                            p.card
                        })
                        .text_size(px(10.5))
                        .text_color(if active { p.accent } else { p.text_secondary })
                        .child(count.to_string()),
                    remaining_tooltip(self.lang, count),
                ))
            })
    }

    fn render_content(
        &self,
        date: NaiveDate,
        day: &DayView,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.view {
            MainView::Today | MainView::Tomorrow => {
                self.render_day_view(date, day, p, s, cx).into_any_element()
            }
            MainView::Calendar => self.render_calendar(p, s, cx).into_any_element(),
            MainView::All => self.render_all_tasks(p, s, cx).into_any_element(),
            MainView::Statistics => self.render_stats(p, s, cx).into_any_element(),
        }
    }

    fn render_day_view(
        &self,
        date: NaiveDate,
        day: &DayView,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_future = date > self.store().today;
        let all_done = day.total_count > 0 && day.completed_count == day.total_count;
        let mut list = div()
            .id(format!("task-scroll-{date}"))
            .size_full()
            .flex()
            .flex_col()
            .gap_1()
            .px_2()
            .pb(if self.selection.is_empty() {
                px(2.)
            } else {
                px(54.)
            })
            .bg(p.app_bg)
            .relative()
            .track_scroll(&self.task_scroll)
            .overflow_y_scroll()
            .on_drag_move::<Uuid>(
                cx.listener(|this, event: &DragMoveEvent<Uuid>, _window, cx| {
                    let autoscroll = if event.bounds.contains(&event.event.position) {
                        let pointer_y = f32::from(event.event.position.y);
                        let top = f32::from(event.bounds.origin.y);
                        let bottom = top + f32::from(event.bounds.size.height);
                        if pointer_y < top + 42.0 {
                            -1.0
                        } else if pointer_y > bottom - 42.0 {
                            1.0
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    if this.drag_autoscroll != autoscroll {
                        this.drag_autoscroll = autoscroll;
                        cx.notify();
                    }
                }),
            );

        if day.tasks.is_empty() && !all_done {
            list = list.child(empty_state(
                p,
                IconName::ListTodo,
                if is_future {
                    s.empty_tomorrow_title
                } else {
                    s.empty_today_title
                },
                if is_future {
                    s.empty_tomorrow_body
                } else {
                    s.empty_today_body
                },
            ));
        } else {
            if all_done {
                list = list.child(
                    div()
                        .mx_1()
                        .px(px(9.))
                        .py(px(6.))
                        .rounded(px(4.))
                        .bg(p.accent.opacity(0.10))
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(
                            div()
                                .flex_none()
                                .size(px(18.))
                                .rounded(px(5.))
                                .bg(p.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::new(IconName::Check)
                                        .size(px(12.))
                                        .text_color(p.accent_text),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.text_secondary)
                                .child(if is_future {
                                    s.all_done_tomorrow
                                } else {
                                    s.all_done_today
                                }),
                        ),
                );
            }
            for (index, item) in day.tasks.iter().enumerate() {
                list = list.child(self.render_task_row(item, index, date, p, s, cx));
            }
        }

        let list = div()
            .flex_1()
            .min_h_0()
            .relative()
            .child(list)
            .vertical_scrollbar(&self.task_scroll);
        div()
            .flex_1()
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .pt_2()
                    .pb_2()
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_ellipsis()
                            .child(format_long_date_with(
                                date,
                                self.lang,
                                self.store().settings().date_format,
                            )),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .text_color(p.text_tertiary)
                            .child(format_progress(
                                day.completed_count as usize,
                                day.total_count as usize,
                                self.lang,
                            )),
                    ),
            )
            .child(self.render_quick_add(p, s, cx))
            .child(list)
            .when_some(self.error.clone(), |el, error| {
                el.child(
                    div()
                        .mx_2()
                        .mb_2()
                        .child(error_banner("day-error", error, p)),
                )
            })
    }

    fn render_stats(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let _ = cx;
        let today = self.store().today;
        let first_day = self.store().settings().first_day_of_week;
        let date_format = self.store().settings().date_format;
        let (
            today_stats,
            week_stats,
            month_stats,
            current_streak,
            best_streak,
            heatmap,
            habits,
            tag_counts,
        ) = {
            let store = self.store();
            let data = &store.data;
            let today_stats = crate::stats::today_stats(data, today);
            let (week_start_date, week_end_date) = crate::stats::week_range(today, first_day);
            let week_stats =
                crate::stats::period_stats(data, week_start_date, week_end_date, today);
            let (month_start_date, month_end_date) = crate::stats::month_range(today);
            let (month_stats, tag_counts) =
                crate::stats::period_stats_with_tags(data, month_start_date, month_end_date, today);
            let (current_streak, best_streak) = crate::stats::completion_streaks(data, today);
            let heatmap = crate::stats::heatmap_days(data, today, 16, first_day);
            let habits = crate::stats::habit_streaks(data, today, 5);
            (
                today_stats,
                week_stats,
                month_stats,
                current_streak,
                best_streak,
                heatmap,
                habits,
                tag_counts,
            )
        };
        let tag_rows: Vec<(String, gpui::Hsla, IconName, u32)> = {
            let store = self.store();
            tag_counts
                .into_iter()
                .map(|entry| {
                    let tag = entry.tag_id.and_then(|id| store.data.tag(id));
                    let (name, color, icon_name) = match tag {
                        Some(tag) => (
                            tag.name.clone(),
                            p.tag_color(&tag.color),
                            tag_icon(&tag.icon),
                        ),
                        None => (s.all_no_tag.to_string(), p.text_tertiary, IconName::Tag),
                    };
                    (name, color, icon_name, entry.completed)
                })
                .collect()
        };
        let max_tag_count = tag_rows.iter().map(|row| row.3).max().unwrap_or(0).max(1);
        let has_activity = heatmap.iter().flatten().any(|(_, count)| *count > 0);

        let summary_cards = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(stat_card(
                        s.today,
                        format_completion_percent(today_stats.completed, today_stats.planned),
                        format_progress(
                            today_stats.completed as usize,
                            today_stats.planned as usize,
                            self.lang,
                        ),
                        p,
                    ))
                    .child(stat_card(
                        s.stats_week,
                        format_completion_percent(week_stats.completed, week_stats.planned),
                        format_progress(
                            week_stats.completed as usize,
                            week_stats.planned as usize,
                            self.lang,
                        ),
                        p,
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(stat_card(
                        s.stats_month,
                        format_completion_percent(month_stats.completed, month_stats.planned),
                        format_progress(
                            month_stats.completed as usize,
                            month_stats.planned as usize,
                            self.lang,
                        ),
                        p,
                    ))
                    .child(stat_card(
                        s.stats_streak,
                        format_streak_days(current_streak, self.lang),
                        format!(
                            "{}: {}",
                            s.stats_best_streak,
                            format_streak_days(best_streak, self.lang)
                        ),
                        p,
                    )),
            );

        let mut heatmap_grid = div().flex().gap(px(2.));
        for column in &heatmap {
            let mut col = div().flex().flex_col().gap(px(2.));
            for (date, count) in column {
                let opacity = match *count {
                    0 => 0.0,
                    1 => 0.28,
                    2 => 0.5,
                    3 => 0.75,
                    _ => 1.0,
                };
                let color = if *count == 0 {
                    p.card_hover
                } else {
                    p.accent.opacity(opacity)
                };
                let tooltip = heatmap_day_tooltip(
                    self.lang,
                    &format_long_date_with(*date, self.lang, date_format),
                    *count,
                );
                let cell = div()
                    .id(format!("heatmap-{date}"))
                    .size(px(11.))
                    .rounded(px(2.))
                    .bg(color)
                    .when(*date > today, |el| el.opacity(0.35));
                col = col.child(with_tooltip(cell, tooltip));
            }
            heatmap_grid = heatmap_grid.child(col);
        }
        let legend_square = |value: u32| {
            let color = match value {
                0 => p.card_hover,
                1 => p.accent.opacity(0.28),
                2 => p.accent.opacity(0.5),
                3 => p.accent.opacity(0.75),
                _ => p.accent,
            };
            div().size(px(9.)).rounded(px(2.)).bg(color)
        };
        let heatmap_card = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p_2()
            .rounded(px(6.))
            .border_1()
            .border_color(p.border_subtle)
            .bg(p.card)
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_secondary)
                    .child(s.stats_heatmap),
            )
            .child(heatmap_grid)
            .when(!has_activity, |el| {
                el.child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.text_tertiary)
                        .child(s.stats_heatmap_empty),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(4.))
                    .text_size(px(10.))
                    .text_color(p.text_tertiary)
                    .child(s.stats_less)
                    .child(legend_square(0))
                    .child(legend_square(1))
                    .child(legend_square(2))
                    .child(legend_square(3))
                    .child(legend_square(4))
                    .child(s.stats_more),
            );

        let mut tags_card = div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .p_2()
            .rounded(px(6.))
            .border_1()
            .border_color(p.border_subtle)
            .bg(p.card)
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_secondary)
                    .child(s.stats_tags),
            );
        if tag_rows.is_empty() {
            tags_card = tags_card.child(
                div()
                    .text_size(px(10.5))
                    .text_color(p.text_tertiary)
                    .child(s.stats_tags_empty),
            );
        } else {
            let mut display_rows: Vec<(String, gpui::Hsla, IconName, u32)> =
                tag_rows.iter().take(6).cloned().collect();
            if tag_rows.len() > 6 {
                let other_count: u32 = tag_rows.iter().skip(6).map(|row| row.3).sum();
                display_rows.push((
                    s.stats_other_tags.to_string(),
                    p.text_tertiary,
                    IconName::Tag,
                    other_count,
                ));
            }
            let rows = display_rows
                .into_iter()
                .map(|(name, color, icon_name, count)| {
                    let fraction = (count as f32 / max_tag_count as f32).clamp(0., 1.);
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .size(px(20.))
                                        .rounded(px(4.))
                                        .bg(color.opacity(0.16))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            Icon::new(icon_name).size(px(12.)).text_color(color),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(11.5))
                                        .text_color(p.text_primary)
                                        .text_ellipsis()
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_secondary)
                                        .child(count.to_string()),
                                ),
                        )
                        .child(
                            div()
                                .h(px(3.))
                                .w_full()
                                .rounded(px(999.))
                                .bg(p.card_hover)
                                .child(
                                    div()
                                        .h_full()
                                        .rounded(px(999.))
                                        .w(relative(fraction))
                                        .bg(color),
                                ),
                        )
                });
            tags_card = tags_card.child(div().flex().flex_col().gap(px(7.)).children(rows));
        }

        let mut habits_card = div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .p_2()
            .rounded(px(6.))
            .border_1()
            .border_color(p.border_subtle)
            .bg(p.card)
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_secondary)
                    .child(s.stats_habits),
            );
        if habits.is_empty() {
            habits_card = habits_card.child(
                div()
                    .text_size(px(10.5))
                    .text_color(p.text_tertiary)
                    .child(s.stats_no_habits),
            );
        } else {
            let habit_rows = habits.iter().map(|habit| {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(11.5))
                            .text_color(p.text_primary)
                            .text_ellipsis()
                            .child(habit.title.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if habit.current_streak > 0 {
                                p.accent
                            } else {
                                p.text_tertiary
                            })
                            .child(format_streak_days(habit.current_streak, self.lang)),
                    )
            });
            habits_card =
                habits_card.child(div().flex().flex_col().gap(px(6.)).children(habit_rows));
        }

        div()
            .id("stats-scroll")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            .px(px(12.))
            .pt(px(8.))
            .pb(px(12.))
            .overflow_y_scrollbar()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(s.stats_title),
            )
            .when_some(self.error.clone(), |el, error| {
                el.child(error_banner("stats-error", error, p))
            })
            .child(summary_cards)
            .child(heatmap_card)
            .child(tags_card)
            .child(habits_card)
    }

    fn render_calendar(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let year = self.calendar_month.year();
        let month = self.calendar_month.month();
        let today = self.store().today;
        let marked = {
            let store = self.store();
            calendar_markers(&store.data, year, month, today, &self.hidden)
        };
        let selected = self.calendar_date;
        let date_format = self.store().settings().date_format;
        let first_day = self.store().settings().first_day_of_week;
        let add_label = calendar_add_label_with(selected, self.lang, date_format);
        let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(today);
        let offset = match first_day {
            FirstDayOfWeek::Monday => first.weekday().num_days_from_monday(),
            FirstDayOfWeek::Sunday => first.weekday().num_days_from_sunday(),
        } as i64;
        let days = days_in_month(year, month) as i64;
        let total_cells = ((offset + days + 6) / 7) * 7;
        let start = first - chrono::Duration::days(offset);

        let mut grid = div().flex().flex_col().gap(px(1.));
        for week in 0..(total_cells / 7) {
            let mut row = div().flex().gap(px(1.));
            for slot in 0..7 {
                let date = start + chrono::Duration::days(week * 7 + slot);
                let in_month = date.year() == year && date.month() == month;
                let is_selected = date == selected;
                let is_today = date == today;
                let marker = marked.get(&date).copied();
                let date_label = format_long_date_with(date, self.lang, date_format);
                let cell_label = match marker {
                    Some(CalendarMarker::Done) => format!("{date_label} · {}", s.calendar_all_done),
                    Some(CalendarMarker::Pending) => {
                        format!("{date_label} · {}", s.calendar_has_pending)
                    }
                    Some(CalendarMarker::Upcoming) => {
                        format!("{date_label} · {}", s.calendar_has_tasks)
                    }
                    None => date_label,
                };
                let day_cell = div()
                    .id(format!("calendar-day-{date}"))
                    .role(Role::Button)
                    .tab_index(0)
                    .focus_visible(move |style| style.bg(p.card_hover))
                    .aria_label(cell_label.clone())
                    .aria_toggled(if is_selected {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .flex_1()
                    .h(px(27.))
                    .rounded(px(4.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .when(is_selected, |el| el.bg(p.accent).text_color(p.accent_text))
                    .when(!is_selected && is_today, |el| {
                        el.border_1().border_color(p.accent)
                    })
                    .when(!in_month, |el| el.opacity(0.5))
                    .when(!is_selected, |el| {
                        el.hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_calendar_date(date, cx);
                    }))
                    .child(date.day().to_string())
                    .when_some(marker, |el, marker| {
                        let dot_color = match (is_selected, marker) {
                            (true, CalendarMarker::Done) => p.accent_text.opacity(0.55),
                            (true, CalendarMarker::Pending) => p.accent_text,
                            (true, CalendarMarker::Upcoming) => p.accent_text.opacity(0.65),
                            (false, CalendarMarker::Done) => p.text_tertiary,
                            (false, CalendarMarker::Pending) => p.accent,
                            (false, CalendarMarker::Upcoming) => p.accent.opacity(0.5),
                        };
                        el.child(
                            div()
                                .mt(px(1.))
                                .size(px(3.))
                                .rounded(px(999.))
                                .bg(dot_color),
                        )
                    });
                row = row.child(with_tooltip(day_cell, cell_label));
            }
            grid = grid.child(row);
        }

        let mut weekday_row = div().flex().gap(px(1.)).pt_1().pb(px(2.));
        for day in weekday_order(first_day) {
            weekday_row = weekday_row.child(
                div()
                    .flex_1()
                    .text_center()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_tertiary)
                    .child(weekday_short(day, self.lang)),
            );
        }

        let day = self.visible_day(selected);
        let mut list = div()
            .flex()
            .flex_col()
            .gap_1()
            .pt_1()
            .pb(if self.selection.is_empty() {
                px(2.)
            } else {
                px(54.)
            });
        if day.tasks.is_empty() {
            let all_done = day.total_count > 0 && day.completed_count == day.total_count;
            list =
                list.child(
                    div()
                        .p_3()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .text_size(px(11.))
                        .text_color(if all_done {
                            p.text_secondary
                        } else {
                            p.text_tertiary
                        })
                        .child(
                            div()
                                .size(px(30.))
                                .rounded(px(7.))
                                .bg(if all_done {
                                    p.accent.opacity(0.14)
                                } else {
                                    p.card
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::new(if all_done {
                                        IconName::Check
                                    } else {
                                        IconName::CalendarDays
                                    })
                                    .size(px(15.))
                                    .text_color(if all_done { p.accent } else { p.text_tertiary }),
                                ),
                        )
                        .child(if all_done {
                            s.calendar_all_done
                        } else {
                            s.calendar_empty
                        }),
                );
        } else {
            for (index, item) in day.tasks.iter().enumerate() {
                list = list.child(self.render_task_row(item, index, selected, p, s, cx));
            }
        }

        let page = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .px_2()
            .pb_1()
            .overflow_y_scrollbar()
            .id("calendar-page")
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .pt_1()
                    .pb_1()
                    .child(icon_button(
                        "calendar-prev",
                        IconName::ChevronLeft,
                        s.calendar_prev,
                        p,
                        cx.listener(|this, _, _, cx| this.shift_calendar_month(-1, cx)),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .text_center()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format_month_year(year, month, self.lang)),
                    )
                    .child(icon_button(
                        "calendar-next",
                        IconName::ChevronRight,
                        s.calendar_next,
                        p,
                        cx.listener(|this, _, _, cx| this.shift_calendar_month(1, cx)),
                    ))
                    .child(
                        div()
                            .id("calendar-today")
                            .flex_none()
                            .px_2()
                            .py_1()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(p.border_subtle)
                            .bg(p.card)
                            .text_size(px(10.5))
                            .text_color(p.text_secondary)
                            .cursor_pointer()
                            .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let today = this.store().today;
                                this.select_calendar_date(today, cx);
                            }))
                            .child(s.calendar_today),
                    ),
            )
            .child(weekday_row)
            .child(grid)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .mt_1()
                    .pt_1()
                    .pb_1()
                    .border_t_1()
                    .border_color(p.border_subtle)
                    .child(
                        div()
                            .min_w_0()
                            .text_ellipsis()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_secondary)
                            .child(format_long_date_with(selected, self.lang, date_format)),
                    )
                    .child(with_tooltip(
                        div()
                            .id("calendar-add")
                            .aria_label(add_label.clone())
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .h(px(24.))
                            .px(px(7.))
                            .rounded(px(4.))
                            .text_color(p.text_secondary)
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_editor(None, None, window, cx);
                            }))
                            .child(
                                Icon::new(IconName::Plus)
                                    .size(px(13.))
                                    .text_color(p.text_secondary),
                            )
                            .child(s.calendar_add),
                        add_label,
                    )),
            )
            .child(list);

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(page)
            .when_some(self.error.clone(), |el, error| {
                el.child(div().m_1().child(error_banner("calendar-error", error, p)))
            })
    }

    fn render_all_tasks(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let all_visible = self.visible_all_tasks();
        let total_tasks = all_visible.len();
        let query = self.all_search.read(cx).value();
        let has_active_filters = !query.trim().is_empty()
            || self.all_status != AllStatusFilter::All
            || self.all_important_only
            || self.all_tag != TagFilter::All;
        let tasks = filter_all_tasks(
            all_visible,
            &query,
            self.all_status,
            self.all_important_only,
            self.all_tag,
        );

        let mut list = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .pr(px(1.))
            .pb(if self.selection.is_empty() {
                px(0.)
            } else {
                px(54.)
            })
            .overflow_y_scrollbar()
            .id("all-scroll");
        if tasks.is_empty() {
            if total_tasks == 0 {
                list = list.child(empty_state(
                    p,
                    IconName::List,
                    s.all_empty_title,
                    s.all_empty_body,
                ));
            } else {
                list = list.child(
                    div()
                        .p_3()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .text_size(px(11.))
                        .text_color(p.text_tertiary)
                        .child(
                            div()
                                .size(px(34.))
                                .rounded(px(8.))
                                .bg(p.card)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::new(IconName::Search)
                                        .size(px(17.))
                                        .text_color(p.text_tertiary),
                                ),
                        )
                        .child(s.all_no_results)
                        .when(has_active_filters, |el| {
                            el.child(
                                div()
                                    .id("all-clear-filters")
                                    .role(Role::Button)
                                    .tab_index(0)
                                    .focus_visible(move |style| style.bg(p.card_hover))
                                    .px_2()
                                    .py_1()
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(p.border_subtle)
                                    .bg(p.card)
                                    .text_color(p.text_secondary)
                                    .cursor_pointer()
                                    .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.clear_all_filters(window, cx);
                                    }))
                                    .child(s.all_clear_filters),
                            )
                        }),
                );
            }
        } else {
            for task in &tasks {
                list = list.child(self.render_all_task_row(task, p, s, cx));
            }
        }

        let filters = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .id("all-status-filter")
                    .role(Role::Group)
                    .aria_label(s.all_status_filter)
                    .flex()
                    .child(
                        segmented_group(p)
                            .child(segmented_button(
                                "all-filter-all",
                                s.all_filter_all,
                                self.all_status == AllStatusFilter::All,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.all_status = AllStatusFilter::All;
                                    cx.notify();
                                }),
                            ))
                            .child(segmented_button(
                                "all-filter-active",
                                s.all_filter_active,
                                self.all_status == AllStatusFilter::Active,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.all_status = AllStatusFilter::Active;
                                    cx.notify();
                                }),
                            ))
                            .child(segmented_button(
                                "all-filter-archived",
                                s.all_archived,
                                self.all_status == AllStatusFilter::Archived,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.all_status = AllStatusFilter::Archived;
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(filter_pill_button(
                "all-filter-important",
                s.all_filter_important,
                self.all_important_only,
                p,
                cx.listener(|this, _, _, cx| {
                    this.all_important_only = !this.all_important_only;
                    cx.notify();
                }),
            ));
        let tags = self.store().data.tags.clone();

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .px(px(12.))
            .pt(px(8.))
            .pb(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .px(px(1.))
                    .pb(px(7.))
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(s.all_title),
                    )
                    .child(
                        div()
                            .id("all-new-task")
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .h(px(26.))
                            .px(px(8.))
                            .rounded(px(4.))
                            .bg(p.accent)
                            .text_color(p.accent_text)
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .hover(move |el| el.bg(p.accent_hover))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_editor(None, None, window, cx);
                            }))
                            .child(Icon::new(IconName::Plus).size(px(12.)))
                            .child(s.all_new),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .px(px(1.))
                    .pb(px(8.))
                    .child(
                        app_input(&self.all_search, s.all_search, p)
                            .w_full()
                            .cleanable(true)
                            .prefix(
                                Icon::new(IconName::Search)
                                    .size(px(14.))
                                    .text_color(p.text_tertiary),
                            ),
                    )
                    .child(filters)
                    .when(!tags.is_empty(), |el| {
                        el.child(
                            Select::new(&self.all_tag_select)
                                .w_full()
                                .h(px(26.))
                                .px(px(6.))
                                .py(px(0.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(p.border_strong)
                                .bg(p.elevated)
                                .text_color(p.text_primary)
                                .text_size(px(10.5))
                                .accessibility_label(s.all_tag_filter)
                                .menu_max_h(px(220.)),
                        )
                    }),
            )
            .child(list)
            .when_some(self.error.clone(), |el, error| {
                el.child(div().mt(px(8.)).child(error_banner("all-error", error, p)))
            })
    }

    fn render_all_task_row(
        &self,
        task: &Task,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let task_id = task.id;
        let selected = self.selection_contains(task_id);
        let tag_name = self.store().tag_name(task.tag_id);
        let tag_color = self
            .store()
            .tag_color(task.tag_id)
            .map(|color| p.tag_color(&color));
        let tag_icon_name = self.store().tag_icon(task.tag_id);
        let date_format = self.store().settings().date_format;
        let time_format = self.store().settings().time_format;
        let recurrence = recurrence_label_with(task, self.lang, date_format);
        let important = task.priority == Priority::Important;
        let archived = task.archived;
        let notes = task.notes.clone();
        let once = matches!(task.recurrence, RecurrenceRule::Once { .. });
        let row_id = format!("all-row-{task_id}");
        let context_task = task.clone();

        let mut meta = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .text_size(px(11.))
            .text_color(p.text_secondary);
        meta = meta.child(
            div()
                .flex()
                .items_center()
                .gap(px(3.))
                .text_color(p.text_secondary)
                .child(
                    Icon::new(if once {
                        IconName::CalendarDays
                    } else {
                        IconName::Repeat
                    })
                    .size(px(11.))
                    .text_color(p.text_secondary),
                )
                .child(if recurrence.is_empty() {
                    s.no_date.to_string()
                } else {
                    recurrence
                }),
        );
        if let Some(time) = task.reminder_time {
            meta = meta.child(with_tooltip(
                div()
                    .id(format!("all-reminder-{task_id}"))
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .text_color(p.text_secondary)
                    .child(
                        Icon::new(IconName::Clock)
                            .size(px(11.))
                            .text_color(p.text_secondary),
                    )
                    .child(format_time_with(time, time_format, self.lang)),
                reminder_at_label_with(time, self.lang, time_format),
            ));
        }
        if let Some(tag_name) = tag_name {
            let color = tag_color.unwrap_or(p.text_secondary);
            let tag_tooltip = tag_name.clone();
            meta = meta.child(with_tooltip(
                div()
                    .id(format!("all-tag-{task_id}"))
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(999.))
                    .bg(color.opacity(0.16))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color)
                    .child(
                        Icon::new(tag_icon(tag_icon_name.as_deref().unwrap_or("tag")))
                            .size(px(11.))
                            .text_color(color),
                    )
                    .child(tag_name),
                tag_tooltip,
            ));
        }
        if archived {
            meta = meta.child(
                div()
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(999.))
                    .bg(p.card_hover)
                    .text_size(px(10.5))
                    .text_color(p.text_tertiary)
                    .child(s.all_archived),
            );
        }

        div()
            .id(row_id)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .group("all-row")
            .flex()
            .items_start()
            .gap_2()
            .px(px(8.))
            .py(px(7.))
            .rounded(px(6.))
            .border_1()
            .border_color(if selected { p.accent } else { p.border_subtle })
            .bg(if selected {
                p.accent.opacity(0.10)
            } else {
                tag_color.map(|color| color.opacity(0.08)).unwrap_or(p.card)
            })
            .when(archived, |el| el.opacity(0.6))
            .cursor_pointer()
            .hover(move |el| el.bg(p.card_hover).border_color(p.border_strong))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if event.modifiers().control {
                    this.toggle_selection(task_id);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_context_menu(
                        context_task.clone(),
                        event.position.x.into(),
                        event.position.y.into(),
                        window,
                        cx,
                    );
                }),
            )
            .child(
                div()
                    .flex_none()
                    .size(px(24.))
                    .rounded(px(4.))
                    .bg(p.card_hover)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(if once {
                            IconName::CalendarDays
                        } else {
                            IconName::Repeat
                        })
                        .size(px(13.))
                        .text_color(p.text_secondary),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_1()
                            .when(important, |el| {
                                el.child(with_tooltip(
                                    div().id(format!("all-important-{task_id}")).child(
                                        Icon::new(IconName::Flag)
                                            .size(px(10.))
                                            .text_color(p.danger),
                                    ),
                                    s.important,
                                ))
                            })
                            .when(task.pinned, |el| {
                                el.child(with_tooltip(
                                    div().id(format!("all-pinned-{task_id}")).child(
                                        Icon::new(IconName::Pin)
                                            .size(px(10.))
                                            .text_color(p.text_secondary),
                                    ),
                                    s.context_unpin,
                                ))
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(13.))
                                    .line_height(relative(1.3))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_primary)
                                    .child(task.title.clone()),
                            ),
                    )
                    .child(meta)
                    .when(
                        !notes.is_empty() && !self.store().settings().hide_notes,
                        |el| {
                            el.child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(p.text_tertiary)
                                    .text_ellipsis()
                                    .child(notes),
                            )
                        },
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .invisible()
                    .group_hover("all-row", |el| el.visible())
                    .child(icon_button_small(
                        format!("all-edit-{task_id}"),
                        IconName::Pencil,
                        s.edit,
                        p,
                        cx.listener({
                            let task = task.clone();
                            move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.open_editor(Some(task.clone()), None, window, cx);
                            }
                        }),
                    ))
                    .child(icon_button_small(
                        format!("all-delete-{task_id}"),
                        IconName::Trash,
                        s.delete,
                        p,
                        cx.listener({
                            let task = task.clone();
                            move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.start_delete(task.clone(), cx);
                            }
                        }),
                    )),
            )
    }

    fn render_selection_bar(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let can_complete = self.selection_can_complete();
        let all_completed = self.selection_all_completed();
        let count_label = selection_count(self.selection.len(), self.lang);
        div()
            .id("selection-bar")
            .role(Role::Toolbar)
            .aria_label(count_label.clone())
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(8.))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("selection-bar-inner")
                    .occlude()
                    .flex()
                    .items_center()
                    .gap_1()
                    .p(px(5.))
                    .pl(px(9.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.border_strong)
                    .bg(p.elevated)
                    .shadow_lg()
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(p.text_secondary)
                            .child(count_label),
                    )
                    .when(can_complete, |el| {
                        el.child(primary_button(
                            "selection-complete",
                            if all_completed {
                                s.selection_mark_undone
                            } else {
                                s.selection_mark_done
                            },
                            p,
                            cx.listener(|this, _, _, cx| this.complete_selection(cx)),
                        ))
                    })
                    .child(danger_button(
                        "selection-delete",
                        s.selection_delete,
                        s.selection_delete,
                        p,
                        cx.listener(|this, _, _, cx| this.delete_selection(cx)),
                    ))
                    .child(icon_button(
                        "selection-clear",
                        IconName::X,
                        s.selection_clear,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.clear_selection();
                            cx.notify();
                        }),
                    )),
            )
    }

    fn render_toasts(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut stack = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .justify_end()
            .items_center()
            .gap_1()
            .pb(if self.selection.is_empty() {
                px(14.)
            } else {
                px(58.)
            });
        for toast in &self.skip_toasts {
            let task_id = toast.task.id;
            stack = stack.child(toast_row(
                format!("toast-skip-{task_id}"),
                format!("toast-undo-skip-{task_id}"),
                format!("{}: {}", s.toast_skipped, toast.task.title),
                p,
                s.undo,
                cx.listener(move |this, _, _, cx| this.undo_skip(task_id, cx)),
            ));
        }
        for pending in &self.pending_deletes {
            let task_id = pending.task.id;
            stack = stack.child(toast_row(
                format!("toast-delete-{task_id}"),
                format!("toast-undo-delete-{task_id}"),
                format!("{}: {}", s.toast_deleted, pending.task.title),
                p,
                s.undo,
                cx.listener(move |this, _, _, cx| this.undo_delete(task_id, cx)),
            ));
        }
        stack
    }

    fn context_task_completed(&self, id: Uuid) -> bool {
        let date = match self.view {
            MainView::Today => self.store().today,
            MainView::Tomorrow => self.store().tomorrow(),
            MainView::Calendar => self.calendar_date,
            MainView::All | MainView::Statistics => {
                return self.store().data.one_off_completions.contains_key(&id);
            }
        };
        self.visible_day(date)
            .tasks
            .iter()
            .find(|item| item.task.id == id)
            .map(|item| item.completed)
            .unwrap_or(false)
    }

    fn render_update_banner(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(UpdateUiState::Available { version, url }) = &self.update_state else {
            return Empty.into_any_element();
        };
        let message = update_available_message(self.lang, version);
        let url = url.clone();
        div()
            .id("update-banner")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .py(px(5.))
            .border_b_1()
            .border_color(p.accent.opacity(0.3))
            .bg(p.accent.opacity(0.10))
            .child(
                Icon::new(IconName::Download)
                    .size(px(13.))
                    .text_color(p.accent),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(10.5))
                    .text_color(p.text_secondary)
                    .text_ellipsis()
                    .child(message),
            )
            .child(
                div()
                    .id("update-banner-action")
                    .role(Role::Button)
                    .tab_index(0)
                    .focus_visible(move |style| style.bg(p.card_hover))
                    .aria_label(s.update_download)
                    .flex_none()
                    .px(px(5.))
                    .py(px(2.))
                    .rounded(px(3.))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.accent)
                    .cursor_pointer()
                    .hover(move |el| el.bg(p.accent.opacity(0.16)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_update_url(url.clone(), cx);
                    }))
                    .child(s.update_download),
            )
            .child(
                div()
                    .id("update-banner-dismiss")
                    .role(Role::Button)
                    .tab_index(0)
                    .focus_visible(move |style| style.bg(p.card_hover))
                    .aria_label(s.close)
                    .flex_none()
                    .size(px(18.))
                    .rounded(px(3.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |el| el.bg(p.card_hover))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.update_dismissed = true;
                        cx.notify();
                    }))
                    .child(
                        Icon::new(IconName::X)
                            .size(px(11.))
                            .text_color(p.text_tertiary),
                    ),
            )
            .into_any_element()
    }

    fn render_postpone(
        &self,
        state: &PostponeState,
        p: Palette,
        s: &'static crate::i18n::Strings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let date_format = self.store().settings().date_format;
        let today = self.store().today;
        let focused = state.focus.is_focused(window);
        let selected = state.date.segment();
        let day_text = state.date.day_text();
        let month_text = state.date.month_text();
        let year_text = state.date.year_text();
        let day_placeholder = day_text.is_none();
        let month_placeholder = month_text.is_none();
        let year_placeholder = year_text.is_none();
        let day_width = if day_placeholder { 23. } else { 19. };
        let month_width = if month_placeholder { 23. } else { 19. };
        let year_width = if year_placeholder { 36. } else { 32. };
        let separator = date_separator(self.lang, date_format);
        let mut segments_row = div().flex().items_center();
        for (index, segment) in state.date.order().into_iter().enumerate() {
            if index > 0 {
                segments_row =
                    segments_row.child(div().text_color(p.text_tertiary).child(separator));
            }
            let (segment_id, text, placeholder, width) = match segment {
                DateSegment::Day => (
                    "postpone-segment-day",
                    day_text
                        .clone()
                        .unwrap_or_else(|| s.date_day_short.to_string()),
                    day_placeholder,
                    day_width,
                ),
                DateSegment::Month => (
                    "postpone-segment-month",
                    month_text
                        .clone()
                        .unwrap_or_else(|| s.date_month_short.to_string()),
                    month_placeholder,
                    month_width,
                ),
                DateSegment::Year => (
                    "postpone-segment-year",
                    year_text
                        .clone()
                        .unwrap_or_else(|| s.date_year_short.to_string()),
                    year_placeholder,
                    year_width,
                ),
            };
            segments_row = segments_row.child(postpone_date_segment(
                segment_id,
                text,
                placeholder,
                focused && selected == segment,
                width,
                state.focus.clone(),
                segment,
                p,
                cx,
            ));
        }
        let weak = cx.entity().downgrade();
        let calendar = state.calendar.clone();
        let calendar_trigger = Button::new("postpone-date-trigger")
            .ghost()
            .xsmall()
            .rounded(px(4.))
            .cursor_pointer()
            .icon(Icon::new(IconName::Calendar).size(px(13.)))
            .accessibility_label(s.choose_date)
            .tooltip(s.choose_date)
            .text_color(p.text_tertiary);
        let first_day = if self.store().settings().first_day_of_week == FirstDayOfWeek::Sunday {
            jiff::civil::Weekday::Sunday
        } else {
            jiff::civil::Weekday::Monday
        };
        let date_popover = Popover::new("postpone-date-popover")
            .anchor(gpui::Anchor::BottomRight)
            .w(px(244.))
            .open(state.date_picker_open)
            .on_open_change(move |open: &bool, _, cx| {
                let _ = weak.update(cx, |this, cx| {
                    if let Some(state) = this.postpone.as_mut() {
                        state.error = None;
                        state.date_picker_open = *open;
                    }
                    cx.notify();
                });
            })
            .trigger(calendar_trigger)
            .content(move |_, _, _| {
                Calendar::new(&calendar)
                    .first_day_of_week(first_day)
                    .with_size(Size::Small)
                    .border_0()
                    .rounded_none()
                    .p_0()
            });
        let field_focus = state.focus.clone();
        let date_field = div()
            .id("postpone-date-field")
            .track_focus(&state.focus)
            .flex()
            .items_center()
            .h(px(32.))
            .w_full()
            .px(px(9.))
            .rounded(px(4.))
            .border_1()
            .border_color(if focused { p.accent } else { p.border_strong })
            .bg(p.card)
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_this, _, window, cx| {
                    window.focus(&field_focus, cx);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_postpone_key(event, window, cx);
            }))
            .child(segments_row)
            .child(div().flex_1())
            .child(date_popover);
        let card = div()
            .id("postpone-card")
            .role(Role::Dialog)
            .aria_label(s.postpone_title)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .w(relative(0.9))
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(p.border_strong)
            .bg(p.elevated)
            .shadow_lg()
            .overflow_hidden()
            .child(
                div()
                    .h(px(34.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl(px(12.))
                    .pr(px(6.))
                    .border_b_1()
                    .border_color(p.border_subtle)
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(s.postpone_title),
                    )
                    .child(icon_button(
                        "postpone-close",
                        IconName::X,
                        s.close,
                        p,
                        cx.listener(|this, _, window, cx| this.close_postpone(window, cx)),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(10.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.text_secondary)
                            .text_ellipsis()
                            .child(state.task.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.))
                            .child(field_label(p, s.postpone_date))
                            .child(date_field)
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(4.))
                                    .child(pill_button(
                                        "postpone-tomorrow",
                                        s.tomorrow,
                                        false,
                                        p,
                                        cx.listener(|this, _, window, cx| {
                                            let tomorrow = this.store().tomorrow();
                                            this.set_postpone_date(Some(tomorrow), window, cx);
                                        }),
                                    ))
                                    .child(pill_button(
                                        "postpone-3-days",
                                        s.postpone_in_3_days,
                                        false,
                                        p,
                                        cx.listener(move |this, _, window, cx| {
                                            let target = today
                                                .checked_add_signed(chrono::Duration::days(3))
                                                .unwrap_or(today);
                                            this.set_postpone_date(Some(target), window, cx);
                                        }),
                                    ))
                                    .child(pill_button(
                                        "postpone-week",
                                        s.postpone_in_week,
                                        false,
                                        p,
                                        cx.listener(move |this, _, window, cx| {
                                            let target = today
                                                .checked_add_signed(chrono::Duration::days(7))
                                                .unwrap_or(today);
                                            this.set_postpone_date(Some(target), window, cx);
                                        }),
                                    )),
                            ),
                    )
                    .when_some(state.error.clone(), |el, error| {
                        el.child(error_banner("postpone-error", error, p))
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_1()
                    .p_2()
                    .border_t_1()
                    .border_color(p.border_subtle)
                    .child(secondary_button(
                        "postpone-cancel",
                        s.cancel,
                        p,
                        cx.listener(|this, _, window, cx| this.close_postpone(window, cx)),
                    ))
                    .child(primary_button(
                        "postpone-confirm",
                        s.postpone_confirm,
                        p,
                        cx.listener(|this, _, window, cx| this.confirm_postpone(window, cx)),
                    )),
            )
            .focus_trap("postpone-card", &self.overlay_focus);

        div()
            .id("postpone-overlay")
            .track_focus(&self.overlay_focus)
            .key_context("overlay")
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.close_postpone(window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close_postpone(window, cx)),
            )
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000099))
            .child(card)
    }

    fn render_context_menu(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(menu) = self.context_menu.as_ref() else {
            return Empty.into_any_element();
        };
        let task = menu.task.clone();
        let menu_x = menu.x;
        let menu_y = menu.y;
        let actions = self.context_menu_actions(menu);
        let selected = actions.get(menu.selected).copied();
        let today = self.store().today;
        let tomorrow = self.store().tomorrow();

        let mut card = div()
            .id("context-menu")
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .absolute()
            .left(px(menu_x))
            .top(px(menu_y))
            .w(px(206.))
            .p(px(4.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .rounded(px(6.))
            .border_1()
            .border_color(p.border_strong)
            .bg(p.elevated)
            .shadow_lg();
        for action in actions {
            if action == ContextMenuAction::Delete {
                card = card.child(div().h(px(1.)).mx_1().my(px(3.)).bg(p.border_subtle));
            }
            let is_selected = selected == Some(action);
            match action {
                ContextMenuAction::Edit => {
                    card = card.child(context_item(
                        "context-edit",
                        s.edit,
                        IconName::Pencil,
                        false,
                        is_selected,
                        p,
                        cx.listener(|this, _, window, cx| this.edit_context_task(window, cx)),
                    ));
                }
                ContextMenuAction::Duplicate => {
                    card = card.child(context_item(
                        "context-duplicate",
                        s.context_duplicate,
                        IconName::Copy,
                        false,
                        is_selected,
                        p,
                        cx.listener(|this, _, window, cx| this.duplicate_context_task(window, cx)),
                    ));
                }
                ContextMenuAction::TogglePin => {
                    card = card.child(context_item(
                        "context-pin",
                        if task.pinned {
                            s.context_unpin
                        } else {
                            s.context_pin
                        },
                        if task.pinned {
                            IconName::PinOff
                        } else {
                            IconName::Pin
                        },
                        false,
                        is_selected,
                        p,
                        cx.listener(|this, _, window, cx| this.toggle_context_pin(window, cx)),
                    ));
                }
                ContextMenuAction::MoveToday => {
                    card = card.child(context_item(
                        "context-today",
                        s.context_move_today,
                        IconName::ArrowLeft,
                        false,
                        is_selected,
                        p,
                        cx.listener(move |this, _, window, cx| {
                            this.move_context_task(today, window, cx)
                        }),
                    ));
                }
                ContextMenuAction::MoveTomorrow => {
                    card = card.child(context_item(
                        "context-tomorrow",
                        s.context_move_tomorrow,
                        IconName::ChevronRight,
                        false,
                        is_selected,
                        p,
                        cx.listener(move |this, _, window, cx| {
                            this.move_context_task(tomorrow, window, cx)
                        }),
                    ));
                }
                ContextMenuAction::Postpone => {
                    card = card.child(context_item(
                        "context-postpone",
                        s.context_postpone,
                        IconName::CalendarClock,
                        false,
                        is_selected,
                        p,
                        cx.listener(|this, _, window, cx| this.postpone_context_task(window, cx)),
                    ));
                }
                ContextMenuAction::Skip => {
                    card = card.child(context_item(
                        "context-skip",
                        s.context_skip_today,
                        IconName::SkipForward,
                        false,
                        is_selected,
                        p,
                        cx.listener(|this, _, window, cx| this.skip_context_task(window, cx)),
                    ));
                }
                ContextMenuAction::RemoveRecurrence => {
                    card = card.child(context_item(
                        "context-remove-recurrence",
                        s.context_remove_recurrence,
                        IconName::Repeat,
                        false,
                        is_selected,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.remove_context_recurrence(window, cx)
                        }),
                    ));
                }
                ContextMenuAction::Priority => {
                    card = card.child(context_item(
                        "context-priority",
                        if task.priority == Priority::Important {
                            s.context_mark_normal
                        } else {
                            s.context_mark_important
                        },
                        IconName::Flag,
                        false,
                        is_selected,
                        p,
                        cx.listener(|this, _, window, cx| this.toggle_context_priority(window, cx)),
                    ));
                }
                ContextMenuAction::Delete => {
                    card = card.child(context_item(
                        "context-delete",
                        s.delete,
                        IconName::Trash,
                        true,
                        is_selected,
                        p,
                        cx.listener(|this, _, window, cx| this.delete_context_task(window, cx)),
                    ));
                }
            }
        }

        div()
            .id("context-layer")
            .track_focus(&self.overlay_focus)
            .key_context("context")
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_context_key(event, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close_context_menu(window, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, window, cx| this.close_context_menu(window, cx)),
            )
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(card)
            .focus_trap("context-layer", &self.overlay_focus)
            .into_any_element()
    }

    fn sync_all_tag_select(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tags = self.store().data.tags.clone();
        if let TagFilter::Tag(tag_id) = self.all_tag
            && !tags.iter().any(|tag| tag.id == tag_id)
        {
            self.all_tag = TagFilter::All;
        }
        let items = SearchableVec::new(tag_filter_choices(strings(self.lang), &tags));
        let selected = tag_filter_value(self.all_tag);
        self.all_tag_select.update(cx, |state, cx| {
            state.set_items(items, window, cx);
            state.set_selected_value(&selected, window, cx);
        });
    }

    fn clear_all_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.all_search
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.all_status = AllStatusFilter::All;
        self.all_important_only = false;
        self.all_tag = TagFilter::All;
        self.all_tag_select.update(cx, |state, cx| {
            state.set_selected_value(&tag_filter_value(TagFilter::All), window, cx);
        });
        cx.notify();
    }

    fn render_quick_add(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tomorrow = self.view == MainView::Tomorrow;
        let quick = self.quick_input(tomorrow);
        let quick_draft = quick.clone();
        let quick_label = match self.view {
            MainView::Today => s.quick_today,
            MainView::Tomorrow => s.quick_tomorrow,
            MainView::Calendar | MainView::All | MainView::Statistics => s.quick_today,
        };
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(5.))
            .px_3()
            .pb_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(app_input(&quick, quick_label, p).w_full()),
            )
            .child(with_tooltip(
                div()
                    .id("new-task")
                    .flex_none()
                    .size(px(32.))
                    .rounded(px(4.))
                    .bg(p.accent)
                    .text_color(p.accent_text)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |el| el.bg(p.accent_hover))
                    .aria_label(s.open_editor)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let draft = quick_draft.read(cx).value().to_string();
                        let initial = if draft.trim().is_empty() {
                            None
                        } else {
                            Some(draft)
                        };
                        this.open_editor(None, initial, window, cx);
                    }))
                    .child(
                        Icon::new(IconName::Plus)
                            .size(px(14.))
                            .text_color(p.accent_text),
                    ),
                s.open_editor,
            ))
    }

    fn render_task_row(
        &self,
        item: &TaskView,
        _index: usize,
        date: NaiveDate,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let task = item.task.clone();
        let task_id = task.id;
        let completed = item.completed;
        let once = matches!(task.recurrence, RecurrenceRule::Once { .. });
        let today = self.store().today;
        let can_toggle = date <= today && (!once || date == today);
        let toggle_label = if date > today {
            s.future_only
        } else if once && date != today {
            s.only_today
        } else if completed {
            s.mark_undone
        } else {
            s.mark_done
        };
        let selected = self.selection_contains(task_id);
        let task_priority = task.priority;
        let task_pinned = task.pinned;
        let task_reminder = task.reminder_time.is_some();
        let target_overdue = item.is_overdue;
        let context_task = task.clone();
        let sort_mode = self.store().settings().sort_mode;
        let sortable = self.view != MainView::Calendar
            && can_toggle
            && !completed
            && match sort_mode {
                SortMode::Smart => !item.is_overdue && task.reminder_time.is_none(),
                SortMode::Manual => true,
                SortMode::Priority | SortMode::Time => false,
            };
        let tag_name = self.store().tag_name(task.tag_id);
        let tag_color = self
            .store()
            .tag_color(task.tag_id)
            .map(|color| p.tag_color(&color));
        let tag_icon_name = self.store().tag_icon(task.tag_id);
        let is_drag_source = self.drag_source == Some(task_id);
        let drag_source_task = self
            .drag_source
            .and_then(|id| self.store().data.task(id).cloned());
        let is_drag_over = self.drag_hover == Some(task_id)
            && !is_drag_source
            && sortable
            && drag_source_task.as_ref().is_some_and(|source| {
                drag_compatible(
                    source,
                    task_priority,
                    task_pinned,
                    task_reminder,
                    target_overdue,
                    sort_mode,
                )
            });
        let show_insert_before = is_drag_over && self.drag_insert_before;
        let show_insert_after = is_drag_over && !self.drag_insert_before;
        let date_format = self.store().settings().date_format;
        let time_format = self.store().settings().time_format;
        let recurrence = recurrence_label_with(&task, self.lang, date_format);
        let has_meta = item.is_overdue
            || task.reminder_time.is_some()
            || !recurrence.is_empty()
            || tag_name.is_some();
        let important = task.priority == Priority::Important;
        let notes = task.notes.clone();

        let checkbox = div()
            .id(format!("check-{task_id}"))
            .role(Role::CheckBox)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_toggled(if completed {
                Toggled::True
            } else {
                Toggled::False
            })
            .aria_label(toggle_label)
            .flex_none()
            .size(px(18.))
            .mt(px(1.))
            .rounded(px(5.))
            .border_1()
            .border_color(if completed { p.accent } else { p.border_strong })
            .when(completed, |el| el.bg(p.accent))
            .when(!can_toggle, |el| el.opacity(0.45))
            .flex()
            .items_center()
            .justify_center()
            .when(can_toggle, |el| {
                el.cursor_pointer()
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if event.modifiers().control {
                            this.toggle_selection(task_id);
                            cx.notify();
                            return;
                        }
                        this.toggle_task(task_id, date, cx);
                    }))
            })
            .child(if completed {
                Icon::new(IconName::Check)
                    .size(px(11.))
                    .text_color(p.accent_text)
                    .into_any_element()
            } else {
                div().into_any_element()
            });
        let checkbox = with_tooltip(checkbox, toggle_label);

        let ghost_title = task.title.clone();
        let drag_dots = if sortable {
            let handle_bounds = std::rc::Rc::new(std::cell::Cell::new(gpui::Bounds::default()));
            let handle = div()
                .id(format!("drag-handle-{task_id}"))
                .group("drag-handle")
                .flex_none()
                .w(px(14.))
                .self_stretch()
                .opacity(0.5)
                .hover(move |el| el.opacity(1.0))
                .on_prepaint({
                    let handle_bounds = handle_bounds.clone();
                    move |bounds, _window, _cx| handle_bounds.set(bounds)
                })
                .on_hover(move |hovered, window, _cx| {
                    if *hovered {
                        if let Some(hwnd) = crate::win32::window_hwnd(window) {
                            let bounds = handle_bounds.get();
                            crate::win32::set_grab_cursor_hover_at(
                                hwnd,
                                window.scale_factor(),
                                f32::from(bounds.origin.x),
                                f32::from(bounds.origin.y),
                                f32::from(bounds.size.width),
                                f32::from(bounds.size.height),
                            );
                        }
                        crate::win32::set_grab_cursor_hover(true);
                    } else {
                        crate::win32::set_grab_cursor_hover(false);
                    }
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .on_drag(task_id, move |_, _, _, cx| {
                    crate::win32::set_grab_cursor_dragging(true);
                    cx.new(|_| DragGhost {
                        title: ghost_title.clone(),
                        palette: p,
                    })
                })
                .flex()
                .flex_col()
                .items_center()
                .pt(px(1.))
                .gap(px(2.))
                .children((0..4).map(|_| {
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(2.))
                        .children((0..2).map(|_| {
                            div()
                                .size(px(2.))
                                .rounded(px(999.))
                                .bg(p.text_tertiary)
                                .group_hover("drag-handle", move |el| el.bg(p.text_secondary))
                        }))
                }));
            with_tooltip(handle, s.drag_reorder).into_any_element()
        } else {
            div()
                .flex_none()
                .w(px(14.))
                .self_stretch()
                .into_any_element()
        };

        let mut meta = div().flex().flex_wrap().items_center().gap(px(4.));
        if item.is_overdue {
            meta = meta.child(
                div()
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(999.))
                    .bg(p.danger_bg)
                    .text_size(px(10.5))
                    .text_color(p.danger)
                    .child(s.overdue),
            );
        }
        if let Some(time) = task.reminder_time {
            meta = meta.child(with_tooltip(
                div()
                    .id(format!("task-reminder-{task_id}"))
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .text_size(px(11.))
                    .text_color(p.text_tertiary)
                    .child(
                        Icon::new(IconName::Clock)
                            .size(px(11.))
                            .text_color(p.text_tertiary),
                    )
                    .child(format_time_with(time, time_format, self.lang)),
                reminder_at_label_with(time, self.lang, time_format),
            ));
        }
        if !recurrence.is_empty() {
            let recurrence_icon = if once {
                IconName::CalendarDays
            } else {
                IconName::Repeat
            };
            meta = meta.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .text_size(px(11.))
                    .text_color(p.text_tertiary)
                    .child(
                        Icon::new(recurrence_icon)
                            .size(px(11.))
                            .text_color(p.text_tertiary),
                    )
                    .child(recurrence),
            );
        }
        if let Some(tag_name) = tag_name {
            let color = tag_color.unwrap_or(p.text_secondary);
            let tag_tooltip = tag_name.clone();
            meta = meta.child(with_tooltip(
                div()
                    .id(format!("task-tag-{task_id}"))
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .px(px(5.))
                    .py(px(1.))
                    .rounded(px(999.))
                    .bg(color.opacity(0.16))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color)
                    .child(
                        Icon::new(tag_icon(tag_icon_name.as_deref().unwrap_or("tag")))
                            .size(px(11.))
                            .text_color(color),
                    )
                    .child(tag_name),
                tag_tooltip,
            ));
        }

        let row_id = format!("task-row-{task_id}");
        div()
            .id(row_id)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .group("task-row")
            .relative()
            .flex_none()
            .flex()
            .items_start()
            .gap_2()
            .min_h(px(40.))
            .px(px(8.))
            .py(px(7.))
            .rounded(px(6.))
            .border_1()
            .border_color(if selected { p.accent } else { p.border_subtle })
            .bg(if selected {
                p.accent.opacity(0.10)
            } else {
                tag_color.map(|color| color.opacity(0.08)).unwrap_or(p.card)
            })
            .when(completed, |el| el.opacity(0.74))
            .when(can_toggle, |el| el.cursor_pointer())
            .hover(move |el| el.bg(p.card_hover).border_color(p.border_strong))
            .when(is_drag_source, |el| el.opacity(0.45))
            .when(is_drag_over, |el| {
                el.bg(p.accent.opacity(0.10))
                    .border_color(p.accent)
                    .border_dashed()
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if event.modifiers().control {
                    this.toggle_selection(task_id);
                    cx.notify();
                } else if can_toggle {
                    this.toggle_task(task_id, date, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_context_menu(
                        context_task.clone(),
                        event.position.x.into(),
                        event.position.y.into(),
                        window,
                        cx,
                    );
                }),
            )
            .on_drop(cx.listener(move |this, source: &Uuid, _, cx| {
                let before = this.drag_insert_before;
                this.drop_task(*source, task_id, date, before, cx);
            }))
            .on_drag_move::<Uuid>(cx.listener(
                move |this, event: &DragMoveEvent<Uuid>, _window, cx| {
                    let source = *event.drag(&*cx);
                    let pointer = event.event.position;
                    let pointer_y = f32::from(pointer.y);
                    let row_top = f32::from(event.bounds.origin.y);
                    let row_bottom = row_top + f32::from(event.bounds.size.height);
                    let inside = event.bounds.contains(&pointer);
                    if sortable {
                        this.drag_rows.insert(task_id, (row_top, row_bottom));
                    } else {
                        this.drag_rows.remove(&task_id);
                    }
                    this.drag_pointer_y = pointer_y;
                    let source_matches_priority = {
                        let store = this.store();
                        let mode = store.settings().sort_mode;
                        store.data.task(source).is_some_and(|source_task| {
                            drag_compatible(
                                source_task,
                                task_priority,
                                task_pinned,
                                task_reminder,
                                target_overdue,
                                mode,
                            )
                        })
                    };
                    let mut changed = this.drag_source != Some(source);
                    this.drag_source = Some(source);
                    if inside {
                        let hover = if source != task_id && sortable && source_matches_priority {
                            Some(task_id)
                        } else {
                            None
                        };
                        if let Some(hover) = hover {
                            let before = pointer_y < row_top + (row_bottom - row_top) / 2.0;
                            changed |=
                                this.drag_hover != Some(hover) || this.drag_insert_before != before;
                            this.drag_hover = Some(hover);
                            this.drag_insert_before = before;
                        } else if this.drag_hover.is_some() {
                            this.drag_hover = None;
                            changed = true;
                        }
                    } else if this.drag_hover == Some(task_id) {
                        this.drag_hover = None;
                        changed = true;
                    }
                    if changed {
                        cx.notify();
                    }
                },
            ))
            .child(drag_dots)
            .child(checkbox)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap_1()
                            .when(important, |el| {
                                el.child(with_tooltip(
                                    div().id(format!("task-important-{task_id}")).child(
                                        Icon::new(IconName::Flag)
                                            .size(px(10.))
                                            .text_color(p.danger),
                                    ),
                                    s.important,
                                ))
                            })
                            .when(task.pinned, |el| {
                                el.child(with_tooltip(
                                    div().id(format!("task-pinned-{task_id}")).child(
                                        Icon::new(IconName::Pin)
                                            .size(px(10.))
                                            .text_color(p.text_secondary),
                                    ),
                                    s.context_unpin,
                                ))
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(13.5))
                                    .line_height(relative(1.3))
                                    .font_weight(FontWeight::MEDIUM)
                                    .when(completed, |el| el.line_through())
                                    .text_color(if completed {
                                        p.text_tertiary
                                    } else {
                                        p.text_primary
                                    })
                                    .child(task.title.clone()),
                            ),
                    )
                    .when(has_meta, |el| el.child(meta))
                    .when(
                        !notes.is_empty() && !self.store().settings().hide_notes,
                        |el| {
                            el.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.text_tertiary)
                                    .text_ellipsis()
                                    .child(notes),
                            )
                        },
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .invisible()
                    .group_hover("task-row", |el| el.visible())
                    .child(icon_button_small(
                        format!("edit-task-{task_id}"),
                        IconName::Pencil,
                        s.edit,
                        p,
                        cx.listener({
                            let task = task.clone();
                            move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.open_editor(Some(task.clone()), None, window, cx);
                            }
                        }),
                    ))
                    .child(icon_button_small(
                        format!("delete-task-{task_id}"),
                        IconName::Trash,
                        s.delete,
                        p,
                        cx.listener({
                            let task = task.clone();
                            move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.start_delete(task.clone(), cx);
                            }
                        }),
                    )),
            )
            .when(show_insert_before, |el| {
                el.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .w_full()
                        .top(px(0.))
                        .h(px(3.))
                        .rounded(px(999.))
                        .bg(p.accent),
                )
            })
            .when(show_insert_after, |el| {
                el.child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .w_full()
                        .bottom(px(0.))
                        .h(px(3.))
                        .rounded(px(999.))
                        .bg(p.accent),
                )
            })
    }

    fn render_editor(
        &self,
        editor: &EditorState,
        p: Palette,
        s: &'static crate::i18n::Strings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        let notes_focused = editor.notes.read(cx).focus_handle(cx).is_focused(window);
        let available_tags = self.store().data.tags.clone();
        let card = div()
            .id("editor-card")
            .role(Role::Dialog)
            .aria_label(if editor.task_id.is_some() {
                s.edit_task
            } else {
                s.new_task
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .w(relative(0.92))
            .h(relative(0.92))
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(p.border_strong)
            .bg(p.elevated)
            .shadow_lg()
            .overflow_hidden()
            .child(
                div()
                    .h(px(34.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl(px(12.))
                    .pr(px(6.))
                    .border_b_1()
                    .border_color(p.border_subtle)
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if editor.task_id.is_some() {
                                s.edit_task
                            } else {
                                s.new_task
                            }),
                    )
                    .child(icon_button(
                        "editor-close",
                        IconName::X,
                        s.close,
                        p,
                        cx.listener(|this, _, window, cx| this.close_editor(window, cx)),
                    )),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .bg(p.elevated)
                    .child(
                        div()
                            .id("editor-scroll")
                            .size_full()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .px(px(12.))
                            .py(px(10.))
                            .track_scroll(&editor.scroll)
                            .overflow_y_scroll()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.))
                                    .child(field_label(p, s.title))
                                    .child(app_input(&editor.title, s.title, p)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.))
                                            .child(field_label(p, s.notes))
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .font_weight(FontWeight::NORMAL)
                                                    .text_color(p.text_tertiary)
                                                    .child(format!("· {}", s.optional)),
                                            ),
                                    )
                                    .child(
                                        Textarea::new(&editor.notes)
                                            .h(px(52.))
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(if notes_focused {
                                                p.accent
                                            } else {
                                                p.border_strong
                                            })
                                            .bg(p.elevated)
                                            .text_color(p.text_primary)
                                            .text_size(px(13.))
                                            .aria_label(s.notes),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.))
                                    .child(field_label(p, s.priority))
                                    .child(
                                        div()
                                            .flex()
                                            .gap_1()
                                            .child(pill_button(
                                                "priority-normal",
                                                s.normal,
                                                editor.priority == Priority::Normal,
                                                p,
                                                cx.listener(|this, _, _, cx| {
                                                    if let Some(editor) = this.editor.as_mut() {
                                                        editor.error = None;
                                                        editor.priority = Priority::Normal;
                                                    }
                                                    cx.notify();
                                                }),
                                            ))
                                            .child(icon_pill_button(
                                                "priority-high",
                                                IconName::Flag,
                                                s.high,
                                                editor.priority == Priority::Important,
                                                p,
                                                cx.listener(|this, _, _, cx| {
                                                    if let Some(editor) = this.editor.as_mut() {
                                                        editor.error = None;
                                                        editor.priority = Priority::Important;
                                                    }
                                                    cx.notify();
                                                }),
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.))
                                    .child(field_label(p, s.tag))
                                    .child(if available_tags.is_empty() {
                                        div()
                                            .text_size(px(11.))
                                            .text_color(p.text_tertiary)
                                            .child(s.tags_empty_hint)
                                            .into_any_element()
                                    } else {
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(4.))
                                            .child(editor_tag_chip(
                                                "tag-option-none",
                                                s.no_tag,
                                                editor.tag_id.is_none(),
                                                None,
                                                None,
                                                p,
                                                cx.listener(|this, _, _, cx| {
                                                    if let Some(editor) = this.editor.as_mut() {
                                                        editor.error = None;
                                                        editor.tag_id = None;
                                                    }
                                                    cx.notify();
                                                }),
                                            ))
                                            .children(available_tags.iter().map(|tag| {
                                                let tag_id = tag.id;
                                                let color = p.tag_color(&tag.color);
                                                editor_tag_chip(
                                                    format!("tag-option-{tag_id}"),
                                                    tag.name.clone(),
                                                    editor.tag_id == Some(tag_id),
                                                    Some(color),
                                                    Some(tag_icon(&tag.icon)),
                                                    p,
                                                    cx.listener(move |this, _, _, cx| {
                                                        if let Some(editor) = this.editor.as_mut() {
                                                            editor.error = None;
                                                            editor.tag_id = Some(tag_id);
                                                        }
                                                        cx.notify();
                                                    }),
                                                )
                                            }))
                                            .into_any_element()
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.))
                                    .child(field_label(p, s.recurrence))
                                    .child(self.recurrence_picker(editor, p, cx)),
                            )
                            .when(editor.recurrence == RecurrenceKind::Once, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.))
                                        .child(field_label(p, s.date))
                                        .child(
                                            self.render_editor_date_field(editor, p, s, window, cx),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .gap(px(4.))
                                                .mt(px(2.))
                                                .child(pill_button(
                                                    "once-today",
                                                    s.today,
                                                    false,
                                                    p,
                                                    cx.listener(|this, _, window, cx| {
                                                        let today = this.store().today;
                                                        this.set_editor_date(
                                                            Some(today),
                                                            window,
                                                            cx,
                                                        );
                                                    }),
                                                ))
                                                .child(pill_button(
                                                    "once-tomorrow",
                                                    s.tomorrow,
                                                    false,
                                                    p,
                                                    cx.listener(|this, _, window, cx| {
                                                        let tomorrow = this.store().tomorrow();
                                                        this.set_editor_date(
                                                            Some(tomorrow),
                                                            window,
                                                            cx,
                                                        );
                                                    }),
                                                ))
                                                .child(pill_button(
                                                    "once-no-date",
                                                    s.no_date,
                                                    false,
                                                    p,
                                                    cx.listener(|this, _, window, cx| {
                                                        this.set_editor_date(None, window, cx);
                                                    }),
                                                )),
                                        ),
                                )
                            })
                            .when(editor.recurrence == RecurrenceKind::Weekly, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.))
                                        .child(field_label(p, s.weekdays))
                                        .child(
                                            div().flex().flex_wrap().gap_1().children(
                                                weekday_order(
                                                    self.store().settings().first_day_of_week,
                                                )
                                                .into_iter()
                                                .map(|day| {
                                                    let active = editor.weekdays.contains(&day);
                                                    compact_pill_button(
                                                        ("weekday", day as usize),
                                                        weekday_short(day, self.lang),
                                                        active,
                                                        p,
                                                        cx.listener(move |this, _, _, cx| {
                                                            if let Some(editor) =
                                                                this.editor.as_mut()
                                                            {
                                                                editor.error = None;
                                                                if let Some(index) = editor
                                                                    .weekdays
                                                                    .iter()
                                                                    .position(|value| *value == day)
                                                                {
                                                                    editor.weekdays.remove(index);
                                                                } else {
                                                                    editor.weekdays.push(day);
                                                                    editor.weekdays.sort_unstable();
                                                                }
                                                            }
                                                            cx.notify();
                                                        }),
                                                    )
                                                }),
                                            ),
                                        ),
                                )
                            })
                            .when(editor.recurrence == RecurrenceKind::Monthly, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.))
                                        .child(field_label(p, s.day_of_month))
                                        .child(app_input(&editor.monthly_day, s.day_of_month, p)),
                                )
                            })
                            .when(editor.recurrence == RecurrenceKind::Yearly, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap(px(5.))
                                                .child(field_label(p, s.month))
                                                .child(app_input(&editor.yearly_month, s.month, p)),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .gap(px(5.))
                                                .child(field_label(p, s.day))
                                                .child(app_input(&editor.yearly_day, s.day, p)),
                                        ),
                                )
                            })
                            .when(editor.recurrence == RecurrenceKind::EveryN, |el| {
                                let interval_value = editor
                                    .interval_days
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .parse::<u32>()
                                    .ok();
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.))
                                        .child(field_label(p, s.every_days))
                                        .child(app_input(&editor.interval_days, s.every_days, p))
                                        .child(div().flex().flex_wrap().gap_1().children(
                                            [7u32, 14, 30, 90, 180].into_iter().map(|days| {
                                                compact_pill_button(
                                                    ("interval-preset", days as usize),
                                                    format!("{days} {}", s.days_short),
                                                    interval_value == Some(days),
                                                    p,
                                                    cx.listener(move |this, _, window, cx| {
                                                        if let Some(editor) = this.editor.as_mut() {
                                                            editor.error = None;
                                                            editor.interval_days.update(
                                                                cx,
                                                                |state, cx| {
                                                                    state.set_value(
                                                                        days.to_string(),
                                                                        window,
                                                                        cx,
                                                                    );
                                                                },
                                                            );
                                                        }
                                                        cx.notify();
                                                    }),
                                                )
                                            }),
                                        )),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .pt(px(2.))
                                    .border_t_1()
                                    .border_color(p.border_subtle)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(8.))
                                            .min_h(px(26.))
                                            .py(px(2.))
                                            .child(field_label(p, s.reminder))
                                            .child(setting_switch(
                                                "reminder-toggle",
                                                editor.reminder,
                                                s.reminder,
                                                p,
                                                weak.clone(),
                                                |this, next, _window, cx| {
                                                    if let Some(editor) = this.editor.as_mut() {
                                                        editor.error = None;
                                                        editor.reminder = next;
                                                        if next {
                                                            editor.scroll.scroll_to_bottom();
                                                        } else {
                                                            editor.time_picker_open = false;
                                                        }
                                                    }
                                                    cx.notify();
                                                },
                                            )),
                                    )
                                    .when(editor.reminder, |el| {
                                        el.child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(5.))
                                                .child(field_label(p, s.reminder_time))
                                                .child(self.render_editor_time_field(
                                                    editor, p, s, window, cx,
                                                )),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .child(Scrollbar::vertical(&editor.scroll)),
                    ),
            )
            .when_some(editor.error.clone(), |el, error| {
                el.child(div().flex_none().px(px(12.)).pb(px(8.)).child(error_banner(
                    "editor-error",
                    error,
                    p,
                )))
            })
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .p_2()
                    .border_t_1()
                    .border_color(p.border_subtle)
                    .child(if editor.task_id.is_some() {
                        icon_danger_button(
                            "editor-delete",
                            IconName::Trash,
                            s.delete,
                            p,
                            cx.listener(|this, _, window, cx| this.delete_editor_task(window, cx)),
                        )
                        .into_any_element()
                    } else {
                        div().into_any_element()
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(secondary_button(
                                "editor-cancel",
                                s.cancel,
                                p,
                                cx.listener(|this, _, window, cx| this.close_editor(window, cx)),
                            ))
                            .child(primary_button(
                                "editor-save",
                                s.save,
                                p,
                                cx.listener(|this, _, window, cx| this.save_editor(window, cx)),
                            )),
                    ),
            )
            .focus_trap("editor-card", &self.overlay_focus);

        div()
            .id("editor-overlay")
            .track_focus(&self.overlay_focus)
            .key_context("overlay")
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.close_editor(window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close_editor(window, cx)),
            )
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000099))
            .child(card)
    }

    fn recurrence_picker(
        &self,
        editor: &EditorState,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div().flex().flex_wrap().gap_1().children(
            [
                RecurrenceKind::Once,
                RecurrenceKind::Daily,
                RecurrenceKind::Weekly,
                RecurrenceKind::Monthly,
                RecurrenceKind::Yearly,
                RecurrenceKind::EveryN,
            ]
            .into_iter()
            .map(|kind| {
                pill_button(
                    ("recurrence", kind as usize),
                    kind.label(self.lang),
                    editor.recurrence == kind,
                    p,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(editor) = this.editor.as_mut() {
                            editor.error = None;
                            editor.recurrence = kind;
                        }
                        cx.notify();
                    }),
                )
            }),
        )
    }

    fn render_settings(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(6.))
            .pr_2()
            .py(px(6.))
            .border_b_1()
            .border_color(p.border_subtle)
            .child(icon_button(
                "settings-back",
                IconName::ArrowLeft,
                s.back,
                p,
                cx.listener(|this, _, window, cx| this.close_settings(window, cx)),
            ))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(s.settings),
            );

        let tabs = div()
            .id("settings-tabs")
            .role(Role::TabList)
            .aria_label(s.settings)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(1.))
            .px_2()
            .pt_1()
            .border_b_1()
            .border_color(p.border_subtle)
            .child(self.settings_tab_button(
                "settings-tab-general",
                s.settings_tab_general,
                SettingsTab::General,
                p,
                cx,
            ))
            .child(self.settings_tab_button(
                "settings-tab-window",
                s.settings_tab_window,
                SettingsTab::Window,
                p,
                cx,
            ))
            .child(self.settings_tab_button(
                "settings-tab-tags",
                s.settings_tab_tags,
                SettingsTab::Tags,
                p,
                cx,
            ))
            .child(self.settings_tab_button(
                "settings-tab-system",
                s.settings_tab_system,
                SettingsTab::System,
                p,
                cx,
            ));

        let has_banners = self.error.is_some() || self.store().read_only;
        let banners = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .when(has_banners, |el| el.pt_2())
            .when_some(self.error.clone(), |el, error| {
                el.child(error_banner("settings-error", error, p))
            })
            .when(self.store().read_only, |el| {
                el.child(error_banner(
                    "settings-read-only",
                    s.read_only.to_string(),
                    p,
                ))
            });

        let content: AnyElement = match self.settings_tab {
            SettingsTab::General => self.render_settings_general(p, s, cx).into_any_element(),
            SettingsTab::Window => self.render_settings_window(p, s, cx).into_any_element(),
            SettingsTab::Tags => self.render_settings_tags(p, s, cx).into_any_element(),
            SettingsTab::System => self.render_settings_system(p, s, cx).into_any_element(),
        };

        let scroll_key = settings_scroll_key(self.settings_tab, self.settings_section);
        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .px(px(12.))
            .pt(px(2.))
            .pb(px(12.))
            .overflow_y_scrollbar()
            .id(format!("settings-scroll-{scroll_key}"))
            .child(content);

        let mut view = div()
            .id("settings-view")
            .track_focus(&self.overlay_focus)
            .key_context("overlay")
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.close_settings(window, cx);
                }
            }))
            .flex()
            .flex_1()
            .min_h_0()
            .flex_col()
            .child(header)
            .child(tabs)
            .child(banners);
        if self.settings_tab == SettingsTab::General {
            view = view.child(
                div()
                    .id("settings-panel-general")
                    .role(Role::TabPanel)
                    .aria_label(s.settings_tab_general)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_general_sections(p, s, cx))
                    .child(body),
            );
        } else {
            view = view.child(body);
        }
        view.focus_trap("settings-view", &self.overlay_focus)
    }

    fn settings_tab_button(
        &self,
        id: &'static str,
        label: &'static str,
        tab: SettingsTab,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.settings_tab == tab;
        div()
            .id(id)
            .role(Role::Tab)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_selected(active)
            .aria_label(label)
            .relative()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .justify_center()
            .min_h(px(27.))
            .px(px(3.))
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if active { p.accent } else { p.text_secondary })
            .cursor_pointer()
            .hover(move |el| el.text_color(p.text_primary))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.settings_tab = tab;
                cx.notify();
            }))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_center()
                    .child(label),
            )
            .when(active, |el| {
                el.child(
                    div()
                        .absolute()
                        .left(px(8.))
                        .right(px(8.))
                        .bottom(px(-1.))
                        .h(px(2.))
                        .rounded(px(2.))
                        .bg(p.accent),
                )
            })
    }

    fn render_settings_general(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let language = self.store().settings().language;
        let theme = self.store().settings().theme;
        let backdrop = self.store().settings().backdrop;
        let theme_preset = self.store().settings().theme_preset;
        let accent_color = self
            .pending_accent
            .clone()
            .unwrap_or_else(|| self.store().settings().accent_color.clone());
        let notifications = self.store().settings().notifications_enabled;
        let notification_sound = self.store().settings().notification_sound;
        let quiet_hours = self.store().settings().quiet_hours_enabled;
        let repeat_minutes = self.store().settings().reminder_repeat_minutes;
        let remind_before = self.store().settings().remind_before_minutes;
        let time_format = self.store().settings().time_format;
        let first_day = self.store().settings().first_day_of_week;
        let date_format = self.store().settings().date_format;
        let sort_mode = self.store().settings().sort_mode;
        let hide_completed = self.store().settings().hide_completed;
        let hide_notes = self.store().settings().hide_notes;
        let accent_presets = [
            ("#4cc2ff", s.accent_blue),
            ("#4dd6c1", s.accent_teal),
            ("#6ccb5f", s.accent_green),
            ("#f7d64a", s.accent_amber),
            ("#ff99a4", s.accent_rose),
            ("#b99cff", s.accent_violet),
        ];
        let default_active = accent_color.is_empty();
        let default_start: gpui::Hsla = rgb(0x60cdff).into();
        let default_end: gpui::Hsla = rgb(0x0067c0).into();

        let mut accent_row =
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(5.))
                .child(with_tooltip(
                    div()
                        .id("accent-default")
                        .role(Role::Button)
                        .tab_index(0)
                        .focus_visible(move |style| style.bg(p.card_hover))
                        .aria_label(s.accent_default)
                        .aria_toggled(if default_active {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .size(px(24.))
                        .flex_none()
                        .rounded(px(4.))
                        .border_1()
                        .when(default_active, |el| el.border_2())
                        .border_color(if default_active {
                            p.accent
                        } else {
                            p.border_strong
                        })
                        .bg(linear_gradient(
                            135.,
                            linear_color_stop(default_start, 0.),
                            linear_color_stop(default_end, 1.),
                        ))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |el| {
                            el.border_color(if default_active {
                                p.accent
                            } else {
                                p.text_tertiary
                            })
                        })
                        .on_click(
                            cx.listener(|this, _, window, cx| {
                                this.set_accent_color("", window, cx)
                            }),
                        )
                        .when(default_active, |el| {
                            el.child(
                                Icon::new(IconName::Check)
                                    .size(px(11.))
                                    .text_color(rgb(0xffffff)),
                            )
                        })
                        .when(!default_active, |el| {
                            el.child(
                                Icon::new(IconName::Palette)
                                    .size(px(12.))
                                    .text_color(rgb(0xffffff)),
                            )
                        }),
                    s.accent_default,
                ));

        let system_accent = self.system_accent.clone();
        if let Some(system_hex) = system_accent.as_deref() {
            let active = accent_color.eq_ignore_ascii_case(system_hex);
            let hex = system_hex.to_string();
            accent_row = accent_row.child(accent_swatch(
                "accent-windows",
                hex_color(system_hex),
                s.accent_windows,
                active,
                swatch_foreground(system_hex),
                Some(IconName::Monitor),
                p,
                cx.listener(move |this, _, window, cx| {
                    this.set_accent_color(&hex, window, cx);
                }),
            ));
        }

        for (hex, label) in accent_presets.iter().copied() {
            let active = accent_color.eq_ignore_ascii_case(hex);
            accent_row = accent_row.child(accent_swatch(
                format!("accent-{hex}"),
                hex_color(hex),
                label,
                active,
                swatch_foreground(hex),
                None,
                p,
                cx.listener(move |this, _, window, cx| {
                    this.set_accent_color(hex, window, cx);
                }),
            ));
        }

        let preset_active = accent_presets
            .iter()
            .any(|(hex, _)| accent_color.eq_ignore_ascii_case(hex));
        let system_active = system_accent
            .as_deref()
            .is_some_and(|hex| accent_color.eq_ignore_ascii_case(hex));
        let custom_active = !accent_color.is_empty() && !preset_active && !system_active;
        let custom_quadrants = div()
            .absolute()
            .top(px(1.))
            .left(px(1.))
            .right(px(1.))
            .bottom(px(1.))
            .rounded(px(3.))
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .child(div().flex_1().bg(rgb(0xff5555)))
                    .child(div().flex_1().bg(rgb(0xffdd00))),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .child(div().flex_1().bg(rgb(0x33cc66)))
                    .child(div().flex_1().bg(rgb(0x3399ff))),
            );
        accent_row = accent_row.child(with_tooltip(
            div()
                .id("accent-custom")
                .role(Role::Button)
                .tab_index(0)
                .focus_visible(move |style| style.bg(p.card_hover))
                .aria_label(s.accent_custom)
                .aria_toggled(if custom_active {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .relative()
                .size(px(24.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .border_1()
                .when(custom_active, |el| el.border_2())
                .border_color(if custom_active {
                    p.accent
                } else {
                    p.border_strong
                })
                .cursor_pointer()
                .hover(move |el| {
                    el.border_color(if custom_active {
                        p.accent
                    } else {
                        p.text_tertiary
                    })
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.accent_picker.update(cx, |state, cx| {
                            state.set_open(true, cx);
                        });
                        cx.notify();
                    }),
                )
                .child(custom_quadrants)
                .child(
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size_full()
                        .child(
                            ColorPicker::new(&self.accent_picker)
                                .with_size(Size::Size(px(24.)))
                                .icon(
                                    Icon::new(IconName::Palette)
                                        .size(px(12.))
                                        .text_color(rgb(0xffffff)),
                                )
                                .accessibility_label(s.accent_custom),
                        ),
                ),
            s.accent_custom,
        ));

        let weak = cx.entity().downgrade();
        let general_group = settings_group(p, true)
            .child(settings_row(
                setting_label(p, s.language),
                segmented_group(p)
                    .child(segmented_button(
                        "lang-en",
                        "English",
                        language == Language::En,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.set_language(Language::En, window, cx);
                        }),
                    ))
                    .child(segmented_button(
                        "lang-ru",
                        "Русский",
                        language == Language::Ru,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.set_language(Language::Ru, window, cx);
                        }),
                    )),
            ))
            .child(settings_row(
                setting_label(p, s.theme),
                segmented_group(p)
                    .child(segmented_button(
                        "theme-system",
                        s.system,
                        theme == ThemeSetting::System,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.set_theme(ThemeSetting::System, window, cx);
                        }),
                    ))
                    .child(segmented_button(
                        "theme-dark",
                        s.dark,
                        theme == ThemeSetting::Dark,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.set_theme(ThemeSetting::Dark, window, cx);
                        }),
                    ))
                    .child(segmented_button(
                        "theme-light",
                        s.light,
                        theme == ThemeSetting::Light,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.set_theme(ThemeSetting::Light, window, cx);
                        }),
                    )),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(setting_label(p, s.theme_preset))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(4.))
                            .child(filter_pill_button(
                                "theme-preset-default",
                                s.preset_default,
                                theme_preset == ThemePreset::Default,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.update_settings(cx, |settings| {
                                        settings.theme_preset = ThemePreset::Default
                                    })
                                }),
                            ))
                            .child(filter_pill_button(
                                "theme-preset-nord",
                                s.preset_nord,
                                theme_preset == ThemePreset::Nord,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.update_settings(cx, |settings| {
                                        settings.theme_preset = ThemePreset::Nord
                                    })
                                }),
                            ))
                            .child(filter_pill_button(
                                "theme-preset-warm",
                                s.preset_warm,
                                theme_preset == ThemePreset::Warm,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.update_settings(cx, |settings| {
                                        settings.theme_preset = ThemePreset::Warm
                                    })
                                }),
                            ))
                            .child(filter_pill_button(
                                "theme-preset-contrast",
                                s.preset_contrast,
                                theme_preset == ThemePreset::Contrast,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.update_settings(cx, |settings| {
                                        settings.theme_preset = ThemePreset::Contrast
                                    })
                                }),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(setting_label(p, s.accent))
                    .child(accent_row),
            )
            .child(settings_row(
                setting_label(p, s.material),
                segmented_group(p)
                    .child(segmented_button(
                        "material-mica",
                        s.mica,
                        backdrop == Backdrop::Mica,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.set_backdrop(Backdrop::Mica, window, cx);
                        }),
                    ))
                    .child(segmented_button(
                        "material-solid",
                        s.solid,
                        backdrop == Backdrop::Solid,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.set_backdrop(Backdrop::Solid, window, cx);
                        }),
                    )),
            ));

        let format_group = settings_group(p, true)
            .child(settings_heading(p, s.settings_time_date))
            .child(settings_row(
                setting_label(p, s.time_format),
                segmented_group(p)
                    .child(segmented_button(
                        "time-format-24",
                        s.time_24h,
                        time_format == TimeFormat::H24,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.update_settings(cx, |settings| {
                                settings.time_format = TimeFormat::H24
                            })
                        }),
                    ))
                    .child(segmented_button(
                        "time-format-12",
                        s.time_12h,
                        time_format == TimeFormat::H12,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.update_settings(cx, |settings| {
                                settings.time_format = TimeFormat::H12
                            })
                        }),
                    )),
            ))
            .child(settings_row(
                setting_label(p, s.first_day_of_week),
                segmented_group(p)
                    .child(segmented_button(
                        "first-day-monday",
                        weekday_short(1, self.lang),
                        first_day == FirstDayOfWeek::Monday,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.update_settings(cx, |settings| {
                                settings.first_day_of_week = FirstDayOfWeek::Monday
                            })
                        }),
                    ))
                    .child(segmented_button(
                        "first-day-sunday",
                        weekday_short(7, self.lang),
                        first_day == FirstDayOfWeek::Sunday,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.update_settings(cx, |settings| {
                                settings.first_day_of_week = FirstDayOfWeek::Sunday
                            })
                        }),
                    )),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(setting_label(p, s.date_format))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(4.))
                            .child(filter_pill_button(
                                "date-format-locale",
                                s.date_format_locale,
                                date_format == DateFormat::Locale,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.update_settings(cx, |settings| {
                                        settings.date_format = DateFormat::Locale
                                    })
                                }),
                            ))
                            .child(filter_pill_button(
                                "date-format-dmy",
                                "DD.MM.YYYY",
                                date_format == DateFormat::Dmy,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.update_settings(cx, |settings| {
                                        settings.date_format = DateFormat::Dmy
                                    })
                                }),
                            ))
                            .child(filter_pill_button(
                                "date-format-mdy",
                                "MM/DD/YYYY",
                                date_format == DateFormat::Mdy,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.update_settings(cx, |settings| {
                                        settings.date_format = DateFormat::Mdy
                                    })
                                }),
                            ))
                            .child(filter_pill_button(
                                "date-format-ymd",
                                "YYYY-MM-DD",
                                date_format == DateFormat::Ymd,
                                p,
                                cx.listener(|this, _, _, cx| {
                                    this.update_settings(cx, |settings| {
                                        settings.date_format = DateFormat::Ymd
                                    })
                                }),
                            )),
                    ),
            )
            .child(settings_row(
                setting_label(p, s.day_start),
                Select::new(&self.day_start_select)
                    .w(px(78.))
                    .h(px(28.))
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(p.border_strong)
                    .bg(p.elevated)
                    .text_color(p.text_primary)
                    .text_size(px(11.5))
                    .accessibility_label(s.day_start)
                    .menu_max_h(px(240.)),
            ))
            .child(
                div()
                    .text_size(px(11.))
                    .line_height(relative(1.35))
                    .text_color(p.text_tertiary)
                    .child(s.day_start_hint),
            );

        let display_group = settings_group(p, false)
            .child(settings_heading(p, s.settings_task_list))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(setting_label(p, s.default_sort))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(4.))
                            .child(with_tooltip(
                                filter_pill_button(
                                    "sort-smart",
                                    s.sort_smart,
                                    sort_mode == SortMode::Smart,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_settings(cx, |settings| {
                                            settings.sort_mode = SortMode::Smart
                                        })
                                    }),
                                )
                                .aria_description(s.sort_smart_hint),
                                s.sort_smart_hint,
                            ))
                            .child(with_tooltip(
                                filter_pill_button(
                                    "sort-manual",
                                    s.sort_manual,
                                    sort_mode == SortMode::Manual,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_settings(cx, |settings| {
                                            settings.sort_mode = SortMode::Manual
                                        })
                                    }),
                                )
                                .aria_description(s.sort_manual_hint),
                                s.sort_manual_hint,
                            ))
                            .child(with_tooltip(
                                filter_pill_button(
                                    "sort-priority",
                                    s.sort_priority,
                                    sort_mode == SortMode::Priority,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_settings(cx, |settings| {
                                            settings.sort_mode = SortMode::Priority
                                        })
                                    }),
                                )
                                .aria_description(s.sort_priority_hint),
                                s.sort_priority_hint,
                            ))
                            .child(with_tooltip(
                                filter_pill_button(
                                    "sort-time",
                                    s.sort_time,
                                    sort_mode == SortMode::Time,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_settings(cx, |settings| {
                                            settings.sort_mode = SortMode::Time
                                        })
                                    }),
                                )
                                .aria_description(s.sort_time_hint),
                                s.sort_time_hint,
                            )),
                    ),
            )
            .child(settings_row(
                setting_label(p, s.hide_completed),
                setting_switch(
                    "hide-completed-toggle",
                    hide_completed,
                    s.hide_completed,
                    p,
                    cx.entity().downgrade(),
                    |this, next, _window, cx| {
                        this.update_settings(cx, move |settings| settings.hide_completed = next)
                    },
                ),
            ))
            .child(settings_row(
                setting_label(p, s.hide_notes),
                setting_switch(
                    "hide-notes-toggle",
                    hide_notes,
                    s.hide_notes,
                    p,
                    cx.entity().downgrade(),
                    |this, next, _window, cx| {
                        this.update_settings(cx, move |settings| settings.hide_notes = next)
                    },
                ),
            ));

        let minute_options = [0u16, 5, 10, 15, 30, 60];
        let notifications_group = settings_group(p, true)
            .child(settings_row(
                setting_label(p, s.notifications),
                setting_switch(
                    "notifications-toggle",
                    notifications,
                    s.notifications,
                    p,
                    weak,
                    |this, next, _window, cx| this.set_notifications_enabled(next, cx),
                ),
            ))
            .child(settings_row(
                setting_label(p, s.notification_sound),
                setting_switch(
                    "notification-sound-toggle",
                    notification_sound,
                    s.notification_sound,
                    p,
                    cx.entity().downgrade(),
                    |this, next, _window, cx| {
                        this.update_settings(cx, move |settings| settings.notification_sound = next)
                    },
                ),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(setting_label(p, s.remind_before))
                    .child(div().flex().flex_wrap().gap(px(4.)).children(
                        minute_options.into_iter().map(|minutes| {
                            filter_pill_button(
                                format!("remind-before-{minutes}"),
                                remind_before_label(minutes, self.lang),
                                remind_before == minutes,
                                p,
                                cx.listener(move |this, _, _, cx| {
                                    this.update_settings(cx, move |settings| {
                                        settings.remind_before_minutes = minutes
                                    })
                                }),
                            )
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(setting_label(p, s.reminder_repeat))
                    .child(div().flex().flex_wrap().gap(px(4.)).children(
                        minute_options.into_iter().map(|minutes| {
                            filter_pill_button(
                                format!("repeat-reminder-{minutes}"),
                                repeat_interval_label(minutes, self.lang),
                                repeat_minutes == minutes,
                                p,
                                cx.listener(move |this, _, _, cx| {
                                    this.update_settings(cx, move |settings| {
                                        settings.reminder_repeat_minutes = minutes
                                    })
                                }),
                            )
                        }),
                    )),
            )
            .child(settings_row(
                setting_label(p, s.quiet_hours),
                setting_switch(
                    "quiet-hours-toggle",
                    quiet_hours,
                    s.quiet_hours,
                    p,
                    cx.entity().downgrade(),
                    |this, next, _window, cx| {
                        this.update_settings(cx, move |settings| {
                            settings.quiet_hours_enabled = next
                        })
                    },
                ),
            ))
            .when(quiet_hours, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(p.text_tertiary)
                                .child(s.quiet_from),
                        )
                        .child(compact_hour_select(
                            &self.quiet_start_select,
                            s.quiet_from,
                            p,
                        ))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(p.text_tertiary)
                                .child(s.quiet_to),
                        )
                        .child(compact_hour_select(&self.quiet_end_select, s.quiet_to, p)),
                )
            });

        let mut content = div().flex().flex_col();
        match self.settings_section {
            GeneralSection::Appearance => {
                content = content.child(general_group);
            }
            GeneralSection::Tasks => {
                content = content.child(display_group).child(format_group);
            }
            GeneralSection::Reminders => {
                content = content.child(notifications_group);
            }
        }
        content
    }

    fn render_general_sections(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id("settings-general-sections")
            .role(Role::Group)
            .aria_label(s.settings_general_sections)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(3.))
            .p(px(3.))
            .mx(px(12.))
            .mt(px(6.))
            .rounded(px(5.))
            .border_1()
            .border_color(p.border_subtle)
            .bg(p.card)
            .child(self.general_section_button(
                "general-section-appearance",
                s.settings_section_appearance,
                GeneralSection::Appearance,
                p,
                cx,
            ))
            .child(self.general_section_button(
                "general-section-tasks",
                s.settings_section_tasks,
                GeneralSection::Tasks,
                p,
                cx,
            ))
            .child(self.general_section_button(
                "general-section-reminders",
                s.settings_section_reminders,
                GeneralSection::Reminders,
                p,
                cx,
            ))
    }

    fn general_section_button(
        &self,
        id: &'static str,
        label: &'static str,
        section: GeneralSection,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.settings_section == section;
        with_tooltip(
            div()
                .id(id)
                .role(Role::Button)
                .tab_index(0)
                .focus_visible(move |style| style.border_color(p.accent))
                .aria_toggled(if active {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .aria_label(label)
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .justify_center()
                .min_h(px(24.))
                .px(px(4.))
                .rounded(px(4.))
                .border_1()
                .border_color(if active {
                    p.accent.opacity(0.45)
                } else {
                    rgba(0x00000000).into()
                })
                .bg(if active {
                    p.accent.opacity(0.12)
                } else {
                    rgba(0x00000000).into()
                })
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active { p.accent } else { p.text_secondary })
                .cursor_pointer()
                .hover(move |el| el.text_color(p.text_primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings_section = section;
                    cx.notify();
                }))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_center()
                        .child(label),
                ),
            label,
        )
    }

    fn render_settings_window(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pinned = self.store().settings().always_on_top;
        let mode = self.store().settings().window_mode;
        let pill_content = self.store().settings().pill_content;
        let pill_size = self.store().settings().pill_size;
        let pill_click = self.store().settings().pill_click_action;
        let close_to_tray = self.store().settings().close_to_tray;
        let mode_group = settings_group(p, false)
            .child(settings_row(
                setting_label(p, s.window_mode),
                segmented_group(p)
                    .child(segmented_button(
                        "window-mode-widget",
                        s.window_mode_widget,
                        mode == WindowMode::Widget,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.set_window_mode(WindowMode::Widget, cx);
                        }),
                    ))
                    .child(segmented_button(
                        "window-mode-window",
                        s.window_mode_window,
                        mode == WindowMode::Standard,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.set_window_mode(WindowMode::Standard, cx);
                        }),
                    )),
            ))
            .child(settings_row(
                setting_label(p, s.pin),
                setting_switch(
                    "pin-toggle",
                    pinned,
                    s.pin,
                    p,
                    cx.entity().downgrade(),
                    |this, next, _window, cx| this.set_pinned(next, cx),
                ),
            ))
            .child(
                div()
                    .text_size(px(11.))
                    .line_height(relative(1.35))
                    .text_color(p.text_tertiary)
                    .child(s.window_mode_hint),
            );

        let position_group = settings_group(p, false)
            .child(settings_heading(p, s.window_position))
            .child(
                div()
                    .flex()
                    .gap(px(5.))
                    .child(window_anchor_button(
                        "window-anchor-top-left",
                        WindowAnchor::TopLeft,
                        s.position_top_left,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.place_window(WindowAnchor::TopLeft, window, cx)
                        }),
                    ))
                    .child(window_anchor_button(
                        "window-anchor-top-right",
                        WindowAnchor::TopRight,
                        s.position_top_right,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.place_window(WindowAnchor::TopRight, window, cx)
                        }),
                    ))
                    .child(window_anchor_button(
                        "window-anchor-bottom-left",
                        WindowAnchor::BottomLeft,
                        s.position_bottom_left,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.place_window(WindowAnchor::BottomLeft, window, cx)
                        }),
                    ))
                    .child(window_anchor_button(
                        "window-anchor-bottom-right",
                        WindowAnchor::BottomRight,
                        s.position_bottom_right,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.place_window(WindowAnchor::BottomRight, window, cx)
                        }),
                    )),
            );

        let pill_group = settings_group(p, false)
            .child(settings_heading(p, s.pill))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(setting_label(p, s.pill_content))
                    .child(
                        div().flex().child(
                            segmented_group(p)
                                .child(segmented_button(
                                    "pill-content-progress",
                                    s.pill_content_progress,
                                    pill_content == PillContent::Progress,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_settings(cx, |settings| {
                                            settings.pill_content = PillContent::Progress
                                        })
                                    }),
                                ))
                                .child(segmented_button(
                                    "pill-content-next",
                                    s.pill_content_next,
                                    pill_content == PillContent::NextTask,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_settings(cx, |settings| {
                                            settings.pill_content = PillContent::NextTask
                                        })
                                    }),
                                ))
                                .child(segmented_button(
                                    "pill-content-both",
                                    s.pill_content_both,
                                    pill_content == PillContent::Both,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_settings(cx, |settings| {
                                            settings.pill_content = PillContent::Both
                                        })
                                    }),
                                )),
                        ),
                    ),
            )
            .child(settings_row(
                setting_label(p, s.pill_size),
                segmented_group(p)
                    .child(segmented_button(
                        "pill-size-small",
                        format!("S · {}", PillSize::Small.width()),
                        pill_size == PillSize::Small,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.update_settings(cx, |settings| {
                                settings.pill_size = PillSize::Small
                            })
                        }),
                    ))
                    .child(segmented_button(
                        "pill-size-medium",
                        format!("M · {}", PillSize::Medium.width()),
                        pill_size == PillSize::Medium,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.update_settings(cx, |settings| {
                                settings.pill_size = PillSize::Medium
                            })
                        }),
                    ))
                    .child(segmented_button(
                        "pill-size-large",
                        format!("L · {}", PillSize::Large.width()),
                        pill_size == PillSize::Large,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.update_settings(cx, |settings| {
                                settings.pill_size = PillSize::Large
                            })
                        }),
                    )),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(setting_label(p, s.pill_click))
                    .child(
                        div().flex().child(
                            segmented_group(p)
                                .child(segmented_button(
                                    "pill-click-expand",
                                    s.pill_click_expand,
                                    pill_click == PillClickAction::Expand,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_settings(cx, |settings| {
                                            settings.pill_click_action = PillClickAction::Expand
                                        })
                                    }),
                                ))
                                .child(segmented_button(
                                    "pill-click-complete",
                                    s.pill_click_complete,
                                    pill_click == PillClickAction::CompleteNext,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_settings(cx, |settings| {
                                            settings.pill_click_action =
                                                PillClickAction::CompleteNext
                                        })
                                    }),
                                ))
                                .child(segmented_button(
                                    "pill-click-none",
                                    s.pill_click_none,
                                    pill_click == PillClickAction::None,
                                    p,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_settings(cx, |settings| {
                                            settings.pill_click_action = PillClickAction::None
                                        })
                                    }),
                                )),
                        ),
                    ),
            );

        let close_group = settings_group(p, true)
            .child(settings_heading(p, s.close_behavior))
            .child(
                div().flex().child(
                    segmented_group(p)
                        .child(segmented_button(
                            "close-to-tray",
                            s.close_to_tray,
                            close_to_tray,
                            p,
                            cx.listener(|this, _, _, cx| {
                                this.update_settings(cx, |settings| settings.close_to_tray = true)
                            }),
                        ))
                        .child(segmented_button(
                            "close-exit",
                            s.close_exit,
                            !close_to_tray,
                            p,
                            cx.listener(|this, _, _, cx| {
                                this.update_settings(cx, |settings| settings.close_to_tray = false)
                            }),
                        )),
                ),
            );

        div()
            .id("settings-panel-window")
            .role(Role::TabPanel)
            .aria_label(s.settings_tab_window)
            .flex()
            .flex_col()
            .child(mode_group)
            .child(position_group)
            .when(mode == WindowMode::Widget, |el| el.child(pill_group))
            .when(mode == WindowMode::Standard, |el| {
                el.child(
                    div()
                        .py_2()
                        .text_size(px(11.))
                        .line_height(relative(1.35))
                        .text_color(p.text_tertiary)
                        .child(s.pill_window_mode_hint),
                )
            })
            .child(close_group)
    }

    fn render_settings_tags(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tags = self.store().data.tags.clone();
        let mut panel = settings_group(p, true)
            .id("settings-panel-tags")
            .role(Role::TabPanel)
            .aria_label(s.settings_tab_tags);

        if self.tag_draft.is_none() {
            panel = panel.child(settings_heading(p, s.tags));
        }

        if tags.is_empty() && self.tag_draft.is_none() {
            panel = panel.child(
                div()
                    .text_size(px(11.))
                    .text_color(p.text_tertiary)
                    .child(s.tags_empty_hint),
            );
        }

        if self.tag_draft.is_none() && !tags.is_empty() {
            let list = div()
                .flex()
                .flex_col()
                .gap_1()
                .children(tags.iter().map(|tag| {
                    let tag_id = tag.id;
                    let color = p.tag_color(&tag.color);
                    div()
                        .id(format!("tag-row-{tag_id}"))
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded(px(4.))
                        .border_1()
                        .border_color(p.border_subtle)
                        .bg(color.opacity(0.06))
                        .child(
                            div()
                                .flex_none()
                                .size(px(24.))
                                .rounded(px(4.))
                                .bg(color.opacity(0.16))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::new(tag_icon(&tag.icon))
                                        .size(px(13.))
                                        .text_color(color),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(11.5))
                                .text_color(p.text_primary)
                                .child(tag.name.clone()),
                        )
                        .child(icon_button_small(
                            format!("tag-edit-{tag_id}"),
                            IconName::Pencil,
                            s.edit,
                            p,
                            cx.listener(move |this, _, window, cx| {
                                this.open_tag_draft(Some(tag_id), window, cx)
                            }),
                        ))
                }));
            panel = panel.child(list);
        }

        if let Some(draft) = self.tag_draft.as_ref() {
            let draft_color = p.tag_color(&draft.color);
            let icon_picker =
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(TAG_ICON_KEYS.iter().map(|icon_key| {
                        let key = *icon_key;
                        let active = draft.icon == key;
                        with_tooltip(
                            div()
                                .id(format!("tag-icon-{key}"))
                                .role(Role::Button)
                                .tab_index(0)
                                .focus_visible(move |style| style.bg(p.card_hover))
                                .aria_label(tag_icon_label(key, self.lang))
                                .aria_toggled(if active {
                                    Toggled::True
                                } else {
                                    Toggled::False
                                })
                                .size(px(26.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(if active { draft_color } else { p.border_subtle })
                                .bg(if active {
                                    draft_color.opacity(0.16)
                                } else {
                                    p.card
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(move |el| el.bg(p.card_hover))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(draft) = this.tag_draft.as_mut() {
                                        draft.icon = key.to_string();
                                        draft.confirm_delete = false;
                                    }
                                    cx.notify();
                                }))
                                .child(Icon::new(tag_icon(key)).size(px(13.)).text_color(
                                    if active {
                                        draft_color
                                    } else {
                                        p.text_secondary
                                    },
                                )),
                            tag_icon_label(key, self.lang),
                        )
                    }));
            let color_picker = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.))
                .children(TAG_COLOR_KEYS.iter().map(|color_key| {
                    let key = *color_key;
                    let active = draft.color == key;
                    let color = p.tag_color(key);
                    with_tooltip(
                        div()
                            .id(format!("tag-color-{key}"))
                            .role(Role::Button)
                            .tab_index(0)
                            .focus_visible(move |style| style.bg(p.card_hover))
                            .aria_label(tag_color_label(key, self.lang))
                            .aria_toggled(if active {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                            .size(px(20.))
                            .rounded(px(999.))
                            .border_2()
                            .border_color(if active {
                                p.text_primary
                            } else {
                                p.border_subtle
                            })
                            .bg(color)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(draft) = this.tag_draft.as_mut() {
                                    draft.color = key.to_string();
                                    draft.confirm_delete = false;
                                }
                                cx.notify();
                            }))
                            .when(active, |el| {
                                el.child(
                                    Icon::new(IconName::Check)
                                        .size(px(11.))
                                        .text_color(foreground_for_hsla(color)),
                                )
                            }),
                        tag_color_label(key, self.lang),
                    )
                }));
            let footer = if draft.confirm_delete {
                let store = self.store();
                let tag_name = draft
                    .tag_id
                    .and_then(|tag_id| store.data.tag(tag_id))
                    .map(|tag| tag.name.clone())
                    .unwrap_or_default();
                let task_count = draft
                    .tag_id
                    .map(|tag_id| {
                        store
                            .data
                            .tasks
                            .iter()
                            .filter(|task| task.tag_id == Some(tag_id))
                            .count()
                    })
                    .unwrap_or(0);
                drop(store);
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(11.))
                            .text_color(p.danger)
                            .child(tag_delete_confirmation(self.lang, &tag_name, task_count)),
                    )
                    .child(secondary_button(
                        "tag-delete-cancel",
                        s.cancel,
                        p,
                        cx.listener(|this, _, _, cx| {
                            if let Some(draft) = this.tag_draft.as_mut() {
                                draft.confirm_delete = false;
                            }
                            cx.notify();
                        }),
                    ))
                    .child(danger_button(
                        "tag-delete-confirm",
                        s.delete,
                        s.confirm_delete_tag,
                        p,
                        cx.listener(|this, _, window, cx| this.delete_tag_draft(window, cx)),
                    ))
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .when(draft.tag_id.is_some(), |el| {
                        el.child(icon_danger_button(
                            "tag-delete",
                            IconName::Trash,
                            s.delete_tag,
                            p,
                            cx.listener(|this, _, window, cx| this.delete_tag_draft(window, cx)),
                        ))
                    })
                    .child(div().flex_1())
                    .child(secondary_button(
                        "tag-cancel",
                        s.cancel,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.tag_draft = None;
                            this.error = None;
                            window.focus(&this.overlay_focus, cx);
                            cx.notify();
                        }),
                    ))
                    .child(primary_button(
                        "tag-save",
                        s.save,
                        p,
                        cx.listener(|this, _, window, cx| this.save_tag_draft(window, cx)),
                    ))
            };
            panel = panel.child(
                div()
                    .id("tag-draft")
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p_2()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(p.border_strong)
                    .bg(p.card)
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_primary)
                            .child(if draft.tag_id.is_some() {
                                s.edit_tag
                            } else {
                                s.new_tag
                            }),
                    )
                    .child(setting_label(p, s.tag_name))
                    .child(compact_input(&draft.name, s.tag_name, p))
                    .child(setting_label(p, s.tag_icon))
                    .child(icon_picker)
                    .child(setting_label(p, s.tag_color))
                    .child(color_picker)
                    .child(footer),
            );
        } else {
            panel = panel.child(div().flex().child(icon_text_button(
                "tag-new",
                IconName::Plus,
                s.new_tag,
                false,
                p,
                cx.listener(|this, _, window, cx| this.open_tag_draft(None, window, cx)),
            )));
        }

        panel
    }

    fn render_settings_system(
        &self,
        p: Palette,
        s: &'static crate::i18n::Strings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let data_path = self.store().paths.data_dir.display().to_string();
        let data_path_display = compact_path(&data_path);
        let warnings = self.store().warnings.clone();
        let autostart = self.store().settings().autostart;
        let check_updates = self.store().settings().check_updates;
        let has_warnings = !warnings.is_empty();

        let shortcut_group = settings_group(p, false)
            .child(setting_label(p, s.shortcut))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(compact_input(&self.shortcut_input, s.shortcut, p).w_full()),
                    )
                    .child(secondary_button(
                        "shortcut-apply",
                        s.apply,
                        p,
                        cx.listener(|this, _, _, cx| this.apply_shortcut(cx)),
                    )),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .line_height(relative(1.35))
                    .text_color(p.text_tertiary)
                    .child(s.shortcut_helper),
            );

        let autostart_group = settings_group(p, false).child(settings_row(
            setting_label(p, s.autostart),
            setting_switch(
                "autostart-toggle",
                autostart,
                s.autostart,
                p,
                cx.entity().downgrade(),
                |this, next, _window, cx| this.set_autostart(next, cx),
            ),
        ));

        let folder_group = settings_group(p, false)
            .child(settings_heading(p, s.data_folder))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(with_tooltip(
                        div()
                            .id("data-folder-path")
                            .flex_1()
                            .min_w_0()
                            .h(px(26.))
                            .flex()
                            .items_center()
                            .px(px(8.))
                            .rounded(px(4.))
                            .bg(p.card)
                            .text_size(px(11.))
                            .text_color(p.text_secondary)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(data_path_display.clone()),
                        data_path,
                    ))
                    .child(icon_text_button(
                        "open-data-folder",
                        IconName::Folder,
                        s.open_folder,
                        false,
                        p,
                        cx.listener(|this, _, _, cx| this.open_data_folder(cx)),
                    )),
            );

        let (update_status_text, update_status_color, update_url) = match &self.update_state {
            Some(UpdateUiState::Checking) => {
                (Some(s.checking_updates.to_string()), p.text_secondary, None)
            }
            Some(UpdateUiState::UpToDate) => (
                Some(s.update_up_to_date.to_string()),
                p.text_secondary,
                None,
            ),
            Some(UpdateUiState::Failed) => (Some(s.update_failed.to_string()), p.danger, None),
            Some(UpdateUiState::Available { version, url }) => (
                Some(update_available_message(self.lang, version)),
                p.accent,
                Some(url.clone()),
            ),
            None => (None, p.text_secondary, None),
        };
        let updates_group = settings_group(p, true)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(settings_heading(p, s.updates))
                    .child(icon_text_button(
                        "check-updates-now",
                        IconName::RefreshCw,
                        s.check_now,
                        false,
                        p,
                        cx.listener(|this, _, _, cx| this.start_update_check(cx)),
                    )),
            )
            .when_some(update_status_text, |el, text| {
                el.child(
                    div()
                        .text_size(px(10.5))
                        .line_height(relative(1.35))
                        .text_color(update_status_color)
                        .child(text),
                )
            })
            .when_some(update_url, |el, url| {
                el.child(primary_button(
                    "update-download",
                    s.update_download,
                    p,
                    cx.listener(move |this, _, _, cx| this.open_update_url(url.clone(), cx)),
                ))
            })
            .child(settings_row(
                setting_label(p, s.check_updates),
                setting_switch(
                    "check-updates-toggle",
                    check_updates,
                    s.check_updates,
                    p,
                    cx.entity().downgrade(),
                    |this, next, _window, cx| this.set_check_updates(next, cx),
                ),
            ))
            .child(settings_row(
                setting_label(p, s.version),
                div()
                    .text_size(px(11.5))
                    .text_color(p.text_secondary)
                    .child(format!("DayLedge {}", env!("CARGO_PKG_VERSION"))),
            ));

        let warnings_group = has_warnings.then(|| {
            settings_group(p, false)
                .id("settings-warnings")
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.danger)
                        .child(
                            Icon::new(IconName::TriangleAlert)
                                .size(px(13.))
                                .text_color(p.danger),
                        )
                        .child(s.warnings),
                )
                .children(warnings.into_iter().map(|warning| {
                    let warning = self.localize_warning(&warning);
                    div()
                        .text_size(px(10.5))
                        .line_height(relative(1.45))
                        .text_color(p.text_secondary)
                        .child(warning)
                }))
        });

        div()
            .id("settings-panel-system")
            .role(Role::TabPanel)
            .aria_label(s.settings_tab_system)
            .flex()
            .flex_col()
            .when_some(warnings_group, |el, group| el.child(group))
            .child(shortcut_group)
            .child(autostart_group)
            .child(folder_group)
            .child(updates_group)
    }
}

fn settings_scroll_key(tab: SettingsTab, section: GeneralSection) -> &'static str {
    match tab {
        SettingsTab::General => match section {
            GeneralSection::Appearance => "general-appearance",
            GeneralSection::Tasks => "general-tasks",
            GeneralSection::Reminders => "general-reminders",
        },
        SettingsTab::Window => "window",
        SettingsTab::Tags => "tags",
        SettingsTab::System => "system",
    }
}

fn logical_client_size(window: &Window) -> Option<(f32, f32)> {
    let (width, height) = crate::win32::client_size(window)?;
    let scale = window.scale_factor().max(0.1);
    Some((width / scale, height / scale))
}

fn localize_error_message(lang: Lang, error: &str) -> String {
    let s = strings(lang);
    match error {
        "data is read-only" => s.read_only.to_string(),
        "title is required" => s.title_required.to_string(),
        "future occurrences cannot be completed" => s.future_occurrence.to_string(),
        "task is not scheduled on this date" => s.not_scheduled.to_string(),
        "one-off tasks can only be completed today" => s.one_off_today.to_string(),
        "one-off tasks cannot be skipped" => s.skip_one_off.to_string(),
        "archived tasks cannot be skipped" => s.skip_archived.to_string(),
        "completed occurrences cannot be skipped" => s.skip_completed.to_string(),
        "target date must not be in the past" => s.postpone_past.to_string(),
        "choose a different date" => s.postpone_same_date.to_string(),
        "completed tasks cannot be moved" => s.completed_cannot_move.to_string(),
        "task not found" | "task disappeared" => s.task_not_found.to_string(),
        "tag not found" => s.tag_not_found.to_string(),
        "tag name must not be empty" => s.tag_name_required.to_string(),
        "tag name must be at most 32 characters" => s.tag_name_too_long.to_string(),
        "tag name already exists" => s.tag_name_exists.to_string(),
        "at most 24 tags are supported" => s.tag_limit.to_string(),
        other
            if other.starts_with("unknown tag icon") || other.starts_with("unknown tag color") =>
        {
            s.tag_invalid.to_string()
        }
        "duplicate task id in order" => s.invalid_order.to_string(),
        "invalid global shortcut setting" => s.shortcut_invalid.to_string(),
        "accent_color must be #RRGGBB or empty" => s.accent_invalid.to_string(),
        other if other.starts_with("could not open data folder") => {
            s.open_folder_failed.to_string()
        }
        other if other.contains("autostart") => s.autostart_error.to_string(),
        other
            if other.starts_with("could not register global shortcut")
                || other.starts_with("global shortcuts unavailable") =>
        {
            s.shortcut_registered.to_string()
        }
        other
            if other.starts_with("data.json")
                || other.contains("data.json")
                || other.starts_with("could not ")
                || other.starts_with("serialize failed") =>
        {
            s.storage_error.to_string()
        }
        other => other.to_string(),
    }
}

fn localize_warning_message(lang: Lang, warning: &str) -> String {
    let s = strings(lang);
    if warning.contains("restored from backup") {
        s.warning_backup.to_string()
    } else if warning.contains("newer schema")
        || warning.contains("read-only")
        || warning.contains("writes are disabled")
        || warning.contains("backup uses schema")
    {
        s.read_only.to_string()
    } else if warning.contains("tray") {
        s.warning_tray.to_string()
    } else if warning.contains("autostart") {
        s.warning_autostart.to_string()
    } else if warning.contains("global shortcut")
        || warning.contains("global shortcuts")
        || warning.contains("hotkey")
    {
        s.warning_hotkey.to_string()
    } else if warning.contains("dropped invalid") || warning.contains("dropped duplicate") {
        s.warning_invalid_data.to_string()
    } else if warning.contains("could not ")
        || warning.contains("unreadable")
        || warning.contains("invalid")
        || warning.contains("serialize")
    {
        s.load_failed.to_string()
    } else {
        warning.to_string()
    }
}

fn calendar_marker_for_date(date: NaiveDate, today: NaiveDate, all_done: bool) -> CalendarMarker {
    if date > today {
        CalendarMarker::Upcoming
    } else if all_done {
        CalendarMarker::Done
    } else {
        CalendarMarker::Pending
    }
}

fn calendar_markers(
    data: &AppData,
    year: i32,
    month: u32,
    today: NaiveDate,
    hidden: &HashSet<Uuid>,
) -> HashMap<NaiveDate, CalendarMarker> {
    let month_view = crate::domain::engine::month_view(data, year, month);
    let mut marked = HashMap::new();
    for date in month_view.days_with_tasks {
        let mut any = false;
        let mut all_done = true;
        for task in &data.tasks {
            if task.archived || hidden.contains(&task.id) {
                continue;
            }
            if !crate::domain::engine::scheduled_on(&task.recurrence, task.start_date, date) {
                continue;
            }
            if data.is_skipped_on(task.id, date) {
                continue;
            }
            any = true;
            let done = match &task.recurrence {
                RecurrenceRule::Once { .. } => data.one_off_completions.contains_key(&task.id),
                _ => data.is_completed_on(task.id, date),
            };
            if !done {
                all_done = false;
                break;
            }
        }
        if any {
            marked.insert(date, calendar_marker_for_date(date, today, all_done));
        }
    }
    let today_day = filter_hidden_day_view(
        crate::domain::engine::day_view_at(data, today, today),
        hidden,
    );
    if let Some(marker) = calendar_day_marker(&today_day, today, today) {
        marked.insert(today, marker);
    }
    marked
}

fn calendar_day_marker(day: &DayView, date: NaiveDate, today: NaiveDate) -> Option<CalendarMarker> {
    if day.tasks.is_empty() {
        None
    } else {
        Some(calendar_marker_for_date(
            date,
            today,
            day.tasks.iter().all(|item| item.completed),
        ))
    }
}

fn filter_hidden_day_view(mut day: DayView, hidden: &HashSet<Uuid>) -> DayView {
    if hidden.is_empty() {
        return day;
    }
    day.tasks.retain(|item| !hidden.contains(&item.task.id));
    day.total_count = day.tasks.len() as u32;
    day.completed_count = day.tasks.iter().filter(|item| item.completed).count() as u32;
    day
}

fn filter_all_tasks(
    mut tasks: Vec<Task>,
    query: &str,
    status: AllStatusFilter,
    important_only: bool,
    tag_filter: TagFilter,
) -> Vec<Task> {
    match status {
        AllStatusFilter::All => {}
        AllStatusFilter::Active => tasks.retain(|task| !task.archived),
        AllStatusFilter::Archived => tasks.retain(|task| task.archived),
    }
    if important_only {
        tasks.retain(|task| task.priority == Priority::Important);
    }
    match tag_filter {
        TagFilter::All => {}
        TagFilter::None => tasks.retain(|task| task.tag_id.is_none()),
        TagFilter::Tag(id) => tasks.retain(|task| task.tag_id == Some(id)),
    }
    let query = query.trim().to_lowercase();
    if !query.is_empty() {
        tasks.retain(|task| {
            task.title.to_lowercase().contains(&query) || task.notes.to_lowercase().contains(&query)
        });
    }
    tasks
}

fn context_menu_actions_for(
    view: MainView,
    task: &Task,
    today: NaiveDate,
    tomorrow: NaiveDate,
    completed: bool,
) -> Vec<ContextMenuAction> {
    let once = matches!(task.recurrence, RecurrenceRule::Once { .. });
    let once_date = match &task.recurrence {
        RecurrenceRule::Once { date } => *date,
        _ => None,
    };
    let mut actions = vec![
        ContextMenuAction::Edit,
        ContextMenuAction::Duplicate,
        ContextMenuAction::TogglePin,
    ];
    if once && !completed {
        if once_date != Some(today) {
            actions.push(ContextMenuAction::MoveToday);
        }
        if once_date != Some(tomorrow) {
            actions.push(ContextMenuAction::MoveTomorrow);
        }
    }
    if !completed && view != MainView::Statistics && !(view == MainView::All && !once) {
        actions.push(ContextMenuAction::Postpone);
    }
    if view == MainView::Today && !once && !completed {
        actions.push(ContextMenuAction::Skip);
    }
    if !once && !completed {
        actions.push(ContextMenuAction::RemoveRecurrence);
    }
    if !completed {
        actions.push(ContextMenuAction::Priority);
    }
    actions.push(ContextMenuAction::Delete);
    actions
}

fn next_active_occurrence_date(data: &AppData, task: &Task, from: NaiveDate) -> NaiveDate {
    use crate::domain::engine::scheduled_on;
    for offset in 0..=3660 {
        let Some(date) = from.checked_add_signed(chrono::Duration::days(offset)) else {
            break;
        };
        if scheduled_on(&task.recurrence, task.start_date, date)
            && !data.is_completed_on(task.id, date)
            && !data.is_skipped_on(task.id, date)
        {
            return date;
        }
    }
    from
}

fn drag_compatible(
    source: &Task,
    target_priority: Priority,
    target_pinned: bool,
    target_reminder: bool,
    target_overdue: bool,
    mode: SortMode,
) -> bool {
    if source.pinned != target_pinned {
        return false;
    }
    match mode {
        SortMode::Manual => true,
        SortMode::Smart => {
            !target_overdue && !target_reminder && source.priority == target_priority
        }
        SortMode::Priority | SortMode::Time => false,
    }
}

fn shifted_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year
        .saturating_mul(12)
        .saturating_add(month.saturating_sub(1) as i32)
        .saturating_add(delta);
    (total.div_euclid(12), total.rem_euclid(12) as u32 + 1)
}

fn first_of_month(date: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap_or(date)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|date| date.pred_opt())
        .map(|date| date.day())
        .unwrap_or(28)
}

fn context_item(
    id: impl Into<ElementId>,
    label: impl Into<gpui::SharedString>,
    icon: IconName,
    danger: bool,
    selected: bool,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .tab_index(0)
        .focus_visible(move |style| style.bg(p.card_hover))
        .aria_label(label.clone())
        .aria_toggled(if selected {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .items_center()
        .gap_2()
        .h(px(28.))
        .px_2()
        .rounded(px(4.))
        .text_size(px(12.))
        .text_color(if danger { p.danger } else { p.text_primary })
        .cursor_pointer()
        .when(selected, |el| {
            el.bg(p.accent.opacity(0.14))
                .border_color(if danger { p.danger } else { p.accent })
        })
        .hover(move |el| el.bg(p.card_hover))
        .on_click(on_click)
        .child(Icon::new(icon).size(px(13.)).text_color(if danger {
            p.danger
        } else {
            p.text_secondary
        }))
        .child(label)
}

fn toast_row(
    id: impl Into<ElementId>,
    undo_id: impl Into<ElementId>,
    text: String,
    p: Palette,
    undo: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Status)
        .aria_label(text.clone())
        .occlude()
        .flex()
        .items_center()
        .gap_2()
        .max_w(px(270.))
        .p(px(8.))
        .pl(px(10.))
        .rounded(px(6.))
        .border_1()
        .border_color(p.border_strong)
        .bg(p.elevated)
        .shadow_lg()
        .child(
            div()
                .min_w_0()
                .max_w(px(210.))
                .text_ellipsis()
                .text_size(px(11.5))
                .text_color(p.text_primary)
                .child(text),
        )
        .child(
            div()
                .id(undo_id)
                .role(Role::Button)
                .tab_index(0)
                .focus_visible(move |style| style.bg(p.card_hover))
                .flex_none()
                .px_2()
                .py_1()
                .rounded(px(4.))
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.accent)
                .cursor_pointer()
                .hover(move |el| el.bg(p.accent.opacity(0.12)))
                .on_click(on_click)
                .child(undo),
        )
}

fn resolve_dark(setting: ThemeSetting, window: &Window) -> bool {
    match setting {
        ThemeSetting::Dark => true,
        ThemeSetting::Light => false,
        ThemeSetting::System => matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
    }
}

fn parse_u32(value: &str, min: u32, max: u32) -> Result<u32, ()> {
    let value = value.trim().parse::<u32>().map_err(|_| ())?;
    if (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(())
    }
}

fn icon_button(
    id: impl Into<ElementId>,
    icon: IconName,
    label: impl Into<gpui::SharedString>,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    with_tooltip(
        div()
            .id(id)
            .role(Role::Button)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_label(label.clone())
            .w(px(28.))
            .h(px(26.))
            .rounded(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_color(p.text_secondary)
            .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
            .on_click(on_click)
            .child(Icon::new(icon).size(px(14.)).text_color(p.text_secondary)),
        label,
    )
}

fn icon_button_small(
    id: impl Into<ElementId>,
    icon: IconName,
    label: impl Into<gpui::SharedString>,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    with_tooltip(
        div()
            .id(id)
            .role(Role::Button)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_label(label.clone())
            .w(px(24.))
            .h(px(22.))
            .rounded(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |el| el.bg(p.card_active))
            .on_click(on_click)
            .child(Icon::new(icon).size(px(13.)).text_color(p.text_secondary)),
        label,
    )
}

fn icon_toggle_button(
    id: impl Into<ElementId>,
    icon: IconName,
    label: impl Into<gpui::SharedString>,
    active: bool,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    with_tooltip(
        div()
            .id(id)
            .role(Role::Button)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_label(label.clone())
            .aria_toggled(if active {
                Toggled::True
            } else {
                Toggled::False
            })
            .w(px(28.))
            .h(px(26.))
            .rounded(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(active, |el| el.bg(p.card))
            .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
            .on_click(on_click)
            .child(Icon::new(icon).size(px(14.)).text_color(if active {
                p.accent
            } else {
                p.text_secondary
            })),
        label,
    )
}

fn window_anchor_button(
    id: &'static str,
    anchor: WindowAnchor,
    label: &'static str,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let dot = div()
        .absolute()
        .w(px(7.))
        .h(px(6.))
        .rounded(px(2.))
        .bg(p.accent);
    let dot = match anchor {
        WindowAnchor::TopLeft => dot.top(px(3.)).left(px(3.)),
        WindowAnchor::TopRight => dot.top(px(3.)).right(px(3.)),
        WindowAnchor::BottomLeft => dot.bottom(px(3.)).left(px(3.)),
        WindowAnchor::BottomRight => dot.bottom(px(3.)).right(px(3.)),
    };
    with_tooltip(
        div()
            .id(id)
            .role(Role::Button)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_label(label)
            .flex_1()
            .h(px(38.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .border_1()
            .border_color(p.border_subtle)
            .bg(p.card)
            .cursor_pointer()
            .hover(move |el| el.border_color(p.accent).bg(p.card_hover))
            .on_click(on_click)
            .child(
                div()
                    .relative()
                    .w(px(34.))
                    .h(px(22.))
                    .rounded(px(3.))
                    .border_1()
                    .border_color(p.border_strong)
                    .bg(p.card_active)
                    .child(dot),
            ),
        label,
    )
}

fn pill_button(
    id: impl Into<ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .tab_index(0)
        .focus_visible(move |style| style.bg(p.card_hover))
        .aria_label(label.clone())
        .aria_toggled(if active {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex_none()
        .px_2()
        .py_1()
        .rounded(px(999.))
        .border_1()
        .border_color(if active { p.accent } else { p.border_subtle })
        .bg(if active {
            p.accent.opacity(0.16)
        } else {
            p.card
        })
        .text_size(px(11.))
        .text_color(if active { p.accent } else { p.text_secondary })
        .cursor_pointer()
        .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
        .on_click(on_click)
        .child(label)
}

fn compact_pill_button(
    id: impl Into<ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .tab_index(0)
        .focus_visible(move |style| style.bg(p.card_hover))
        .aria_label(label.clone())
        .aria_toggled(if active {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex_none()
        .px(px(5.))
        .py(px(1.))
        .rounded(px(999.))
        .border_1()
        .border_color(if active { p.accent } else { p.border_subtle })
        .bg(if active {
            p.accent.opacity(0.16)
        } else {
            p.card
        })
        .text_size(px(10.5))
        .text_color(if active { p.accent } else { p.text_secondary })
        .cursor_pointer()
        .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
        .on_click(on_click)
        .child(label)
}

fn icon_pill_button(
    id: impl Into<ElementId>,
    icon: IconName,
    label: impl Into<gpui::SharedString>,
    active: bool,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .tab_index(0)
        .focus_visible(move |style| style.bg(p.card_hover))
        .aria_label(label.clone())
        .aria_toggled(if active {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .px_2()
        .py_1()
        .rounded(px(999.))
        .border_1()
        .border_color(if active { p.accent } else { p.border_subtle })
        .bg(if active {
            p.accent.opacity(0.16)
        } else {
            p.card
        })
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active { p.accent } else { p.text_secondary })
        .cursor_pointer()
        .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
        .on_click(on_click)
        .child(Icon::new(icon).size(px(11.)).text_color(if active {
            p.accent
        } else {
            p.text_secondary
        }))
        .child(label)
}

fn secondary_button(
    id: impl Into<ElementId>,
    label: impl Into<gpui::SharedString>,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    with_tooltip(
        div()
            .id(id)
            .role(Role::Button)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_label(label.clone())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .h(px(26.))
            .px(px(8.))
            .rounded(px(4.))
            .border_1()
            .border_color(p.border_subtle)
            .bg(p.card)
            .text_color(p.text_secondary)
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
            .on_click(on_click)
            .child(label.clone()),
        label,
    )
}

fn icon_danger_button(
    id: impl Into<ElementId>,
    icon: IconName,
    label: impl Into<gpui::SharedString>,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    with_tooltip(
        div()
            .id(id)
            .role(Role::Button)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_label(label.clone())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .h(px(26.))
            .px(px(8.))
            .rounded(px(4.))
            .border_1()
            .border_color(p.border_subtle)
            .bg(p.card)
            .text_color(p.danger)
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(move |el| el.bg(p.danger_bg))
            .on_click(on_click)
            .child(Icon::new(icon).size(px(12.)).text_color(p.danger))
            .child(label.clone()),
        label,
    )
}

fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<gpui::SharedString>,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .tab_index(0)
        .focus_visible(move |style| style.bg(p.card_hover))
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .h(px(26.))
        .px(px(8.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgba(0x00000000))
        .bg(p.accent)
        .text_color(p.accent_text)
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |el| el.bg(p.accent_hover))
        .on_click(on_click)
        .child(label)
}

fn danger_button(
    id: impl Into<ElementId>,
    label: impl Into<gpui::SharedString>,
    tooltip: impl Into<gpui::SharedString>,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    let tooltip: gpui::SharedString = tooltip.into();
    with_tooltip(
        div()
            .id(id)
            .role(Role::Button)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_label(tooltip.clone())
            .flex()
            .items_center()
            .justify_center()
            .h(px(26.))
            .px(px(8.))
            .rounded(px(4.))
            .border_1()
            .border_color(p.border_subtle)
            .bg(p.card)
            .text_color(p.danger)
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(move |el| el.bg(p.danger_bg))
            .on_click(on_click)
            .child(label),
        tooltip,
    )
}

fn compact_hour_select(
    state: &Entity<SelectState<SearchableVec<String>>>,
    label: &'static str,
    p: Palette,
) -> impl IntoElement {
    Select::new(state)
        .w(px(78.))
        .h(px(28.))
        .px(px(8.))
        .py(px(4.))
        .rounded(px(4.))
        .border_1()
        .border_color(p.border_strong)
        .bg(p.elevated)
        .text_color(p.text_primary)
        .text_size(px(11.5))
        .accessibility_label(label)
        .menu_max_h(px(240.))
}

fn setting_label(p: Palette, label: &'static str) -> impl IntoElement {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text_primary)
        .child(label)
}

fn settings_heading(p: Palette, label: &'static str) -> impl IntoElement {
    div()
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_tertiary)
        .child(label)
}

fn settings_group(p: Palette, last: bool) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(7.))
        .py_2()
        .when(!last, |el| el.border_b_1().border_color(p.border_subtle))
}

fn settings_row(label: impl IntoElement, control: impl IntoElement) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .min_h(px(26.))
        .child(div().flex_1().min_w_0().child(label))
        .child(div().flex_none().flex().items_center().child(control))
}

fn segmented_group(p: Palette) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(4.))
        .border_1()
        .border_color(p.border_subtle)
        .bg(p.card)
}

fn segmented_button(
    id: impl Into<ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .tab_index(0)
        .focus_visible(move |style| style.bg(p.card_hover))
        .aria_label(label.clone())
        .aria_toggled(if active {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_h(px(24.))
        .px(px(7.))
        .rounded(px(3.))
        .border_1()
        .border_color(if active {
            p.border_subtle
        } else {
            rgba(0x00000000).into()
        })
        .bg(if active {
            p.elevated
        } else {
            rgba(0x00000000).into()
        })
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active {
            p.text_primary
        } else {
            p.text_secondary
        })
        .cursor_pointer()
        .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
        .on_click(on_click)
        .child(label)
}

thread_local! {
    static TOOLTIPS_SUPPRESSED: Cell<bool> = const { Cell::new(false) };
}

fn set_tooltips_suppressed(suppressed: bool) {
    TOOLTIPS_SUPPRESSED.with(|flag| flag.set(suppressed));
}

fn with_tooltip<E: gpui::StatefulInteractiveElement + 'static>(
    el: E,
    label: impl Into<gpui::SharedString>,
) -> E {
    if TOOLTIPS_SUPPRESSED.with(|flag| flag.get()) {
        return el;
    }
    let label: gpui::SharedString = label.into();
    el.tooltip(move |window, cx| {
        let label = label.clone();
        Tooltip::new(label).max_w(px(240.)).build(window, cx)
    })
}

fn filter_pill_button(
    id: impl Into<ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let label: gpui::SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .tab_index(0)
        .focus_visible(move |style| style.bg(p.card_hover))
        .aria_label(label.clone())
        .aria_toggled(if active {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_h(px(24.))
        .px(px(8.))
        .rounded(px(999.))
        .border_1()
        .border_color(if active {
            p.accent.opacity(0.45)
        } else {
            p.border_subtle
        })
        .bg(if active {
            p.accent.opacity(0.12)
        } else {
            p.card
        })
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active { p.accent } else { p.text_secondary })
        .cursor_pointer()
        .hover(move |el| el.border_color(p.border_strong).text_color(p.text_primary))
        .on_click(on_click)
        .child(label)
}

#[allow(clippy::too_many_arguments)]
fn accent_swatch(
    id: impl Into<ElementId>,
    color: gpui::Hsla,
    label: impl Into<gpui::SharedString>,
    active: bool,
    foreground: gpui::Hsla,
    idle_icon: Option<IconName>,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    with_tooltip(
        div()
            .id(id)
            .role(Role::Button)
            .tab_index(0)
            .focus_visible(move |style| style.bg(p.card_hover))
            .aria_label(label.clone())
            .aria_toggled(if active {
                Toggled::True
            } else {
                Toggled::False
            })
            .size(px(24.))
            .flex_none()
            .rounded(px(4.))
            .border_1()
            .when(active, |el| el.border_2())
            .border_color(if active { p.accent } else { p.border_strong })
            .bg(color)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |el| el.border_color(if active { p.accent } else { p.text_tertiary }))
            .on_click(on_click)
            .when(active, |el| {
                el.child(
                    Icon::new(IconName::Check)
                        .size(px(11.))
                        .text_color(foreground),
                )
            })
            .when(!active, |el| {
                el.when_some(idle_icon, |el, icon| {
                    el.child(Icon::new(icon).size(px(12.)).text_color(foreground))
                })
            }),
        label,
    )
}

fn setting_switch(
    id: &'static str,
    checked: bool,
    label: &'static str,
    p: Palette,
    weak: WeakEntity<DayLedgeApp>,
    on_change: impl Fn(&mut DayLedgeApp, bool, &mut Window, &mut Context<DayLedgeApp>) + 'static,
) -> impl IntoElement {
    let transparent = rgba(0x00000000).into();
    gpui_base::Switch::new(id)
        .checked(checked)
        .accessibility_label(label)
        .on_change(move |next, _event, window, cx| {
            let _ = weak.update(cx, |this, cx| on_change(this, next, window, cx));
        })
        .flex()
        .flex_none()
        .items_center()
        .when(checked, |el| el.justify_end())
        .w(px(36.))
        .h(px(20.))
        .px(px(3.))
        .rounded(px(999.))
        .border_1()
        .border_color(if checked {
            transparent
        } else {
            p.border_strong
        })
        .bg(if checked { p.accent } else { p.card_active })
        .cursor_pointer()
        .hover(move |el| {
            el.border_color(if checked {
                transparent
            } else {
                p.text_tertiary
            })
        })
        .child(div().size(px(12.)).rounded(px(999.)).bg(if checked {
            p.accent_text
        } else {
            p.text_secondary
        }))
}

fn tag_filter_value(filter: TagFilter) -> String {
    match filter {
        TagFilter::All => "all".to_string(),
        TagFilter::None => "none".to_string(),
        TagFilter::Tag(id) => id.to_string(),
    }
}

fn parse_tag_filter(value: &str) -> TagFilter {
    match value {
        "all" => TagFilter::All,
        "none" => TagFilter::None,
        other => Uuid::parse_str(other)
            .map(TagFilter::Tag)
            .unwrap_or(TagFilter::All),
    }
}

fn tag_filter_choices(s: &crate::i18n::Strings, tags: &[Tag]) -> Vec<TagFilterChoice> {
    let mut choices = vec![
        TagFilterChoice {
            value: "all".to_string(),
            title: s.all_tags.to_string(),
        },
        TagFilterChoice {
            value: "none".to_string(),
            title: s.all_no_tag.to_string(),
        },
    ];
    choices.extend(tags.iter().map(|tag| TagFilterChoice {
        value: tag.id.to_string(),
        title: tag.name.clone(),
    }));
    choices
}

fn error_banner(id: &'static str, message: String, p: Palette) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Alert)
        .p_2()
        .rounded(px(4.))
        .bg(p.danger_bg)
        .flex()
        .items_start()
        .gap(px(6.))
        .text_size(px(11.))
        .line_height(relative(1.35))
        .text_color(p.danger)
        .child(
            div().flex_none().child(
                Icon::new(IconName::TriangleAlert)
                    .size(px(13.))
                    .text_color(p.danger),
            ),
        )
        .child(div().flex_1().min_w_0().child(message))
}

fn app_input(state: &Entity<InputState>, aria_label: &'static str, p: Palette) -> Input {
    Input::new(state)
        .h(px(32.))
        .px(px(9.))
        .py(px(6.))
        .rounded(px(4.))
        .border_1()
        .border_color(p.border_strong)
        .bg(p.elevated)
        .text_color(p.text_primary)
        .text_size(px(13.))
        .aria_label(aria_label)
}

fn compact_input(state: &Entity<InputState>, aria_label: &'static str, p: Palette) -> Input {
    Input::new(state)
        .h(px(26.))
        .px(px(7.))
        .py(px(0.))
        .rounded(px(4.))
        .border_1()
        .border_color(p.border_strong)
        .bg(p.elevated)
        .text_color(p.text_primary)
        .text_size(px(11.5))
        .aria_label(aria_label)
}

fn compact_path(path: &str) -> String {
    let components: Vec<&str> = path
        .split(['\\', '/'])
        .filter(|component| !component.is_empty())
        .collect();
    if components.len() <= 2 {
        path.to_string()
    } else {
        format!("…\\{}", components[components.len() - 2..].join("\\"))
    }
}

fn to_jiff_date(date: NaiveDate) -> Option<jiff::civil::Date> {
    let year = i16::try_from(date.year()).ok()?;
    let month = i8::try_from(date.month()).ok()?;
    let day = i8::try_from(date.day()).ok()?;
    jiff::civil::Date::new(year, month, day).ok()
}

fn from_jiff_date(date: jiff::civil::Date) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(date.year() as i32, date.month() as u32, date.day() as u32)
}

fn to_jiff_time(time: NaiveTime) -> Option<jiff::civil::Time> {
    let hour = i8::try_from(time.hour()).ok()?;
    let minute = i8::try_from(time.minute()).ok()?;
    let second = i8::try_from(time.second()).ok()?;
    jiff::civil::Time::new(hour, minute, second, 0).ok()
}

fn date_mask_order(lang: Lang, format: DateFormat) -> [DateSegment; 3] {
    match format {
        DateFormat::Locale if lang == Lang::En => {
            [DateSegment::Month, DateSegment::Day, DateSegment::Year]
        }
        DateFormat::Locale | DateFormat::Dmy => {
            [DateSegment::Day, DateSegment::Month, DateSegment::Year]
        }
        DateFormat::Mdy => [DateSegment::Month, DateSegment::Day, DateSegment::Year],
        DateFormat::Ymd => [DateSegment::Year, DateSegment::Month, DateSegment::Day],
    }
}

fn date_separator(lang: Lang, format: DateFormat) -> &'static str {
    match format {
        DateFormat::Locale if lang == Lang::En => "/",
        DateFormat::Locale | DateFormat::Dmy => ".",
        DateFormat::Mdy => "/",
        DateFormat::Ymd => "-",
    }
}

fn hour_picker_label(hour: u32, format: TimeFormat, lang: Lang) -> String {
    match format {
        TimeFormat::H24 => format!("{hour:02}"),
        TimeFormat::H12 => {
            let hour_of_day = hour % 24;
            let hour12 = match hour_of_day % 12 {
                0 => 12,
                other => other,
            };
            let strings = strings(lang);
            let suffix = if hour_of_day < 12 {
                strings.time_am
            } else {
                strings.time_pm
            };
            format!("{hour12} {suffix}")
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn postpone_date_segment(
    id: &'static str,
    text: String,
    placeholder: bool,
    selected: bool,
    width: f32,
    focus: FocusHandle,
    segment: DateSegment,
    p: Palette,
    cx: &mut Context<DayLedgeApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(24.))
        .w(px(width))
        .rounded(px(3.))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if placeholder {
            p.text_tertiary
        } else {
            p.text_primary
        })
        .when(selected, |el| {
            el.bg(p.accent.opacity(0.22)).text_color(p.text_primary)
        })
        .cursor_text()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                window.focus(&focus, cx);
                if let Some(state) = this.postpone.as_mut() {
                    state.error = None;
                    state.date.select_segment(segment);
                }
                cx.notify();
            }),
        )
        .child(text)
}

#[allow(clippy::too_many_arguments)]
fn date_mask_segment(
    id: &'static str,
    text: String,
    placeholder: bool,
    selected: bool,
    width: f32,
    focus: FocusHandle,
    segment: DateSegment,
    p: Palette,
    cx: &mut Context<DayLedgeApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(24.))
        .w(px(width))
        .rounded(px(3.))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if placeholder {
            p.text_tertiary
        } else {
            p.text_primary
        })
        .when(selected, |el| {
            el.bg(p.accent.opacity(0.22)).text_color(p.text_primary)
        })
        .cursor_text()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                window.focus(&focus, cx);
                if let Some(editor) = this.editor.as_mut() {
                    editor.error = None;
                    editor.once_date.select_segment(segment);
                }
                cx.notify();
            }),
        )
        .child(text)
}

fn scroll_time_column(handle: &ScrollHandle, index: usize, count: usize) {
    const ROW_H: f32 = 22.;
    const GAP: f32 = 1.;
    const VISIBLE_ROWS: usize = 8;
    const VIEW_H: f32 = 183.;
    let step = ROW_H + GAP;
    let content = (count as f32 * step - GAP).max(VIEW_H);
    let max = content - VIEW_H;
    let start = index
        .saturating_sub(2)
        .min(count.saturating_sub(VISIBLE_ROWS));
    let offset = (start as f32 * step).clamp(0., max);
    handle.set_offset(point(px(0.), px(-offset)));
}

#[allow(clippy::too_many_arguments)]
fn time_picker_popup(
    p: Palette,
    s: &'static crate::i18n::Strings,
    lang: Lang,
    time_format: TimeFormat,
    selected_hour: u32,
    selected_minute: u32,
    time_entity: Entity<TimeFieldState>,
    weak: WeakEntity<DayLedgeApp>,
    hour_scroll: &ScrollHandle,
    minute_scroll: &ScrollHandle,
) -> AnyElement {
    let hour_time_entity = time_entity.clone();
    let hour_weak = weak.clone();
    let hour_rows = (0..24u32).map(move |hour| {
        let entity = hour_time_entity.clone();
        let weak = hour_weak.clone();
        div()
            .id(format!("time-picker-hour-{hour}"))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .h(px(22.))
            .rounded(px(3.))
            .text_size(px(11.5))
            .text_color(if hour == selected_hour {
                p.accent
            } else {
                p.text_secondary
            })
            .when(hour == selected_hour, |el| el.bg(p.accent.opacity(0.16)))
            .cursor_pointer()
            .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
            .on_click(move |_, window, cx| {
                let minute = entity.read(cx).time().minute();
                if let Ok(time) = jiff::civil::Time::new(hour as i8, minute, 0, 0) {
                    entity.update(cx, |state, cx| state.set_time(time, window, cx));
                }
                let _ = weak.update(cx, |_, cx| cx.notify());
            })
            .child(hour_picker_label(hour, time_format, lang))
    });
    let minute_rows = (0..60u32).map(|minute| {
        let entity = time_entity.clone();
        let weak = weak.clone();
        div()
            .id(format!("time-picker-minute-{minute}"))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .h(px(22.))
            .rounded(px(3.))
            .text_size(px(11.5))
            .text_color(if minute == selected_minute {
                p.accent
            } else {
                p.text_secondary
            })
            .when(minute == selected_minute, |el| {
                el.bg(p.accent.opacity(0.16))
            })
            .cursor_pointer()
            .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
            .on_click(move |_, window, cx| {
                let hour = entity.read(cx).time().hour();
                if let Ok(time) = jiff::civil::Time::new(hour, minute as i8, 0, 0) {
                    entity.update(cx, |state, cx| state.set_time(time, window, cx));
                }
                let _ = weak.update(cx, |_, cx| cx.notify());
            })
            .child(format!("{minute:02}"))
    });
    let hour_column = div()
        .relative()
        .w(px(58.))
        .h(px(183.))
        .child(
            div()
                .id("time-picker-hours")
                .size_full()
                .track_scroll(hour_scroll)
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(1.))
                .children(hour_rows),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .child(Scrollbar::vertical(hour_scroll)),
        );
    let minute_column = div()
        .relative()
        .w(px(58.))
        .h(px(183.))
        .child(
            div()
                .id("time-picker-minutes")
                .size_full()
                .track_scroll(minute_scroll)
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(1.))
                .children(minute_rows),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .child(Scrollbar::vertical(minute_scroll)),
        );
    div()
        .flex()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(p.text_tertiary)
                        .child(s.hours),
                )
                .child(hour_column),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(p.text_tertiary)
                        .child(s.minutes),
                )
                .child(minute_column),
        )
        .into_any_element()
}

fn effective_accent_hex(dark: bool, setting: &str) -> String {
    format!(
        "#{:06x}",
        crate::theme::effective_accent_rgb(dark, setting.trim())
    )
}

fn hsla_to_hex_rgb(color: gpui::Hsla) -> String {
    let rgba = gpui::Rgba::from(color);
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(rgba.r),
        channel(rgba.g),
        channel(rgba.b)
    )
}

fn reorder_ids(mut ids: Vec<Uuid>, source: Uuid, target: Uuid, before: bool) -> Option<Vec<Uuid>> {
    if source == target {
        return None;
    }
    let from = ids.iter().position(|id| *id == source)?;
    if !ids.contains(&target) {
        return None;
    }
    let moved = ids.remove(from);
    let target_pos = ids.iter().position(|id| *id == target)?;
    let insert_at = if before { target_pos } else { target_pos + 1 }.min(ids.len());
    ids.insert(insert_at, moved);
    Some(ids)
}

fn parse_hex_u32(value: &str) -> Option<u32> {
    let raw = value.trim().strip_prefix('#')?;
    if raw.len() != 6 {
        return None;
    }
    u32::from_str_radix(raw, 16).ok()
}

fn hex_color(value: &str) -> gpui::Hsla {
    rgb(parse_hex_u32(value).unwrap_or(0x60cdff)).into()
}

fn foreground_for_hsla(color: gpui::Hsla) -> gpui::Hsla {
    let rgba = gpui::Rgba::from(color);
    let channel = |value: f32| {
        let normalized = value.clamp(0., 1.);
        if normalized <= 0.04045 {
            normalized / 12.92
        } else {
            ((normalized + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * channel(rgba.r) + 0.7152 * channel(rgba.g) + 0.0722 * channel(rgba.b);
    if luminance > 0.179 {
        rgb(0x000000).into()
    } else {
        rgb(0xffffff).into()
    }
}

fn swatch_foreground(value: &str) -> gpui::Hsla {
    crate::theme::accent_foreground(parse_hex_u32(value).unwrap_or(0))
}

fn icon_text_button(
    id: impl Into<ElementId>,
    icon: IconName,
    label: impl Into<gpui::SharedString>,
    active: bool,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    div()
        .id(id)
        .role(Role::Button)
        .tab_index(0)
        .focus_visible(move |style| style.bg(p.card_hover))
        .aria_label(label.clone())
        .aria_toggled(if active {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .items_center()
        .justify_center()
        .gap(px(4.))
        .h(px(26.))
        .px(px(8.))
        .rounded(px(4.))
        .border_1()
        .border_color(if active { p.accent } else { p.border_subtle })
        .bg(if active {
            p.accent.opacity(0.16)
        } else {
            p.card
        })
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active { p.accent } else { p.text_secondary })
        .cursor_pointer()
        .hover(move |el| el.bg(p.card_hover).text_color(p.text_primary))
        .on_click(on_click)
        .child(Icon::new(icon).size(px(12.)).text_color(if active {
            p.accent
        } else {
            p.text_secondary
        }))
        .child(label)
}

fn field_label(p: Palette, label: &'static str) -> impl IntoElement {
    div()
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_secondary)
        .child(label)
}

fn editor_tag_chip(
    id: impl Into<ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
    color: Option<gpui::Hsla>,
    icon: Option<IconName>,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label: gpui::SharedString = label.into();
    let color = color.unwrap_or(p.accent);
    div()
        .id(id)
        .role(Role::Button)
        .tab_index(0)
        .focus_visible(move |style| style.bg(p.card_hover))
        .aria_label(label.clone())
        .aria_toggled(if active {
            Toggled::True
        } else {
            Toggled::False
        })
        .flex()
        .items_center()
        .gap(px(4.))
        .min_h(px(26.))
        .px(px(8.))
        .rounded(px(999.))
        .border_1()
        .border_color(if active {
            color.opacity(0.55)
        } else {
            p.border_subtle
        })
        .bg(if active { color.opacity(0.14) } else { p.card })
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active { color } else { p.text_secondary })
        .cursor_pointer()
        .hover(move |el| {
            el.border_color(if active {
                color.opacity(0.55)
            } else {
                p.border_strong
            })
            .text_color(if active { color } else { p.text_primary })
        })
        .on_click(on_click)
        .when_some(icon, |el, icon| {
            el.child(Icon::new(icon).size(px(11.)).text_color(if active {
                color
            } else {
                p.text_secondary
            }))
        })
        .child(label)
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;

    fn sample_ids() -> Vec<Uuid> {
        (1..=4).map(Uuid::from_u128).collect()
    }

    #[test]
    fn reorder_places_source_before_target_when_moving_down() {
        let ids = sample_ids();
        let result = reorder_ids(ids.clone(), ids[0], ids[2], true).unwrap();
        assert_eq!(result, vec![ids[1], ids[0], ids[2], ids[3]]);
    }

    #[test]
    fn reorder_places_source_after_target_when_moving_down() {
        let ids = sample_ids();
        let result = reorder_ids(ids.clone(), ids[0], ids[2], false).unwrap();
        assert_eq!(result, vec![ids[1], ids[2], ids[0], ids[3]]);
    }

    #[test]
    fn reorder_places_source_before_target_when_moving_up() {
        let ids = sample_ids();
        let result = reorder_ids(ids.clone(), ids[3], ids[1], true).unwrap();
        assert_eq!(result, vec![ids[0], ids[3], ids[1], ids[2]]);
    }

    #[test]
    fn reorder_places_source_after_target_when_moving_up() {
        let ids = sample_ids();
        let result = reorder_ids(ids.clone(), ids[3], ids[1], false).unwrap();
        assert_eq!(result, vec![ids[0], ids[1], ids[3], ids[2]]);
    }

    #[test]
    fn reorder_ignores_missing_or_same_target() {
        let ids = sample_ids();
        let first = ids[0];
        assert!(reorder_ids(ids.clone(), first, first, true).is_none());
        assert!(reorder_ids(ids.clone(), first, Uuid::from_u128(99), true).is_none());
        assert!(reorder_ids(ids, Uuid::from_u128(99), first, true).is_none());
    }

    #[test]
    fn tag_filter_values_round_trip() {
        let tag = Uuid::from_u128(42);
        assert!(matches!(
            parse_tag_filter(&tag_filter_value(TagFilter::Tag(tag))),
            TagFilter::Tag(id) if id == tag
        ));
        assert!(matches!(
            parse_tag_filter(&tag_filter_value(TagFilter::All)),
            TagFilter::All
        ));
        assert!(matches!(
            parse_tag_filter(&tag_filter_value(TagFilter::None)),
            TagFilter::None
        ));
        assert!(matches!(parse_tag_filter("not-a-uuid"), TagFilter::All));
    }

    #[test]
    fn jiff_dates_round_trip_with_chrono_dates() {
        for (year, month, day) in [
            (2026, 12, 15),
            (2024, 2, 29),
            (1970, 1, 1),
            (2000, 2, 29),
            (2099, 12, 31),
        ] {
            let date = date(year, month, day);
            let civil = to_jiff_date(date).expect("jiff date");
            assert_eq!(
                (
                    civil.year() as i32,
                    civil.month() as u32,
                    civil.day() as u32
                ),
                (year, month, day)
            );
            assert_eq!(from_jiff_date(civil), Some(date));
        }
        let out_of_range = date(40000, 1, 1);
        assert!(to_jiff_date(out_of_range).is_none());
    }

    #[test]
    fn compact_path_keeps_the_last_two_components() {
        assert_eq!(
            compact_path(r"C:\Users\ripru\AppData\Roaming\DayLedge"),
            r"…\Roaming\DayLedge"
        );
        assert_eq!(compact_path(r"C:\DayLedge"), r"C:\DayLedge");
        assert_eq!(compact_path("DayLedge"), "DayLedge");
    }

    #[test]
    fn time_column_scroll_aligns_selected_row_inside_viewport() {
        let handle = ScrollHandle::new();
        scroll_time_column(&handle, 0, 24);
        assert_eq!(handle.offset(), point(px(0.), px(0.)));
        scroll_time_column(&handle, 9, 24);
        assert_eq!(handle.offset(), point(px(0.), px(-161.)));
        scroll_time_column(&handle, 23, 24);
        assert_eq!(handle.offset(), point(px(0.), px(-368.)));
        scroll_time_column(&handle, 30, 60);
        assert_eq!(handle.offset(), point(px(0.), px(-644.)));
    }

    #[test]
    fn effective_accent_hex_uses_theme_default_only_when_empty() {
        assert_eq!(effective_accent_hex(true, ""), "#60cdff");
        assert_eq!(effective_accent_hex(true, "   "), "#60cdff");
        assert_eq!(effective_accent_hex(false, ""), "#0067c0");
        assert_eq!(effective_accent_hex(false, " #4CC2FF "), "#317ca4");
        assert_eq!(effective_accent_hex(true, "#0078d4"), "#298edb");
        assert_eq!(effective_accent_hex(true, "#4cc2ff"), "#4cc2ff");
    }

    #[test]
    fn hsla_to_hex_rgb_formats_opaque_lowercase_hex() {
        for hex in ["#0a0b0c", "#0078d4", "#4cc2ff", "#ffffff", "#000000"] {
            assert_eq!(hsla_to_hex_rgb(hex_color(hex)), hex);
        }
        let translucent: gpui::Hsla = rgba(0x0078d440).into();
        assert_eq!(hsla_to_hex_rgb(translucent), "#0078d4");
    }

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("date")
    }

    fn plain_task(title: &str, order: i32) -> Task {
        Task::new(
            title,
            RecurrenceRule::Daily,
            date(2026, 12, 14),
            None,
            order,
        )
    }

    #[test]
    fn filter_all_tasks_combines_search_status_priority_and_tag_filters() {
        let tag_id = Uuid::from_u128(7);
        let mut alpha = plain_task("Alpha", 0);
        alpha.notes = "Needle in notes".to_string();
        alpha.tag_id = Some(tag_id);
        alpha.priority = Priority::Important;
        let beta = plain_task("Beta Псиллиум", 1);
        let mut archived = plain_task("Gamma needle", 2);
        archived.archived = true;
        archived.tag_id = Some(tag_id);
        let tasks = vec![alpha.clone(), beta.clone(), archived.clone()];

        let by_query = filter_all_tasks(
            tasks.clone(),
            "  NEEDLE ",
            AllStatusFilter::All,
            false,
            TagFilter::All,
        );
        assert_eq!(
            by_query.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![alpha.id, archived.id]
        );

        let cyrillic = filter_all_tasks(
            tasks.clone(),
            "псилл",
            AllStatusFilter::All,
            false,
            TagFilter::All,
        );
        assert_eq!(
            cyrillic.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![beta.id]
        );

        let active_only = filter_all_tasks(
            tasks.clone(),
            "needle",
            AllStatusFilter::Active,
            false,
            TagFilter::All,
        );
        assert_eq!(
            active_only.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![alpha.id]
        );

        let archived_only = filter_all_tasks(
            tasks.clone(),
            "",
            AllStatusFilter::Archived,
            false,
            TagFilter::All,
        );
        assert_eq!(
            archived_only.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![archived.id]
        );

        let important = filter_all_tasks(
            tasks.clone(),
            "",
            AllStatusFilter::All,
            true,
            TagFilter::All,
        );
        assert_eq!(
            important.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![alpha.id]
        );

        let no_tag = filter_all_tasks(
            tasks.clone(),
            "",
            AllStatusFilter::All,
            false,
            TagFilter::None,
        );
        assert_eq!(
            no_tag.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![beta.id]
        );

        let by_tag = filter_all_tasks(
            tasks.clone(),
            "",
            AllStatusFilter::Active,
            false,
            TagFilter::Tag(tag_id),
        );
        assert_eq!(
            by_tag.iter().map(|task| task.id).collect::<Vec<_>>(),
            vec![alpha.id]
        );

        let missing_tag = filter_all_tasks(
            tasks.clone(),
            "",
            AllStatusFilter::All,
            false,
            TagFilter::Tag(Uuid::from_u128(99)),
        );
        assert!(missing_tag.is_empty());
        assert_eq!(
            filter_all_tasks(tasks, "   ", AllStatusFilter::All, false, TagFilter::All).len(),
            3
        );
    }

    #[test]
    fn filter_hidden_day_view_recomputes_counts() {
        let first = plain_task("First", 0);
        let second = plain_task("Second", 1);
        let first_id = first.id;
        let day = DayView {
            date: date(2026, 12, 14),
            tasks: vec![
                TaskView {
                    task: first,
                    completed: true,
                    completed_at: None,
                    is_overdue: false,
                },
                TaskView {
                    task: second,
                    completed: false,
                    completed_at: None,
                    is_overdue: false,
                },
            ],
            completed_count: 1,
            total_count: 2,
        };

        let unchanged = filter_hidden_day_view(day.clone(), &HashSet::new());
        assert_eq!(unchanged, day);

        let hidden = HashSet::from([first_id]);
        let filtered = filter_hidden_day_view(day, &hidden);
        assert_eq!(filtered.tasks.len(), 1);
        assert_eq!(filtered.total_count, 1);
        assert_eq!(filtered.completed_count, 0);
    }

    #[test]
    fn context_menu_actions_vary_by_view_and_task_state() {
        let today = date(2026, 12, 14);
        let tomorrow = date(2026, 12, 15);
        let once_unscheduled =
            Task::new("Once", RecurrenceRule::Once { date: None }, today, None, 0);
        assert_eq!(
            context_menu_actions_for(MainView::Today, &once_unscheduled, today, tomorrow, false),
            vec![
                ContextMenuAction::Edit,
                ContextMenuAction::Duplicate,
                ContextMenuAction::TogglePin,
                ContextMenuAction::MoveToday,
                ContextMenuAction::MoveTomorrow,
                ContextMenuAction::Postpone,
                ContextMenuAction::Priority,
                ContextMenuAction::Delete,
            ]
        );
        assert_eq!(
            context_menu_actions_for(MainView::Tomorrow, &once_unscheduled, today, tomorrow, true),
            vec![
                ContextMenuAction::Edit,
                ContextMenuAction::Duplicate,
                ContextMenuAction::TogglePin,
                ContextMenuAction::Delete,
            ]
        );

        let once_tomorrow = Task::new(
            "Once tomorrow",
            RecurrenceRule::Once {
                date: Some(tomorrow),
            },
            today,
            None,
            1,
        );
        assert!(
            !context_menu_actions_for(MainView::Today, &once_tomorrow, today, tomorrow, false)
                .contains(&ContextMenuAction::MoveTomorrow)
        );

        let recurring = plain_task("Daily", 2);
        assert_eq!(
            context_menu_actions_for(MainView::Today, &recurring, today, tomorrow, false),
            vec![
                ContextMenuAction::Edit,
                ContextMenuAction::Duplicate,
                ContextMenuAction::TogglePin,
                ContextMenuAction::Postpone,
                ContextMenuAction::Skip,
                ContextMenuAction::RemoveRecurrence,
                ContextMenuAction::Priority,
                ContextMenuAction::Delete,
            ]
        );
        assert_eq!(
            context_menu_actions_for(MainView::Today, &recurring, today, tomorrow, true),
            vec![
                ContextMenuAction::Edit,
                ContextMenuAction::Duplicate,
                ContextMenuAction::TogglePin,
                ContextMenuAction::Delete,
            ]
        );
        assert_eq!(
            context_menu_actions_for(MainView::Calendar, &recurring, today, tomorrow, false),
            vec![
                ContextMenuAction::Edit,
                ContextMenuAction::Duplicate,
                ContextMenuAction::TogglePin,
                ContextMenuAction::Postpone,
                ContextMenuAction::RemoveRecurrence,
                ContextMenuAction::Priority,
                ContextMenuAction::Delete,
            ]
        );
        assert_eq!(
            context_menu_actions_for(MainView::All, &recurring, today, tomorrow, false),
            vec![
                ContextMenuAction::Edit,
                ContextMenuAction::Duplicate,
                ContextMenuAction::TogglePin,
                ContextMenuAction::RemoveRecurrence,
                ContextMenuAction::Priority,
                ContextMenuAction::Delete,
            ]
        );
    }

    #[test]
    fn locale_date_mask_and_separator_follow_language() {
        assert_eq!(
            date_mask_order(Lang::En, DateFormat::Locale),
            [DateSegment::Month, DateSegment::Day, DateSegment::Year]
        );
        assert_eq!(
            date_mask_order(Lang::Ru, DateFormat::Locale),
            [DateSegment::Day, DateSegment::Month, DateSegment::Year]
        );
        assert_eq!(date_separator(Lang::En, DateFormat::Locale), "/");
        assert_eq!(date_separator(Lang::Ru, DateFormat::Locale), ".");
        assert_eq!(
            date_mask_order(Lang::En, DateFormat::Ymd),
            [DateSegment::Year, DateSegment::Month, DateSegment::Day]
        );
    }

    #[test]
    fn calendar_day_marker_reports_empty_pending_and_done_days() {
        let task = plain_task("Task", 0);
        let view = |completed: bool| TaskView {
            task: task.clone(),
            completed,
            completed_at: None,
            is_overdue: false,
        };
        let today = date(2026, 12, 14);
        let empty = DayView {
            date: today,
            tasks: Vec::new(),
            completed_count: 0,
            total_count: 0,
        };
        assert_eq!(calendar_day_marker(&empty, today, today), None);
        let pending = DayView {
            date: today,
            tasks: vec![view(true), view(false)],
            completed_count: 1,
            total_count: 2,
        };
        assert_eq!(
            calendar_day_marker(&pending, today, today),
            Some(CalendarMarker::Pending)
        );
        let done = DayView {
            date: today,
            tasks: vec![view(true)],
            completed_count: 1,
            total_count: 1,
        };
        assert_eq!(
            calendar_day_marker(&done, today, today),
            Some(CalendarMarker::Done)
        );
        let tomorrow = date(2026, 12, 15);
        let upcoming = DayView {
            date: tomorrow,
            tasks: vec![view(false)],
            completed_count: 0,
            total_count: 1,
        };
        assert_eq!(
            calendar_day_marker(&upcoming, tomorrow, today),
            Some(CalendarMarker::Upcoming)
        );
    }

    #[test]
    fn calendar_markers_cover_late_one_offs_future_days_and_today_overrides() {
        use crate::domain::engine::{set_one_off_completed, set_recurring_completed};
        use crate::domain::models::Task;
        let today = date(2026, 12, 15);
        let mut data = AppData::default();
        let daily = Task::new("Daily", RecurrenceRule::Daily, date(2026, 12, 12), None, 0);
        let daily_id = daily.id;
        let late = Task::new(
            "Late",
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 11)),
            },
            date(2026, 12, 11),
            None,
            1,
        );
        let late_id = late.id;
        data.tasks.extend([daily, late]);
        for day in [13, 14, 15] {
            set_recurring_completed(&mut data, daily_id, date(2026, 12, day), true);
        }
        set_one_off_completed(&mut data, late_id, date(2026, 12, 14), true);

        let markers = calendar_markers(&data, 2026, 12, today, &HashSet::new());
        assert_eq!(
            markers.get(&date(2026, 12, 11)),
            Some(&CalendarMarker::Done),
            "late-completed one-off stays marked on its due date"
        );
        assert_eq!(
            markers.get(&date(2026, 12, 12)),
            Some(&CalendarMarker::Pending)
        );
        assert_eq!(
            markers.get(&date(2026, 12, 13)),
            Some(&CalendarMarker::Done)
        );
        assert_eq!(
            markers.get(&date(2026, 12, 16)),
            Some(&CalendarMarker::Upcoming)
        );
        assert_eq!(markers.get(&date(2026, 12, 10)), None);

        let mut carried = AppData::default();
        let overdue = Task::new(
            "Overdue",
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 14)),
            },
            date(2026, 12, 14),
            None,
            0,
        );
        let undated = Task::new(
            "Undated",
            RecurrenceRule::Once { date: None },
            date(2026, 12, 1),
            None,
            1,
        );
        carried.tasks.extend([overdue, undated]);
        let markers = calendar_markers(&carried, 2026, 12, today, &HashSet::new());
        assert_eq!(
            markers.get(&date(2026, 12, 14)),
            Some(&CalendarMarker::Pending)
        );
        assert_eq!(
            markers.get(&date(2026, 12, 15)),
            Some(&CalendarMarker::Pending),
            "today shows carried-over/undated one-off tasks"
        );
        assert_eq!(markers.get(&date(2026, 12, 16)), None);
    }

    #[test]
    fn settings_scroll_key_maps_every_tab_and_section_uniquely() {
        let keys = [
            settings_scroll_key(SettingsTab::General, GeneralSection::Appearance),
            settings_scroll_key(SettingsTab::General, GeneralSection::Tasks),
            settings_scroll_key(SettingsTab::General, GeneralSection::Reminders),
            settings_scroll_key(SettingsTab::Window, GeneralSection::Appearance),
            settings_scroll_key(SettingsTab::Tags, GeneralSection::Appearance),
            settings_scroll_key(SettingsTab::System, GeneralSection::Appearance),
        ];
        let unique: HashSet<&str> = keys.into_iter().collect();
        assert_eq!(unique.len(), keys.len());
    }

    #[test]
    fn shifted_month_wraps_years_and_handles_large_deltas() {
        assert_eq!(shifted_month(2026, 12, 1), (2027, 1));
        assert_eq!(shifted_month(2026, 1, -1), (2025, 12));
        assert_eq!(shifted_month(2026, 1, -13), (2024, 12));
        assert_eq!(shifted_month(2026, 12, 12), (2027, 12));
        assert_eq!(shifted_month(2026, 6, 0), (2026, 6));
        assert_eq!(shifted_month(2026, 6, 120), (2036, 6));
    }

    #[test]
    fn calendar_math_helpers_handle_month_boundaries_and_leap_years() {
        assert_eq!(first_of_month(date(2026, 12, 31)), date(2026, 12, 1));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2025, 2), 28);
        assert_eq!(days_in_month(2026, 4), 30);
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(days_in_month(2100, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
    }

    #[test]
    fn parse_u32_enforces_bounds_and_trims() {
        assert_eq!(parse_u32(" 42 ", 1, 100), Ok(42));
        assert!(parse_u32("0", 1, 100).is_err());
        assert!(parse_u32("101", 1, 100).is_err());
        assert!(parse_u32("", 1, 100).is_err());
        assert!(parse_u32("abc", 1, 100).is_err());
        assert!(parse_u32("-1", 1, 100).is_err());
        assert!(parse_u32("999999999999999999999", 1, 3650).is_err());
    }

    #[test]
    fn tag_filter_choices_preserve_order_and_localization() {
        let first = Tag::new("Health", "heart", "green", 0);
        let second = Tag::new("Work", "briefcase", "blue", 1);
        let en = tag_filter_choices(strings(Lang::En), &[first.clone(), second.clone()]);
        assert_eq!(en.len(), 4);
        assert_eq!(en[0].value, "all");
        assert_eq!(en[0].title, strings(Lang::En).all_tags);
        assert_eq!(en[1].value, "none");
        assert_eq!(en[1].title, strings(Lang::En).all_no_tag);
        assert_eq!(en[2].value, first.id.to_string());
        assert_eq!(en[2].title, "Health");
        assert_eq!(en[3].value, second.id.to_string());
        assert_eq!(en[3].title, "Work");

        let ru = tag_filter_choices(strings(Lang::Ru), &[]);
        assert_eq!(ru.len(), 2);
        assert_eq!(ru[0].title, strings(Lang::Ru).all_tags);
        assert_eq!(ru[1].title, strings(Lang::Ru).all_no_tag);
    }

    #[test]
    fn hex_color_helpers_validate_and_fallback() {
        assert_eq!(parse_hex_u32("#60CDFF"), Some(0x60cdff));
        assert_eq!(parse_hex_u32("#000000"), Some(0));
        assert_eq!(parse_hex_u32("60cdff"), None);
        assert_eq!(parse_hex_u32("#fff"), None);
        assert_eq!(parse_hex_u32("#gggggg"), None);
        assert_eq!(hex_color("#123456"), rgb(0x123456).into());
        assert_eq!(hex_color("bogus"), rgb(0x60cdff).into());
        assert_eq!(
            foreground_for_hsla(rgb(0xffffff).into()),
            rgb(0x000000).into()
        );
        assert_eq!(
            foreground_for_hsla(rgb(0x000000).into()),
            rgb(0xffffff).into()
        );
        assert_eq!(swatch_foreground("#ffffff"), rgb(0x000000).into());
        assert_eq!(swatch_foreground("#000000"), rgb(0xffffff).into());
        assert_eq!(swatch_foreground("#ffff00"), rgb(0x000000).into());
        assert_eq!(swatch_foreground("#ff0000"), rgb(0x000000).into());
        assert_eq!(swatch_foreground("#0000ff"), rgb(0xffffff).into());
        assert_eq!(swatch_foreground("bad"), rgb(0xffffff).into());
    }

    #[test]
    fn localize_error_message_covers_all_branches() {
        for lang in [Lang::En, Lang::Ru] {
            let s = strings(lang);
            let cases: [(&str, &str); 23] = [
                ("data is read-only", s.read_only),
                ("title is required", s.title_required),
                (
                    "future occurrences cannot be completed",
                    s.future_occurrence,
                ),
                ("task is not scheduled on this date", s.not_scheduled),
                ("one-off tasks can only be completed today", s.one_off_today),
                ("one-off tasks cannot be skipped", s.skip_one_off),
                ("archived tasks cannot be skipped", s.skip_archived),
                ("completed occurrences cannot be skipped", s.skip_completed),
                ("task not found", s.task_not_found),
                ("task disappeared", s.task_not_found),
                ("tag not found", s.tag_not_found),
                ("tag name must not be empty", s.tag_name_required),
                (
                    "tag name must be at most 32 characters",
                    s.tag_name_too_long,
                ),
                ("tag name already exists", s.tag_name_exists),
                ("at most 24 tags are supported", s.tag_limit),
                ("unknown tag icon: x", s.tag_invalid),
                ("unknown tag color: x", s.tag_invalid),
                ("duplicate task id in order", s.invalid_order),
                ("invalid global shortcut setting", s.shortcut_invalid),
                ("accent_color must be #RRGGBB or empty", s.accent_invalid),
                ("could not open data folder: boom", s.open_folder_failed),
                ("autostart sync failed", s.autostart_error),
                (
                    "could not register global shortcut: x",
                    s.shortcut_registered,
                ),
            ];
            for (raw, expected) in cases {
                assert_eq!(
                    localize_error_message(lang, raw),
                    expected,
                    "raw={raw} lang={lang:?}"
                );
            }
            assert_eq!(
                localize_error_message(lang, "global shortcuts unavailable: x"),
                s.shortcut_registered
            );
            for raw in [
                "data.json bad",
                "could not write file",
                "serialize failed: x",
            ] {
                assert_eq!(localize_error_message(lang, raw), s.storage_error);
            }
            assert_eq!(
                localize_error_message(lang, "unknown error"),
                "unknown error"
            );
        }
    }

    #[test]
    fn localize_warning_message_covers_all_branches() {
        for lang in [Lang::En, Lang::Ru] {
            let s = strings(lang);
            let cases: [(&str, &str); 16] = [
                ("data.json was restored from backup", s.warning_backup),
                (
                    "data.json is read-only: it uses a newer schema",
                    s.read_only,
                ),
                ("writes are disabled", s.read_only),
                ("backup uses schema 99 (supported: 3)", s.read_only),
                ("data.json could not be read", s.load_failed),
                ("could not write file", s.load_failed),
                ("could not preserve corrupt data.json", s.load_failed),
                ("backup is unreadable: denied", s.load_failed),
                ("backup is invalid: bad json", s.load_failed),
                ("could not rotate backup", s.load_failed),
                ("serialize failed", s.load_failed),
                ("dropped invalid tasks", s.warning_invalid_data),
                ("dropped duplicate tag name 'Home'", s.warning_invalid_data),
                ("could not create tray icon: boom", s.warning_tray),
                ("global shortcut unavailable", s.warning_hotkey),
                ("autostart failed", s.warning_autostart),
            ];
            for (raw, expected) in cases {
                assert_eq!(
                    localize_warning_message(lang, raw),
                    expected,
                    "raw={raw} lang={lang:?}"
                );
            }
            assert_eq!(
                localize_warning_message(lang, "other warning"),
                "other warning"
            );
        }
    }
}

fn stat_card(title: &'static str, value: String, subtitle: String, p: Palette) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(3.))
        .p_2()
        .rounded(px(6.))
        .border_1()
        .border_color(p.border_subtle)
        .bg(p.card)
        .child(
            div()
                .text_size(px(10.5))
                .text_color(p.text_tertiary)
                .text_ellipsis()
                .child(title),
        )
        .child(
            div()
                .text_size(px(17.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.accent)
                .child(value),
        )
        .child(
            div()
                .text_size(px(10.))
                .line_height(relative(1.3))
                .text_color(p.text_secondary)
                .child(subtitle),
        )
}

fn empty_state(
    p: Palette,
    icon: IconName,
    title: &'static str,
    body: &'static str,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .p_6()
        .text_center()
        .child(
            div()
                .size(px(34.))
                .rounded(px(8.))
                .bg(p.card)
                .flex()
                .items_center()
                .justify_center()
                .mb_1()
                .child(Icon::new(icon).size(px(17.)).text_color(p.text_tertiary)),
        )
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text_primary)
                .child(title),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(p.text_tertiary)
                .child(body),
        )
}
