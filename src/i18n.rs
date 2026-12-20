use crate::domain::models::{
    DateFormat, FirstDayOfWeek, Language, RecurrenceRule, Task, TimeFormat,
};
use chrono::{Datelike, NaiveDate, Timelike};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
}

impl From<Language> for Lang {
    fn from(value: Language) -> Self {
        match value {
            Language::En => Lang::En,
            Language::Ru => Lang::Ru,
        }
    }
}

impl From<Lang> for Language {
    fn from(value: Lang) -> Self {
        match value {
            Lang::En => Language::En,
            Lang::Ru => Language::Ru,
        }
    }
}

impl Lang {
    pub fn is_ru(self) -> bool {
        matches!(self, Lang::Ru)
    }
}

#[allow(dead_code)]
pub struct Strings {
    pub app_name: &'static str,
    pub today: &'static str,
    pub tomorrow: &'static str,
    pub of: &'static str,
    pub done: &'static str,
    pub quick_today: &'static str,
    pub quick_tomorrow: &'static str,
    pub open_editor: &'static str,
    pub drag_reorder: &'static str,
    pub add: &'static str,
    pub empty_today_title: &'static str,
    pub empty_today_body: &'static str,
    pub empty_tomorrow_title: &'static str,
    pub empty_tomorrow_body: &'static str,
    pub all_done_today: &'static str,
    pub all_done_tomorrow: &'static str,
    pub edit: &'static str,
    pub delete: &'static str,
    pub mark_done: &'static str,
    pub mark_undone: &'static str,
    pub overdue: &'static str,
    pub important: &'static str,
    pub reminder: &'static str,
    pub new_task: &'static str,
    pub edit_task: &'static str,
    pub title: &'static str,
    pub title_placeholder: &'static str,
    pub notes: &'static str,
    pub notes_placeholder: &'static str,
    pub optional: &'static str,
    pub recurrence: &'static str,
    pub priority: &'static str,
    pub normal: &'static str,
    pub high: &'static str,
    pub tag: &'static str,
    pub no_tag: &'static str,
    pub date: &'static str,
    pub weekdays: &'static str,
    pub day_of_month: &'static str,
    pub day_invalid: &'static str,
    pub month: &'static str,
    pub month_invalid: &'static str,
    pub day: &'static str,
    pub every_days: &'static str,
    pub reminder_time: &'static str,
    pub days_short: &'static str,
    pub choose_time: &'static str,
    pub choose_date: &'static str,
    pub hours: &'static str,
    pub minutes: &'static str,
    pub date_day_short: &'static str,
    pub date_month_short: &'static str,
    pub date_year_short: &'static str,
    pub save: &'static str,
    pub cancel: &'static str,
    pub close: &'static str,
    pub hide_to_tray: &'static str,
    pub collapse_to_pill: &'static str,
    pub expand_pill: &'static str,
    pub compact_done: &'static str,
    pub pin: &'static str,
    pub tray_show_hide: &'static str,
    pub tray_autostart: &'static str,
    pub tray_exit: &'static str,
    pub settings: &'static str,
    pub settings_tab_general: &'static str,
    pub settings_tab_window: &'static str,
    pub settings_tab_tags: &'static str,
    pub settings_tab_system: &'static str,
    pub settings_general_sections: &'static str,
    pub settings_section_appearance: &'static str,
    pub settings_section_tasks: &'static str,
    pub settings_section_reminders: &'static str,
    pub settings_task_list: &'static str,
    pub settings_time_date: &'static str,
    pub language: &'static str,
    pub theme: &'static str,
    pub system: &'static str,
    pub dark: &'static str,
    pub light: &'static str,
    pub material: &'static str,
    pub mica: &'static str,
    pub solid: &'static str,
    pub data_folder: &'static str,
    pub shortcut: &'static str,
    pub apply: &'static str,
    pub shortcut_hint: &'static str,
    pub shortcut_helper: &'static str,
    pub day_start: &'static str,
    pub day_start_hint: &'static str,
    pub window_mode: &'static str,
    pub window_mode_widget: &'static str,
    pub window_mode_window: &'static str,
    pub window_mode_hint: &'static str,
    pub tray_mode_widget: &'static str,
    pub tray_mode_window: &'static str,
    pub window_position: &'static str,
    pub window_position_hint: &'static str,
    pub window_move_failed: &'static str,
    pub position_top_left: &'static str,
    pub position_top_right: &'static str,
    pub position_bottom_left: &'static str,
    pub position_bottom_right: &'static str,
    pub accent: &'static str,
    pub accent_custom: &'static str,
    pub accent_windows: &'static str,
    pub back: &'static str,
    pub accent_invalid: &'static str,
    pub accent_default: &'static str,
    pub accent_blue: &'static str,
    pub accent_teal: &'static str,
    pub accent_green: &'static str,
    pub accent_amber: &'static str,
    pub accent_rose: &'static str,
    pub accent_violet: &'static str,
    pub notifications: &'static str,
    pub tags: &'static str,
    pub search_tags: &'static str,
    pub tags_hint: &'static str,
    pub tag_name: &'static str,
    pub tag_icon: &'static str,
    pub tag_color: &'static str,
    pub new_tag: &'static str,
    pub edit_tag: &'static str,
    pub delete_tag: &'static str,
    pub confirm_delete_tag: &'static str,
    pub tags_empty_hint: &'static str,
    pub open_folder: &'static str,
    pub autostart: &'static str,
    pub tray_hint: &'static str,
    pub calendar: &'static str,
    pub all: &'static str,
    pub calendar_prev: &'static str,
    pub calendar_next: &'static str,
    pub calendar_today: &'static str,
    pub calendar_empty: &'static str,
    pub calendar_add: &'static str,
    pub calendar_has_pending: &'static str,
    pub calendar_has_tasks: &'static str,
    pub all_title: &'static str,
    pub all_empty_title: &'static str,
    pub all_empty_body: &'static str,
    pub all_new: &'static str,
    pub all_search: &'static str,
    pub all_filter_all: &'static str,
    pub all_filter_active: &'static str,
    pub all_archived: &'static str,
    pub all_filter_important: &'static str,
    pub all_status_filter: &'static str,
    pub all_no_results: &'static str,
    pub all_clear_filters: &'static str,
    pub all_tag_filter: &'static str,
    pub all_tags: &'static str,
    pub all_no_tag: &'static str,
    pub no_date: &'static str,
    pub selection_mark_done: &'static str,
    pub selection_mark_undone: &'static str,
    pub selection_delete: &'static str,
    pub selection_clear: &'static str,
    pub context_move_tomorrow: &'static str,
    pub context_move_today: &'static str,
    pub context_skip_today: &'static str,
    pub context_mark_important: &'static str,
    pub context_mark_normal: &'static str,
    pub toast_deleted: &'static str,
    pub toast_skipped: &'static str,
    pub undo: &'static str,
    pub only_today: &'static str,
    pub future_only: &'static str,
    pub read_only: &'static str,
    pub title_required: &'static str,
    pub date_invalid: &'static str,
    pub weekdays_required: &'static str,
    pub interval_invalid: &'static str,
    pub time_invalid: &'static str,
    pub save_failed: &'static str,
    pub load_failed: &'static str,
    pub task_not_found: &'static str,
    pub tag_not_found: &'static str,
    pub future_occurrence: &'static str,
    pub not_scheduled: &'static str,
    pub one_off_today: &'static str,
    pub skip_one_off: &'static str,
    pub skip_archived: &'static str,
    pub skip_completed: &'static str,
    pub invalid_order: &'static str,
    pub storage_error: &'static str,
    pub autostart_error: &'static str,
    pub shortcut_invalid: &'static str,
    pub shortcut_registered: &'static str,
    pub open_folder_failed: &'static str,
    pub tag_name_required: &'static str,
    pub tag_name_too_long: &'static str,
    pub tag_name_exists: &'static str,
    pub tag_limit: &'static str,
    pub tag_invalid: &'static str,
    pub warning_invalid_data: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    pub warnings: &'static str,
    pub warning_backup: &'static str,
    pub warning_tray: &'static str,
    pub warning_hotkey: &'static str,
    pub warning_autostart: &'static str,
    // Formats & sorting
    pub time_format: &'static str,
    pub time_24h: &'static str,
    pub time_12h: &'static str,
    pub first_day_of_week: &'static str,
    pub date_format: &'static str,
    pub date_format_locale: &'static str,
    pub default_sort: &'static str,
    pub sort_smart: &'static str,
    pub sort_manual: &'static str,
    pub sort_priority: &'static str,
    pub sort_time: &'static str,
    pub sort_smart_hint: &'static str,
    pub sort_manual_hint: &'static str,
    pub sort_priority_hint: &'static str,
    pub sort_time_hint: &'static str,
    pub hide_completed: &'static str,
    pub hide_notes: &'static str,
    // Compact pill
    pub pill: &'static str,
    pub pill_content: &'static str,
    pub pill_content_progress: &'static str,
    pub pill_content_next: &'static str,
    pub pill_content_both: &'static str,
    pub pill_size: &'static str,
    pub pill_click: &'static str,
    pub pill_click_expand: &'static str,
    pub pill_click_complete: &'static str,
    pub pill_click_none: &'static str,
    // Window / tray
    pub close_behavior: &'static str,
    pub close_to_tray: &'static str,
    pub close_exit: &'static str,
    pub pill_window_mode_hint: &'static str,
    // Context menu
    pub context_duplicate: &'static str,
    pub context_pin: &'static str,
    pub context_unpin: &'static str,
    pub context_postpone: &'static str,
    pub context_remove_recurrence: &'static str,
    pub postpone_title: &'static str,
    pub postpone_date: &'static str,
    pub postpone_confirm: &'static str,
    pub postpone_in_3_days: &'static str,
    pub postpone_in_week: &'static str,
    // Notifications
    pub notification_sound: &'static str,
    pub quiet_hours: &'static str,
    pub quiet_from: &'static str,
    pub quiet_to: &'static str,
    pub reminder_repeat: &'static str,
    pub remind_before: &'static str,
    // Appearance
    pub theme_preset: &'static str,
    pub preset_default: &'static str,
    pub preset_nord: &'static str,
    pub preset_warm: &'static str,
    pub preset_contrast: &'static str,
    // Statistics
    pub stats: &'static str,
    pub stats_title: &'static str,
    pub stats_week: &'static str,
    pub stats_month: &'static str,
    pub stats_streak: &'static str,
    pub stats_best_streak: &'static str,
    pub stats_heatmap: &'static str,
    pub stats_heatmap_empty: &'static str,
    pub stats_habits: &'static str,
    pub stats_no_habits: &'static str,
    pub stats_tags: &'static str,
    pub stats_tags_empty: &'static str,
    pub stats_other_tags: &'static str,
    pub stats_less: &'static str,
    pub stats_more: &'static str,
    // Updates & about
    pub updates: &'static str,
    pub check_updates: &'static str,
    pub check_now: &'static str,
    pub checking_updates: &'static str,
    pub update_up_to_date: &'static str,
    pub update_failed: &'static str,
    pub update_download: &'static str,
    pub version: &'static str,
    pub calendar_all_done: &'static str,
    pub postpone_past: &'static str,
    pub postpone_same_date: &'static str,
    pub completed_cannot_move: &'static str,
    pub update_open_failed: &'static str,
    pub time_am: &'static str,
    pub time_pm: &'static str,
}

pub const EN: Strings = Strings {
    app_name: "DayLedge",
    today: "Today",
    tomorrow: "Tomorrow",
    of: "of",
    done: "done",
    quick_today: "Add a task",
    quick_tomorrow: "Add for tomorrow",
    open_editor: "Open task editor",
    drag_reorder: "Drag to reorder",
    add: "Add",
    empty_today_title: "Nothing scheduled",
    empty_today_body: "Add a task below to start your day.",
    empty_tomorrow_title: "Nothing planned for tomorrow",
    empty_tomorrow_body: "Add a task for tomorrow.",
    all_done_today: "All done for today",
    all_done_tomorrow: "All done for tomorrow",
    edit: "Edit",
    delete: "Delete",
    mark_done: "Mark as done",
    mark_undone: "Mark as not done",
    overdue: "Overdue",
    important: "Important task",
    reminder: "Reminder",
    new_task: "New task",
    edit_task: "Edit task",
    title: "Title",
    title_placeholder: "What needs to be done?",
    notes: "Note",
    notes_placeholder: "Optional details",
    optional: "optional",
    recurrence: "Repeat",
    priority: "Priority",
    normal: "Normal",
    high: "Important",
    tag: "Tag",
    no_tag: "No tag",
    date: "Date",
    weekdays: "Weekdays",
    day_of_month: "Day of month",
    day_invalid: "Day must be a whole number from 1 to 31.",
    month: "Month",
    month_invalid: "Month must be a whole number from 1 to 12.",
    day: "Day",
    every_days: "Every N days",
    reminder_time: "Reminder time",
    days_short: "d",
    choose_time: "Choose time",
    choose_date: "Choose date",
    hours: "Hours",
    minutes: "Minutes",
    date_day_short: "DD",
    date_month_short: "MM",
    date_year_short: "YYYY",
    save: "Save",
    cancel: "Cancel",
    close: "Close",
    hide_to_tray: "Hide to tray",
    collapse_to_pill: "Collapse to pill",
    expand_pill: "Expand",
    compact_done: "done",
    pin: "Always on top",
    tray_show_hide: "Show / Hide Window",
    tray_autostart: "Launch at Windows Startup",
    tray_exit: "Exit",
    settings: "Settings",
    settings_tab_general: "General",
    settings_tab_window: "Window",
    settings_tab_tags: "Tags",
    settings_tab_system: "System",
    settings_general_sections: "General sections",
    settings_section_appearance: "Appearance",
    settings_section_tasks: "Tasks",
    settings_section_reminders: "Reminders",
    settings_task_list: "Task list",
    settings_time_date: "Time & date",
    language: "Language",
    theme: "Theme",
    system: "System",
    dark: "Dark",
    light: "Light",
    material: "Window material",
    mica: "Mica",
    solid: "Solid",
    data_folder: "Data folder",
    shortcut: "Global shortcut",
    apply: "Apply",
    shortcut_hint: "Format: Ctrl+Alt+T",
    shortcut_helper: "Format: Ctrl+Alt+T. Press Enter or Apply.",
    day_start: "Day starts at",
    day_start_hint: "Tasks roll over to the next day at this hour.",
    window_mode: "Window mode",
    window_mode_widget: "Widget",
    window_mode_window: "Window",
    window_mode_hint: "Widget stays out of the taskbar and lives in the tray. Window mode shows a taskbar button. Switching modes also changes Always on top.",
    tray_mode_widget: "Widget mode",
    tray_mode_window: "Standard window",
    window_position: "Window position",
    window_position_hint: "Move the window to a corner in one click.",
    window_move_failed: "Could not move the window.",
    position_top_left: "Top left",
    position_top_right: "Top right",
    position_bottom_left: "Bottom left",
    position_bottom_right: "Bottom right",
    accent: "Accent color",
    accent_custom: "Custom accent color",
    accent_windows: "Windows accent color",
    back: "Back",
    accent_invalid: "Enter a color like #4CC2FF or leave empty for the theme default.",
    accent_default: "Theme default",
    accent_blue: "Blue",
    accent_teal: "Teal",
    accent_green: "Green",
    accent_amber: "Amber",
    accent_rose: "Rose",
    accent_violet: "Violet",
    notifications: "Notifications",
    tags: "Tags",
    search_tags: "Search tags",
    tags_hint: "One tag per task. Icon and color are editable.",
    tag_name: "Tag name",
    tag_icon: "Icon",
    tag_color: "Color",
    new_tag: "New tag",
    edit_tag: "Edit tag",
    delete_tag: "Delete tag",
    confirm_delete_tag: "Confirm deletion",
    tags_empty_hint: "Add tags in Settings.",
    open_folder: "Open folder",
    autostart: "Launch with Windows",
    tray_hint: "Closing the window hides it to the tray.",
    calendar: "Calendar",
    all: "All",
    calendar_prev: "Previous month",
    calendar_next: "Next month",
    calendar_today: "Today",
    calendar_empty: "No tasks for this day",
    calendar_add: "Add",
    calendar_has_pending: "Has unfinished tasks",
    calendar_has_tasks: "Has tasks",
    all_title: "All tasks",
    all_empty_title: "No tasks yet",
    all_empty_body: "Create your first task to get started.",
    all_new: "New task",
    all_search: "Search title and notes",
    all_filter_all: "All",
    all_filter_active: "Not archived",
    all_archived: "Archived",
    all_filter_important: "Important",
    all_status_filter: "Status",
    all_no_results: "Nothing found",
    all_clear_filters: "Clear filters",
    all_tag_filter: "Filter by tag",
    all_tags: "All tags",
    all_no_tag: "No tag",
    no_date: "No date",
    selection_mark_done: "Mark done",
    selection_mark_undone: "Mark not done",
    selection_delete: "Delete",
    selection_clear: "Clear selection",
    context_move_tomorrow: "Move to tomorrow",
    context_move_today: "Move to today",
    context_skip_today: "Skip today",
    context_mark_important: "Mark as important",
    context_mark_normal: "Mark as normal",
    toast_deleted: "Task deleted",
    toast_skipped: "Task skipped",
    undo: "Undo",
    only_today: "Complete this one-off task from Today",
    future_only: "Can only be completed on its day",
    read_only: "This data file is read-only.",
    title_required: "Title is required.",
    date_invalid: "Enter a valid date in DD.MM.YYYY format.",
    weekdays_required: "Pick at least one weekday.",
    interval_invalid: "Interval must be a whole number from 1 to 3650.",
    time_invalid: "Time must be HH:MM.",
    save_failed: "Could not save the task.",
    load_failed: "Could not load data.",
    task_not_found: "Task was not found.",
    tag_not_found: "Tag was not found.",
    future_occurrence: "Future occurrences cannot be completed.",
    not_scheduled: "This task is not scheduled on that date.",
    one_off_today: "A one-off task can only be completed on its day.",
    skip_one_off: "One-off tasks cannot be skipped.",
    skip_archived: "Archived tasks cannot be skipped.",
    skip_completed: "Completed occurrences cannot be skipped.",
    invalid_order: "The task order is invalid.",
    storage_error: "Could not read or save data.",
    autostart_error: "Could not change autostart.",
    shortcut_invalid: "Invalid shortcut. Example: Ctrl+Alt+T",
    shortcut_registered: "Could not register shortcut. It may be in use by another app.",
    open_folder_failed: "Could not open the data folder.",
    tag_name_required: "Tag name is required.",
    tag_name_too_long: "Tag name must be at most 32 characters.",
    tag_name_exists: "Tag name already exists.",
    tag_limit: "At most 24 tags are supported.",
    tag_invalid: "Unknown tag icon or color.",
    warning_invalid_data: "Some invalid data was ignored.",
    on: "On",
    off: "Off",
    warnings: "Warnings",
    warning_backup: "Data was restored from the backup copy.",
    warning_tray: "Tray icon is unavailable.",
    warning_hotkey: "Global shortcut is unavailable.",
    warning_autostart: "Autostart is unavailable.",
    time_format: "Time format",
    time_24h: "24-hour",
    time_12h: "12-hour",
    first_day_of_week: "First day of week",
    date_format: "Date format",
    date_format_locale: "Language default",
    default_sort: "Default sort",
    sort_smart: "Smart",
    sort_manual: "Manual",
    sort_priority: "Priority",
    sort_time: "Time",
    sort_smart_hint: "In day lists: overdue first, then tasks with a time. Important tasks come first; the rest keep your order.",
    sort_manual_hint: "Uses the order you set by dragging tasks.",
    sort_priority_hint: "Important tasks first, then your order.",
    sort_time_hint: "In day lists: by reminder time counted from the start of the day. Tasks without a time go last.",
    hide_completed: "Hide completed",
    hide_notes: "Hide notes",
    pill: "Compact pill",
    pill_content: "Content",
    pill_content_progress: "Progress",
    pill_content_next: "Next task",
    pill_content_both: "Both",
    pill_size: "Size",
    pill_click: "Click action",
    pill_click_expand: "Expand",
    pill_click_complete: "Complete next task",
    pill_click_none: "Do nothing",
    close_behavior: "Closing the window",
    close_to_tray: "Hide to tray",
    close_exit: "Quit DayLedge",
    pill_window_mode_hint: "Compact pill settings are available in Widget mode.",
    context_duplicate: "Duplicate",
    context_pin: "Pin to top",
    context_unpin: "Unpin",
    context_postpone: "Postpone to…",
    context_remove_recurrence: "Remove recurrence",
    postpone_title: "Postpone task",
    postpone_date: "New date",
    postpone_confirm: "Postpone",
    postpone_in_3_days: "In 3 days",
    postpone_in_week: "In a week",
    notification_sound: "Notification sound",
    quiet_hours: "Quiet hours",
    quiet_from: "From",
    quiet_to: "To",
    reminder_repeat: "Repeat reminder",
    remind_before: "Remind before",
    theme_preset: "Palette",
    preset_default: "Default",
    preset_nord: "Nord",
    preset_warm: "Warm",
    preset_contrast: "High contrast",
    stats: "Stats",
    stats_title: "Statistics",
    stats_week: "This week",
    stats_month: "This month",
    stats_streak: "Current streak",
    stats_best_streak: "Best streak",
    stats_heatmap: "Activity (last 16 weeks)",
    stats_heatmap_empty: "Complete tasks to see activity.",
    stats_habits: "Habit streaks",
    stats_no_habits: "No recurring tasks yet.",
    stats_tags: "By tag (this month)",
    stats_tags_empty: "Complete tasks to see the tag breakdown.",
    stats_other_tags: "Other tags",
    stats_less: "Less",
    stats_more: "More",
    updates: "Updates",
    check_updates: "Check for updates automatically",
    check_now: "Check now",
    checking_updates: "Checking for updates…",
    update_up_to_date: "You have the latest version.",
    update_failed: "Could not check for updates.",
    update_download: "Update",
    version: "Version",
    calendar_all_done: "All tasks done",
    postpone_past: "Cannot postpone a task to a past date.",
    postpone_same_date: "Choose a different date.",
    completed_cannot_move: "Completed tasks cannot be moved.",
    update_open_failed: "Could not open the release page.",
    time_am: "AM",
    time_pm: "PM",
};

pub const RU: Strings = Strings {
    app_name: "DayLedge",
    today: "Сегодня",
    tomorrow: "Завтра",
    of: "из",
    done: "выполнено",
    quick_today: "Добавить задачу",
    quick_tomorrow: "Задача на завтра",
    open_editor: "Открыть редактор задачи",
    drag_reorder: "Перетащите, чтобы изменить порядок",
    add: "Добавить",
    empty_today_title: "На сегодня ничего нет",
    empty_today_body: "Добавьте задачу ниже, чтобы начать день.",
    empty_tomorrow_title: "На завтра ничего не запланировано",
    empty_tomorrow_body: "Добавьте задачу на завтра.",
    all_done_today: "На сегодня всё выполнено",
    all_done_tomorrow: "На завтра всё выполнено",
    edit: "Изменить",
    delete: "Удалить",
    mark_done: "Отметить выполненной",
    mark_undone: "Снять отметку",
    overdue: "Просрочено",
    important: "Важная задача",
    reminder: "Напоминание",
    new_task: "Новая задача",
    edit_task: "Изменить задачу",
    title: "Название",
    title_placeholder: "Что нужно сделать?",
    notes: "Заметка",
    notes_placeholder: "Необязательные детали",
    optional: "необязательно",
    recurrence: "Повторение",
    priority: "Приоритет",
    normal: "Обычный",
    high: "Важный",
    tag: "Тег",
    no_tag: "Без тега",
    date: "Дата",
    weekdays: "Дни недели",
    day_of_month: "День месяца",
    day_invalid: "День должен быть целым числом от 1 до 31.",
    month: "Месяц",
    month_invalid: "Месяц должен быть целым числом от 1 до 12.",
    day: "День",
    every_days: "Каждые N дней",
    reminder_time: "Время напоминания",
    days_short: "дн.",
    choose_time: "Выбрать время",
    choose_date: "Выбрать дату",
    hours: "Часы",
    minutes: "Минуты",
    date_day_short: "ДД",
    date_month_short: "ММ",
    date_year_short: "ГГГГ",
    save: "Сохранить",
    cancel: "Отмена",
    close: "Закрыть",
    hide_to_tray: "Скрыть в трей",
    collapse_to_pill: "Свернуть в виджет",
    expand_pill: "Развернуть",
    compact_done: "готово",
    pin: "Поверх всех окон",
    tray_show_hide: "Показать / скрыть окно",
    tray_autostart: "Запускать при старте Windows",
    tray_exit: "Выход",
    settings: "Настройки",
    settings_tab_general: "Основное",
    settings_tab_window: "Окно",
    settings_tab_tags: "Теги",
    settings_tab_system: "Система",
    settings_general_sections: "Разделы",
    settings_section_appearance: "Оформление",
    settings_section_tasks: "Задачи",
    settings_section_reminders: "Напоминания",
    settings_task_list: "Список задач",
    settings_time_date: "Время и дата",
    language: "Язык",
    theme: "Тема",
    system: "Системная",
    dark: "Тёмная",
    light: "Светлая",
    material: "Материал окна",
    mica: "Mica",
    solid: "Сплошной",
    data_folder: "Папка данных",
    shortcut: "Глобальная горячая клавиша",
    apply: "Применить",
    shortcut_hint: "Формат: Ctrl+Alt+T",
    shortcut_helper: "Формат: Ctrl+Alt+T. Нажмите Enter или «Применить».",
    day_start: "Начало дня",
    day_start_hint: "В этот час задачи переключаются на следующий день.",
    window_mode: "Режим окна",
    window_mode_widget: "Виджет",
    window_mode_window: "Окно",
    window_mode_hint: "Виджет скрыт из панели задач и живёт в трее. Режим окна показывает кнопку в панели задач. При смене режима также меняется «Поверх всех окон».",
    tray_mode_widget: "Режим виджета",
    tray_mode_window: "Стандартное окно",
    window_position: "Расположение окна",
    window_position_hint: "Переместить окно в угол одним щелчком.",
    window_move_failed: "Не удалось переместить окно.",
    position_top_left: "Слева сверху",
    position_top_right: "Справа сверху",
    position_bottom_left: "Слева снизу",
    position_bottom_right: "Справа снизу",
    accent: "Акцентный цвет",
    accent_custom: "Свой акцентный цвет",
    accent_windows: "Цвет акцента Windows",
    back: "Назад",
    accent_invalid: "Укажите цвет вида #4CC2FF или оставьте пустым для темы по умолчанию.",
    accent_default: "По умолчанию",
    accent_blue: "Голубой",
    accent_teal: "Бирюзовый",
    accent_green: "Зелёный",
    accent_amber: "Янтарный",
    accent_rose: "Розовый",
    accent_violet: "Фиолетовый",
    notifications: "Уведомления",
    tags: "Теги",
    search_tags: "Поиск тегов",
    tags_hint: "Один тег на задачу. Иконку и цвет можно изменить.",
    tag_name: "Название тега",
    tag_icon: "Иконка",
    tag_color: "Цвет",
    new_tag: "Новый тег",
    edit_tag: "Изменить тег",
    delete_tag: "Удалить тег",
    confirm_delete_tag: "Подтвердить удаление",
    tags_empty_hint: "Добавьте теги в настройках.",
    open_folder: "Открыть папку",
    autostart: "Запускать с Windows",
    tray_hint: "Закрытие окна сворачивает его в трей.",
    calendar: "Календарь",
    all: "Все",
    calendar_prev: "Предыдущий месяц",
    calendar_next: "Следующий месяц",
    calendar_today: "Сегодня",
    calendar_empty: "На этот день задач нет",
    calendar_add: "Добавить",
    calendar_has_pending: "Есть незавершённые задачи",
    calendar_has_tasks: "Есть задачи",
    all_title: "Все задачи",
    all_empty_title: "Задач пока нет",
    all_empty_body: "Создайте первую задачу.",
    all_new: "Новая задача",
    all_search: "Поиск по названию и заметке",
    all_filter_all: "Все",
    all_filter_active: "Без архива",
    all_archived: "В архиве",
    all_filter_important: "Важные",
    all_status_filter: "Статус",
    all_no_results: "Ничего не найдено",
    all_clear_filters: "Сбросить фильтры",
    all_tag_filter: "Фильтр по тегу",
    all_tags: "Все теги",
    all_no_tag: "Без тега",
    no_date: "Без даты",
    selection_mark_done: "Выполнить",
    selection_mark_undone: "Вернуть",
    selection_delete: "Удалить",
    selection_clear: "Снять выделение",
    context_move_tomorrow: "Перенести на завтра",
    context_move_today: "Перенести на сегодня",
    context_skip_today: "Пропустить сегодня",
    context_mark_important: "Сделать важной",
    context_mark_normal: "Сделать обычной",
    toast_deleted: "Задача удалена",
    toast_skipped: "Задача пропущена",
    undo: "Отменить",
    only_today: "Эту задачу можно отметить в «Сегодня»",
    future_only: "Можно отметить только в день задачи",
    read_only: "Данные доступны только для чтения.",
    title_required: "Нужно название задачи.",
    date_invalid: "Проверьте дату: день, месяц и год должны образовывать существующую дату (ДД.ММ.ГГГГ).",
    weekdays_required: "Выберите хотя бы один день недели.",
    interval_invalid: "Интервал должен быть целым числом от 1 до 3650.",
    time_invalid: "Время должно быть в формате ЧЧ:ММ.",
    save_failed: "Не удалось сохранить задачу.",
    load_failed: "Не удалось загрузить данные.",
    task_not_found: "Задача не найдена.",
    tag_not_found: "Тег не найден.",
    future_occurrence: "Будущие повторения нельзя выполнять.",
    not_scheduled: "Задача не запланирована на эту дату.",
    one_off_today: "Разовую задачу можно выполнить только в её день.",
    skip_one_off: "Разовую задачу нельзя пропустить.",
    skip_archived: "Архивную задачу нельзя пропустить.",
    skip_completed: "Выполненное повторение нельзя пропустить.",
    invalid_order: "Порядок задач некорректен.",
    storage_error: "Не удалось прочитать или сохранить данные.",
    autostart_error: "Не удалось изменить автозапуск.",
    shortcut_invalid: "Некорректная горячая клавиша. Пример: Ctrl+Alt+T",
    shortcut_registered: "Не удалось зарегистрировать горячую клавишу. Возможно, её занимает другое приложение.",
    open_folder_failed: "Не удалось открыть папку данных.",
    tag_name_required: "Нужно название тега.",
    tag_name_too_long: "Название тега должно быть не длиннее 32 символов.",
    tag_name_exists: "Тег с таким названием уже есть.",
    tag_limit: "Можно создать не более 24 тегов.",
    tag_invalid: "Неизвестная иконка или цвет тега.",
    warning_invalid_data: "Часть данных была пропущена.",
    on: "Вкл.",
    off: "Выкл.",
    warnings: "Предупреждения",
    warning_backup: "Данные восстановлены из резервной копии.",
    warning_tray: "Значок в трее недоступен.",
    warning_hotkey: "Глобальная горячая клавиша недоступна.",
    warning_autostart: "Автозапуск недоступен.",
    time_format: "Формат времени",
    time_24h: "24 часа",
    time_12h: "12 часов",
    first_day_of_week: "Первый день недели",
    date_format: "Формат даты",
    date_format_locale: "Как в языке",
    default_sort: "Сортировка по умолчанию",
    sort_smart: "Умная",
    sort_manual: "Вручную",
    sort_priority: "Приоритет",
    sort_time: "Время",
    sort_smart_hint: "В списках дня: сначала просроченные, затем задачи со временем. Важные — выше, остальные сохраняют ваш порядок.",
    sort_manual_hint: "Порядок, который вы задаёте перетаскиванием задач.",
    sort_priority_hint: "Сначала важные задачи, затем ваш порядок.",
    sort_time_hint: "В списках дня: по времени напоминания от начала дня. Задачи без времени — в конце.",
    hide_completed: "Скрывать выполненные",
    hide_notes: "Скрывать заметки",
    pill: "Компактная полоска",
    pill_content: "Содержимое",
    pill_content_progress: "Прогресс",
    pill_content_next: "Следующая",
    pill_content_both: "Оба",
    pill_size: "Размер",
    pill_click: "Действие по клику",
    pill_click_expand: "Развернуть",
    pill_click_complete: "Выполнить следующую",
    pill_click_none: "Ничего",
    close_behavior: "Закрытие окна",
    close_to_tray: "Скрыть в трей",
    close_exit: "Завершить DayLedge",
    pill_window_mode_hint: "Настройки компактной полоски доступны в режиме виджета.",
    context_duplicate: "Дублировать",
    context_pin: "Закрепить вверху",
    context_unpin: "Открепить",
    context_postpone: "Отложить на…",
    context_remove_recurrence: "Снять повторение",
    postpone_title: "Отложить задачу",
    postpone_date: "Новая дата",
    postpone_confirm: "Отложить",
    postpone_in_3_days: "Через 3 дня",
    postpone_in_week: "Через неделю",
    notification_sound: "Звук уведомлений",
    quiet_hours: "Тихие часы",
    quiet_from: "С",
    quiet_to: "До",
    reminder_repeat: "Повторять напоминание",
    remind_before: "Напомнить заранее",
    theme_preset: "Палитра",
    preset_default: "Стандартная",
    preset_nord: "Nord",
    preset_warm: "Тёплая",
    preset_contrast: "Контрастная",
    stats: "Итоги",
    stats_title: "Статистика",
    stats_week: "Эта неделя",
    stats_month: "Этот месяц",
    stats_streak: "Серия дней",
    stats_best_streak: "Лучшая серия",
    stats_heatmap: "Активность (последние 16 недель)",
    stats_heatmap_empty: "Выполняйте задачи, чтобы увидеть активность.",
    stats_habits: "Серии привычек",
    stats_no_habits: "Пока нет повторяющихся задач.",
    stats_tags: "По тегам (этот месяц)",
    stats_tags_empty: "Выполняйте задачи, чтобы увидеть разбивку по тегам.",
    stats_other_tags: "Остальные теги",
    stats_less: "Меньше",
    stats_more: "Больше",
    updates: "Обновления",
    check_updates: "Проверять обновления автоматически",
    check_now: "Проверить сейчас",
    checking_updates: "Проверка обновлений…",
    update_up_to_date: "У вас последняя версия.",
    update_failed: "Не удалось проверить обновления.",
    update_download: "Обновить",
    version: "Версия",
    calendar_all_done: "Все задачи выполнены",
    postpone_past: "Нельзя отложить задачу на прошедшую дату.",
    postpone_same_date: "Выберите другую дату.",
    completed_cannot_move: "Выполненную задачу нельзя перенести.",
    update_open_failed: "Не удалось открыть страницу релиза.",
    time_am: "ДП",
    time_pm: "ПП",
};

pub fn tag_delete_confirmation(lang: Lang, name: &str, task_count: usize) -> String {
    match lang {
        Lang::En => match task_count {
            0 => format!("Delete tag \u{201c}{name}\u{201d}? It is not used by any tasks."),
            1 => format!("Delete tag \u{201c}{name}\u{201d}? It will be removed from 1 task."),
            count => {
                format!("Delete tag \u{201c}{name}\u{201d}? It will be removed from {count} tasks.")
            }
        },
        Lang::Ru => match task_count {
            0 => format!("Удалить тег «{name}»? Он не используется ни в одной задаче."),
            count => {
                let last_two = count % 100;
                let last_one = count % 10;
                let word = if last_one == 1 && last_two != 11 {
                    "задачи"
                } else {
                    "задач"
                };
                format!("Удалить тег «{name}»? Он будет снят с {count} {word}.")
            }
        },
    }
}

pub fn progress_tooltip(lang: Lang, completed: u32, total: u32) -> String {
    match lang {
        Lang::En => format!("Completed {completed} of {total}"),
        Lang::Ru => format!("Выполнено {completed} из {total}"),
    }
}

pub fn remaining_tooltip(lang: Lang, remaining: u32) -> String {
    match lang {
        Lang::En => match remaining {
            1 => "1 task left".to_string(),
            count => format!("{count} tasks left"),
        },
        Lang::Ru => format!("Осталось выполнить: {remaining}"),
    }
}

pub fn strings(lang: Lang) -> &'static Strings {
    match lang {
        Lang::En => &EN,
        Lang::Ru => &RU,
    }
}

const RU_MONTHS_GEN: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];
const RU_MONTHS_NOM: [&str; 12] = [
    "Январь",
    "Февраль",
    "Март",
    "Апрель",
    "Май",
    "Июнь",
    "Июль",
    "Август",
    "Сентябрь",
    "Октябрь",
    "Ноябрь",
    "Декабрь",
];
const RU_MONTHS_SHORT: [&str; 12] = [
    "янв.",
    "февр.",
    "мар.",
    "апр.",
    "мая",
    "июн.",
    "июл.",
    "авг.",
    "сент.",
    "окт.",
    "нояб.",
    "дек.",
];
const RU_WEEKDAYS_SHORT: [&str; 7] = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
#[allow(dead_code)]
const RU_WEEKDAYS_LONG: [&str; 7] = [
    "Понедельник",
    "Вторник",
    "Среда",
    "Четверг",
    "Пятница",
    "Суббота",
    "Воскресенье",
];

const EN_MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const EN_MONTHS_LONG: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const EN_WEEKDAYS_SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
#[allow(dead_code)]
const EN_WEEKDAYS_LONG: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

pub fn weekday_short(iso_weekday: u8, lang: Lang) -> &'static str {
    let index = (iso_weekday.clamp(1, 7) - 1) as usize;
    match lang {
        Lang::En => EN_WEEKDAYS_SHORT[index],
        Lang::Ru => RU_WEEKDAYS_SHORT[index],
    }
}

#[allow(dead_code)]
pub fn weekday_long(iso_weekday: u8, lang: Lang) -> &'static str {
    let index = (iso_weekday.clamp(1, 7) - 1) as usize;
    match lang {
        Lang::En => EN_WEEKDAYS_LONG[index],
        Lang::Ru => RU_WEEKDAYS_LONG[index],
    }
}

pub fn month_name(month: u32, lang: Lang) -> &'static str {
    let index = (month.clamp(1, 12) - 1) as usize;
    match lang {
        Lang::En => EN_MONTHS_LONG[index],
        Lang::Ru => RU_MONTHS_NOM[index],
    }
}

pub fn format_long_date(date: NaiveDate, lang: Lang) -> String {
    let weekday = date.weekday().number_from_monday() as u8;
    match lang {
        Lang::Ru => format!(
            "{} {}, {}",
            date.day(),
            RU_MONTHS_GEN[(date.month() - 1) as usize],
            weekday_short(weekday, lang)
        ),
        Lang::En => format!(
            "{}, {} {}",
            weekday_short(weekday, lang),
            EN_MONTHS_SHORT[(date.month() - 1) as usize],
            date.day()
        ),
    }
}

pub fn format_short_date(date: NaiveDate, lang: Lang) -> String {
    match lang {
        Lang::Ru => format!(
            "{} {}",
            date.day(),
            RU_MONTHS_SHORT[(date.month() - 1) as usize]
        ),
        Lang::En => format!(
            "{} {}",
            EN_MONTHS_SHORT[(date.month() - 1) as usize],
            date.day()
        ),
    }
}

pub fn format_month_year(year: i32, month: u32, lang: Lang) -> String {
    format!("{} {}", month_name(month, lang), year)
}

pub fn format_progress(done: usize, total: usize, lang: Lang) -> String {
    let s = strings(lang);
    format!("{} {} {} {}", done, s.of, total, s.done)
}

pub fn selection_count(count: usize, lang: Lang) -> String {
    match lang {
        Lang::En => format!("{count} selected"),
        Lang::Ru => format!("Выбрано: {count}"),
    }
}

#[cfg(test)]
pub fn reminder_at_label(time: chrono::NaiveTime, lang: Lang) -> String {
    let time = format_time(time);
    match lang {
        Lang::En => format!("Reminder at {time}"),
        Lang::Ru => format!("Напоминание в {time}"),
    }
}

#[cfg(test)]
pub fn calendar_add_label(date: NaiveDate, lang: Lang) -> String {
    let date = format_short_date(date, lang);
    match lang {
        Lang::En => format!("Add for {date}"),
        Lang::Ru => format!("Добавить на {date}"),
    }
}

pub fn tag_icon_label(icon: &str, lang: Lang) -> &'static str {
    match (icon, lang) {
        ("home", Lang::En) => "Home",
        ("heart", Lang::En) => "Heart",
        ("briefcase", Lang::En) => "Work",
        ("tag", Lang::En) => "Tag",
        ("star", Lang::En) => "Star",
        ("book", Lang::En) => "Book",
        ("cart", Lang::En) => "Shopping",
        ("dumbbell", Lang::En) => "Sport",
        ("plane", Lang::En) => "Travel",
        ("code", Lang::En) => "Code",
        ("music", Lang::En) => "Music",
        ("coffee", Lang::En) => "Coffee",
        ("home", Lang::Ru) => "Дом",
        ("heart", Lang::Ru) => "Сердце",
        ("briefcase", Lang::Ru) => "Работа",
        ("tag", Lang::Ru) => "Метка",
        ("star", Lang::Ru) => "Звезда",
        ("book", Lang::Ru) => "Книга",
        ("cart", Lang::Ru) => "Покупки",
        ("dumbbell", Lang::Ru) => "Спорт",
        ("plane", Lang::Ru) => "Поездка",
        ("code", Lang::Ru) => "Код",
        ("music", Lang::Ru) => "Музыка",
        ("coffee", Lang::Ru) => "Кофе",
        (_, Lang::En) => "Tag",
        (_, Lang::Ru) => "Метка",
    }
}

pub fn tag_color_label(color: &str, lang: Lang) -> &'static str {
    match (color, lang) {
        ("blue", Lang::En) => "Blue",
        ("green", Lang::En) => "Green",
        ("amber", Lang::En) => "Amber",
        ("rose", Lang::En) => "Rose",
        ("violet", Lang::En) => "Violet",
        ("teal", Lang::En) => "Teal",
        ("orange", Lang::En) => "Orange",
        ("gray", Lang::En) => "Gray",
        ("blue", Lang::Ru) => "Синий",
        ("green", Lang::Ru) => "Зелёный",
        ("amber", Lang::Ru) => "Жёлтый",
        ("rose", Lang::Ru) => "Розовый",
        ("violet", Lang::Ru) => "Фиолетовый",
        ("teal", Lang::Ru) => "Бирюзовый",
        ("orange", Lang::Ru) => "Оранжевый",
        ("gray", Lang::Ru) => "Серый",
        (_, Lang::En) => "Gray",
        (_, Lang::Ru) => "Серый",
    }
}

pub fn recurrence_label(task: &Task, lang: Lang) -> String {
    match &task.recurrence {
        RecurrenceRule::Once { date: Some(date) } => format_short_date(*date, lang),
        RecurrenceRule::Once { date: None } => String::new(),
        RecurrenceRule::Daily => match lang {
            Lang::En => "Daily".into(),
            Lang::Ru => "Ежедн.".into(),
        },
        RecurrenceRule::Weekly { weekdays } => {
            let mut days: Vec<u8> = weekdays.to_vec();
            days.sort_unstable();
            let labels = days
                .iter()
                .map(|day| weekday_short(*day, lang))
                .collect::<Vec<_>>()
                .join(", ");
            match lang {
                Lang::En => format!("Every {labels}"),
                Lang::Ru => labels,
            }
        }
        RecurrenceRule::Monthly { .. } => match lang {
            Lang::En => "Monthly".into(),
            Lang::Ru => "Ежемес.".into(),
        },
        RecurrenceRule::Yearly { .. } => match lang {
            Lang::En => "Yearly".into(),
            Lang::Ru => "Ежегод.".into(),
        },
        RecurrenceRule::EveryNDays { days } => match lang {
            Lang::En => format!("Every {days} d."),
            Lang::Ru => format!("Каждые {days} дн."),
        },
    }
}

#[cfg(test)]
pub fn format_time(time: chrono::NaiveTime) -> String {
    format_time_with(time, TimeFormat::H24, Lang::En)
}

pub fn format_time_with(time: chrono::NaiveTime, format: TimeFormat, lang: Lang) -> String {
    match format {
        TimeFormat::H24 => time.format("%H:%M").to_string(),
        TimeFormat::H12 => {
            let hour = time.hour() % 12;
            let hour = if hour == 0 { 12 } else { hour };
            let strings = strings(lang);
            let suffix = if time.hour() < 12 {
                strings.time_am
            } else {
                strings.time_pm
            };
            format!("{hour}:{:02} {suffix}", time.minute())
        }
    }
}

pub fn format_numeric_date(date: NaiveDate, format: DateFormat) -> String {
    match format {
        DateFormat::Mdy => format!("{:02}/{:02}/{:04}", date.month(), date.day(), date.year()),
        DateFormat::Ymd => format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day()),
        DateFormat::Locale | DateFormat::Dmy => {
            format!("{:02}.{:02}.{:04}", date.day(), date.month(), date.year())
        }
    }
}

pub fn format_long_date_with(date: NaiveDate, lang: Lang, format: DateFormat) -> String {
    match format {
        DateFormat::Locale => format_long_date(date, lang),
        other => format_numeric_date(date, other),
    }
}

pub fn format_short_date_with(date: NaiveDate, lang: Lang, format: DateFormat) -> String {
    match format {
        DateFormat::Locale => format_short_date(date, lang),
        other => format_numeric_date(date, other),
    }
}

pub fn reminder_at_label_with(time: chrono::NaiveTime, lang: Lang, format: TimeFormat) -> String {
    let time = format_time_with(time, format, lang);
    match lang {
        Lang::En => format!("Reminder at {time}"),
        Lang::Ru => format!("Напоминание в {time}"),
    }
}

pub fn calendar_add_label_with(date: NaiveDate, lang: Lang, format: DateFormat) -> String {
    let date = format_short_date_with(date, lang, format);
    match lang {
        Lang::En => format!("Add for {date}"),
        Lang::Ru => format!("Добавить на {date}"),
    }
}

pub fn recurrence_label_with(task: &Task, lang: Lang, format: DateFormat) -> String {
    match (&task.recurrence, format) {
        (RecurrenceRule::Once { date: Some(date) }, format) => {
            format_short_date_with(*date, lang, format)
        }
        _ => recurrence_label(task, lang),
    }
}

pub fn weekday_order(first: FirstDayOfWeek) -> [u8; 7] {
    match first {
        FirstDayOfWeek::Monday => [1, 2, 3, 4, 5, 6, 7],
        FirstDayOfWeek::Sunday => [7, 1, 2, 3, 4, 5, 6],
    }
}

pub fn date_format_pattern(lang: Lang, format: DateFormat) -> &'static str {
    match (lang, format) {
        (Lang::En, DateFormat::Locale | DateFormat::Mdy) => "MM/DD/YYYY",
        (Lang::En, DateFormat::Dmy) => "DD.MM.YYYY",
        (Lang::Ru, DateFormat::Locale | DateFormat::Dmy) => "ДД.ММ.ГГГГ",
        (Lang::Ru, DateFormat::Mdy) => "ММ/ДД/ГГГГ",
        (Lang::En, DateFormat::Ymd) => "YYYY-MM-DD",
        (Lang::Ru, DateFormat::Ymd) => "ГГГГ-ММ-ДД",
    }
}

pub fn date_invalid_message(lang: Lang, format: DateFormat) -> String {
    let pattern = date_format_pattern(lang, format);
    match lang {
        Lang::En => format!("Enter a valid date in {pattern} format."),
        Lang::Ru => format!(
            "Проверьте дату: день, месяц и год должны образовывать существующую дату ({pattern})."
        ),
    }
}

pub fn repeat_interval_label(minutes: u16, lang: Lang) -> String {
    match (minutes, lang) {
        (0, Lang::En) => strings(lang).off.to_string(),
        (0, Lang::Ru) => strings(lang).off.to_string(),
        (minutes, Lang::En) => format!("Every {minutes} min"),
        (minutes, Lang::Ru) => format!("Каждые {minutes} мин"),
    }
}

pub fn remind_before_label(minutes: u16, lang: Lang) -> String {
    match (minutes, lang) {
        (0, Lang::En) => "On time".to_string(),
        (0, Lang::Ru) => "Вовремя".to_string(),
        (minutes, Lang::En) => format!("{minutes} min before"),
        (minutes, Lang::Ru) => format!("За {minutes} мин"),
    }
}

pub fn format_streak_days(days: u32, lang: Lang) -> String {
    match lang {
        Lang::En => {
            if days == 1 {
                "1 day".to_string()
            } else {
                format!("{days} days")
            }
        }
        Lang::Ru => {
            let last_two = days % 100;
            let last_one = days % 10;
            let word = if last_one == 1 && last_two != 11 {
                "день"
            } else if (2..=4).contains(&last_one) && !(12..=14).contains(&last_two) {
                "дня"
            } else {
                "дней"
            };
            format!("{days} {word}")
        }
    }
}

pub fn update_available_message(lang: Lang, version: &str) -> String {
    let version = version.trim_start_matches(['v', 'V']);
    match lang {
        Lang::En => format!("Version {version} is available."),
        Lang::Ru => format!("Доступна версия {version}."),
    }
}

pub fn heatmap_day_tooltip(lang: Lang, date: &str, count: u32) -> String {
    match lang {
        Lang::En => match count {
            0 => format!("{date}: no completed tasks"),
            1 => format!("{date}: 1 task completed"),
            count => format!("{date}: {count} tasks completed"),
        },
        Lang::Ru => match count {
            0 => format!("{date}: нет выполненных задач"),
            count => format!("{date}: выполнено задач — {count}"),
        },
    }
}

pub fn format_completion_percent(completed: u32, total: u32) -> String {
    let percent = if total == 0 {
        0
    } else {
        ((u64::from(completed) * 100 + u64::from(total) / 2) / u64::from(total)) as u32
    };
    format!("{percent}%")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::{Language, Priority, RecurrenceRule, Task};
    use chrono::{NaiveDate, NaiveTime};

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("valid date")
    }

    fn task_with(rule: RecurrenceRule) -> Task {
        Task::new("Task", rule, date(2026, 12, 14), None, 0)
    }

    #[test]
    fn formats_dates_times_and_labels_for_configured_formats() {
        let day = date(2026, 12, 14);
        assert_eq!(
            format_time_with(
                NaiveTime::from_hms_opt(15, 5, 0).expect("time"),
                TimeFormat::H12,
                Lang::En
            ),
            "3:05 PM"
        );
        assert_eq!(
            format_time_with(
                NaiveTime::from_hms_opt(0, 30, 0).expect("time"),
                TimeFormat::H12,
                Lang::En
            ),
            "12:30 AM"
        );
        assert_eq!(
            format_time_with(
                NaiveTime::from_hms_opt(12, 0, 0).expect("time"),
                TimeFormat::H12,
                Lang::En
            ),
            "12:00 PM"
        );
        assert_eq!(
            format_time_with(
                NaiveTime::from_hms_opt(15, 5, 0).expect("time"),
                TimeFormat::H12,
                Lang::Ru
            ),
            "3:05 ПП"
        );
        assert_eq!(
            format_long_date_with(day, Lang::En, DateFormat::Dmy),
            "14.12.2026"
        );
        assert_eq!(
            format_long_date_with(day, Lang::En, DateFormat::Mdy),
            "12/14/2026"
        );
        assert_eq!(
            format_short_date_with(day, Lang::Ru, DateFormat::Ymd),
            "2026-12-14"
        );
        assert_eq!(
            format_long_date_with(day, Lang::En, DateFormat::Locale),
            "Mon, Dec 14"
        );
        let time = NaiveTime::from_hms_opt(21, 0, 0).expect("time");
        assert_eq!(
            reminder_at_label_with(time, Lang::En, TimeFormat::H12),
            "Reminder at 9:00 PM"
        );
        assert_eq!(
            calendar_add_label_with(day, Lang::En, DateFormat::Ymd),
            "Add for 2026-12-14"
        );
        assert_eq!(weekday_order(FirstDayOfWeek::Monday), [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(weekday_order(FirstDayOfWeek::Sunday), [7, 1, 2, 3, 4, 5, 6]);
        assert_eq!(date_format_pattern(Lang::En, DateFormat::Mdy), "MM/DD/YYYY");
        assert_eq!(
            date_format_pattern(Lang::En, DateFormat::Locale),
            "MM/DD/YYYY"
        );
        assert_eq!(
            date_format_pattern(Lang::Ru, DateFormat::Locale),
            "ДД.ММ.ГГГГ"
        );
        assert_eq!(
            update_available_message(Lang::En, "v0.4.0"),
            "Version 0.4.0 is available."
        );
        assert!(date_invalid_message(Lang::Ru, DateFormat::Ymd).contains("ГГГГ-ММ-ДД"));
        assert_eq!(repeat_interval_label(0, Lang::En), "Off");
        assert_eq!(repeat_interval_label(15, Lang::En), "Every 15 min");
        assert_eq!(remind_before_label(0, Lang::Ru), "Вовремя");
        assert_eq!(remind_before_label(10, Lang::Ru), "За 10 мин");
        assert_eq!(format_streak_days(1, Lang::Ru), "1 день");
        assert_eq!(format_streak_days(2, Lang::Ru), "2 дня");
        assert_eq!(format_streak_days(5, Lang::Ru), "5 дней");
        assert_eq!(format_streak_days(21, Lang::Ru), "21 день");
        assert_eq!(format_completion_percent(1, 3), "33%");
        assert_eq!(format_completion_percent(0, 0), "0%");
        assert!(heatmap_day_tooltip(Lang::En, "Dec 14", 2).contains("2 tasks"));
    }

    #[test]
    fn converts_between_lang_and_language_in_both_directions() {
        assert_eq!(Lang::from(Language::En), Lang::En);
        assert_eq!(Lang::from(Language::Ru), Lang::Ru);
        assert_eq!(Language::from(Lang::En), Language::En);
        assert_eq!(Language::from(Lang::Ru), Language::Ru);
        assert!(!Lang::En.is_ru());
        assert!(Lang::Ru.is_ru());
    }

    #[test]
    fn weekday_names_cover_all_iso_weekdays() {
        let en_short = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let ru_short = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
        let en_long = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ];
        let ru_long = [
            "Понедельник",
            "Вторник",
            "Среда",
            "Четверг",
            "Пятница",
            "Суббота",
            "Воскресенье",
        ];
        for i in 0..7 {
            let weekday = (i + 1) as u8;
            assert_eq!(weekday_short(weekday, Lang::En), en_short[i]);
            assert_eq!(weekday_short(weekday, Lang::Ru), ru_short[i]);
            assert_eq!(weekday_long(weekday, Lang::En), en_long[i]);
            assert_eq!(weekday_long(weekday, Lang::Ru), ru_long[i]);
        }
        // Out-of-range values clamp into 1..=7.
        assert_eq!(weekday_short(0, Lang::En), "Mon");
        assert_eq!(weekday_short(8, Lang::En), "Sun");
        assert_eq!(weekday_long(0, Lang::Ru), "Понедельник");
        assert_eq!(weekday_long(8, Lang::Ru), "Воскресенье");
    }

    #[test]
    fn month_names_cover_all_months_and_boundaries() {
        let en = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let ru = [
            "Январь",
            "Февраль",
            "Март",
            "Апрель",
            "Май",
            "Июнь",
            "Июль",
            "Август",
            "Сентябрь",
            "Октябрь",
            "Ноябрь",
            "Декабрь",
        ];
        for month in 1..=12 {
            let index = (month - 1) as usize;
            assert_eq!(month_name(month, Lang::En), en[index]);
            assert_eq!(month_name(month, Lang::Ru), ru[index]);
            assert!(!month_name(month, Lang::En).is_empty());
            assert!(!month_name(month, Lang::Ru).is_empty());
        }
        assert_eq!(month_name(1, Lang::En), "January");
        assert_eq!(month_name(12, Lang::En), "December");
        assert_eq!(month_name(0, Lang::En), "January");
        assert_eq!(month_name(13, Lang::En), "December");
        assert_eq!(month_name(0, Lang::Ru), "Январь");
        assert_eq!(month_name(13, Lang::Ru), "Декабрь");
    }

    #[test]
    fn formats_long_dates_in_both_languages() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 14).expect("date");
        assert_eq!(format_long_date(date, Lang::Ru), "14 декабря, Пн");
        assert_eq!(format_long_date(date, Lang::En), "Mon, Dec 14");
    }

    #[test]
    fn formats_short_dates_and_progress() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 18).expect("date");
        assert_eq!(format_short_date(date, Lang::Ru), "18 дек.");
        assert_eq!(format_short_date(date, Lang::En), "Dec 18");
        assert_eq!(format_progress(7, 8, Lang::Ru), "7 из 8 выполнено");
        assert_eq!(format_progress(7, 8, Lang::En), "7 of 8 done");
    }

    #[test]
    fn labels_weekly_recurrence_with_short_weekdays() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 14).expect("date");
        let task = Task::new(
            "Task",
            RecurrenceRule::Weekly {
                weekdays: vec![1, 3, 5],
            },
            date,
            None,
            0,
        );
        assert_eq!(recurrence_label(&task, Lang::Ru), "Пн, Ср, Пт");
        assert_eq!(recurrence_label(&task, Lang::En), "Every Mon, Wed, Fri");
        assert_eq!(task.priority, Priority::Normal);
    }

    #[test]
    fn formats_short_dates_months_and_times() {
        assert_eq!(format_short_date(date(2026, 1, 1), Lang::En), "Jan 1");
        assert_eq!(format_short_date(date(2026, 1, 1), Lang::Ru), "1 янв.");
        assert_eq!(format_short_date(date(2026, 12, 31), Lang::En), "Dec 31");
        assert_eq!(format_short_date(date(2026, 12, 31), Lang::Ru), "31 дек.");

        assert_eq!(format_long_date(date(2026, 1, 1), Lang::En), "Thu, Jan 1");
        assert_eq!(format_long_date(date(2026, 1, 1), Lang::Ru), "1 января, Чт");

        assert_eq!(format_month_year(2026, 1, Lang::En), "January 2026");
        assert_eq!(format_month_year(2026, 12, Lang::En), "December 2026");
        assert_eq!(format_month_year(2026, 1, Lang::Ru), "Январь 2026");
        assert_eq!(format_month_year(2026, 12, Lang::Ru), "Декабрь 2026");

        assert_eq!(
            format_time(NaiveTime::from_hms_opt(0, 0, 0).expect("time")),
            "00:00"
        );
        assert_eq!(
            format_time(NaiveTime::from_hms_opt(9, 5, 0).expect("time")),
            "09:05"
        );
        assert_eq!(
            format_time(NaiveTime::from_hms_opt(23, 59, 0).expect("time")),
            "23:59"
        );
    }

    #[test]
    fn formats_selection_counts_and_progress_in_both_languages() {
        assert_eq!(selection_count(0, Lang::En), "0 selected");
        assert_eq!(selection_count(5, Lang::En), "5 selected");
        assert_eq!(selection_count(0, Lang::Ru), "Выбрано: 0");
        assert_eq!(selection_count(5, Lang::Ru), "Выбрано: 5");
        assert_eq!(format_progress(0, 0, Lang::En), "0 of 0 done");
        assert_eq!(format_progress(0, 0, Lang::Ru), "0 из 0 выполнено");
    }

    #[test]
    fn labels_every_recurrence_variant_in_both_languages() {
        let once = task_with(RecurrenceRule::Once {
            date: Some(date(2026, 12, 18)),
        });
        assert_eq!(recurrence_label(&once, Lang::En), "Dec 18");
        assert_eq!(recurrence_label(&once, Lang::Ru), "18 дек.");

        let unscheduled = task_with(RecurrenceRule::Once { date: None });
        assert_eq!(recurrence_label(&unscheduled, Lang::En), "");
        assert_eq!(recurrence_label(&unscheduled, Lang::Ru), "");

        let daily = task_with(RecurrenceRule::Daily);
        assert_eq!(recurrence_label(&daily, Lang::En), "Daily");
        assert_eq!(recurrence_label(&daily, Lang::Ru), "Ежедн.");

        let monthly = task_with(RecurrenceRule::Monthly { day: 15 });
        assert_eq!(recurrence_label(&monthly, Lang::En), "Monthly");
        assert_eq!(recurrence_label(&monthly, Lang::Ru), "Ежемес.");

        let yearly = task_with(RecurrenceRule::Yearly { month: 1, day: 1 });
        assert_eq!(recurrence_label(&yearly, Lang::En), "Yearly");
        assert_eq!(recurrence_label(&yearly, Lang::Ru), "Ежегод.");

        let every = task_with(RecurrenceRule::EveryNDays { days: 3 });
        assert_eq!(recurrence_label(&every, Lang::En), "Every 3 d.");
        assert_eq!(recurrence_label(&every, Lang::Ru), "Каждые 3 дн.");

        let every_large = task_with(RecurrenceRule::EveryNDays { days: 3650 });
        assert_eq!(recurrence_label(&every_large, Lang::En), "Every 3650 d.");
        assert_eq!(recurrence_label(&every_large, Lang::Ru), "Каждые 3650 дн.");
    }

    #[test]
    fn weekly_recurrence_sorts_weekdays_and_formats_all_days() {
        let unsorted = task_with(RecurrenceRule::Weekly {
            weekdays: vec![7, 1, 5, 3],
        });
        assert_eq!(
            recurrence_label(&unsorted, Lang::En),
            "Every Mon, Wed, Fri, Sun"
        );
        assert_eq!(recurrence_label(&unsorted, Lang::Ru), "Пн, Ср, Пт, Вс");

        let all = task_with(RecurrenceRule::Weekly {
            weekdays: (1..=7).rev().collect(),
        });
        assert_eq!(
            recurrence_label(&all, Lang::En),
            "Every Mon, Tue, Wed, Thu, Fri, Sat, Sun"
        );
        assert_eq!(
            recurrence_label(&all, Lang::Ru),
            "Пн, Вт, Ср, Чт, Пт, Сб, Вс"
        );
    }

    #[test]
    fn formats_tooltip_labels_and_tag_names() {
        let day = date(2026, 12, 15);
        let time = NaiveTime::from_hms_opt(9, 30, 0).expect("time");
        assert_eq!(reminder_at_label(time, Lang::En), "Reminder at 09:30");
        assert_eq!(reminder_at_label(time, Lang::Ru), "Напоминание в 09:30");
        assert_eq!(calendar_add_label(day, Lang::En), "Add for Dec 15");
        assert_eq!(calendar_add_label(day, Lang::Ru), "Добавить на 15 дек.");
        assert_eq!(tag_icon_label("briefcase", Lang::En), "Work");
        assert_eq!(tag_icon_label("briefcase", Lang::Ru), "Работа");
        assert_eq!(tag_icon_label("unknown", Lang::En), "Tag");
        assert_eq!(tag_icon_label("unknown", Lang::Ru), "Метка");
        assert_eq!(tag_color_label("orange", Lang::En), "Orange");
        assert_eq!(tag_color_label("orange", Lang::Ru), "Оранжевый");
        assert_eq!(tag_color_label("unknown", Lang::En), "Gray");
        assert_eq!(tag_color_label("unknown", Lang::Ru), "Серый");
    }

    #[test]
    fn tooltip_helpers_and_tag_delete_confirmation_are_localized() {
        assert_eq!(progress_tooltip(Lang::En, 6, 8), "Completed 6 of 8");
        assert_eq!(progress_tooltip(Lang::Ru, 6, 8), "Выполнено 6 из 8");
        assert_eq!(remaining_tooltip(Lang::En, 1), "1 task left");
        assert_eq!(remaining_tooltip(Lang::En, 3), "3 tasks left");
        assert_eq!(remaining_tooltip(Lang::Ru, 2), "Осталось выполнить: 2");
        assert_eq!(
            tag_delete_confirmation(Lang::En, "Home", 0),
            "Delete tag \u{201c}Home\u{201d}? It is not used by any tasks."
        );
        assert_eq!(
            tag_delete_confirmation(Lang::En, "Home", 1),
            "Delete tag \u{201c}Home\u{201d}? It will be removed from 1 task."
        );
        assert_eq!(
            tag_delete_confirmation(Lang::En, "Home", 4),
            "Delete tag \u{201c}Home\u{201d}? It will be removed from 4 tasks."
        );
        assert_eq!(
            tag_delete_confirmation(Lang::Ru, "Дом", 0),
            "Удалить тег «Дом»? Он не используется ни в одной задаче."
        );
        assert_eq!(
            tag_delete_confirmation(Lang::Ru, "Дом", 1),
            "Удалить тег «Дом»? Он будет снят с 1 задачи."
        );
        assert_eq!(
            tag_delete_confirmation(Lang::Ru, "Дом", 2),
            "Удалить тег «Дом»? Он будет снят с 2 задач."
        );
        assert_eq!(
            tag_delete_confirmation(Lang::Ru, "Дом", 21),
            "Удалить тег «Дом»? Он будет снят с 21 задачи."
        );
    }

    #[test]
    fn strings_have_nonempty_required_labels_in_both_languages() {
        let en = strings(Lang::En);
        let ru = strings(Lang::Ru);
        for s in [en, ru] {
            for label in [
                s.app_name,
                s.today,
                s.tomorrow,
                s.of,
                s.done,
                s.save,
                s.cancel,
                s.close,
                s.settings,
                s.tray_show_hide,
                s.tray_autostart,
                s.tray_exit,
                s.new_task,
                s.selection_mark_done,
                s.selection_mark_undone,
                s.selection_delete,
                s.selection_clear,
                s.accent_invalid,
            ] {
                assert!(!label.trim().is_empty());
            }
        }
        assert_eq!(en.app_name, ru.app_name);
        assert_ne!(en.today, ru.today);
        assert_ne!(en.tomorrow, ru.tomorrow);
        assert_ne!(en.of, ru.of);
        assert_ne!(en.done, ru.done);
        assert_ne!(en.save, ru.save);
        assert_ne!(en.cancel, ru.cancel);
        assert_ne!(en.close, ru.close);
        assert_ne!(en.settings, ru.settings);
        assert_ne!(en.tray_show_hide, ru.tray_show_hide);
        assert_ne!(en.tray_autostart, ru.tray_autostart);
        assert_ne!(en.tray_exit, ru.tray_exit);
        assert_ne!(en.selection_mark_done, ru.selection_mark_done);
        assert_ne!(en.selection_mark_undone, ru.selection_mark_undone);
        assert_ne!(en.selection_delete, ru.selection_delete);
        assert_ne!(en.selection_clear, ru.selection_clear);
    }
}
