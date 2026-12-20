//! Windows toast notifications, background scheduler and click/action handling.

use crate::domain::engine;
use crate::domain::models::{AppData, Language, RecurrenceRule, Settings};
use crate::i18n::format_time_with;
use crate::store::SharedStore;
use chrono::{DateTime, Local, NaiveDate, NaiveTime, Timelike};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration as StdDuration;
use uuid::Uuid;

pub const APP_ID: &str = "com.dayledge.app";
const SHORTCUT_NAME: &str = "DayLedge.lnk";
const TARGET_MARKER: &str = "shortcut-target.txt";
const TICK: StdDuration = StdDuration::from_secs(20);
const SNOOZE_SECS: u64 = 10 * 60;

type DeliveryKey = (NaiveDate, Uuid, NaiveTime);

/// Registers the process AUMID and ensures the Start Menu shortcut.
pub fn init_identity() {
    if let Err(error) = set_process_aumid() {
        eprintln!("[aumid] could not set process AppUserModelID: {error}");
    }
    match ensure_start_menu_shortcut() {
        Ok(true) => eprintln!("[aumid] Start Menu shortcut prepared for toast identity"),
        Ok(false) => {}
        Err(error) => eprintln!("[aumid] shortcut setup skipped: {error}"),
    }
}

pub fn shortcut_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|dirs| {
        dirs.data_dir()
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join(SHORTCUT_NAME)
    })
}

fn target_marker_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|dirs| dirs.data_dir().join("DayLedge").join(TARGET_MARKER))
}

/// Ensures the shortcut exists and points at the current executable.
pub fn ensure_start_menu_shortcut() -> Result<bool, String> {
    let shortcut = shortcut_path().ok_or_else(|| "APPDATA is unavailable".to_string())?;
    let exe = std::env::current_exe()
        .map_err(|error| format!("could not resolve current executable: {error}"))?;

    let existed = shortcut.exists();
    let marker = target_marker_path();
    let marker_matches = marker
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|value| {
            let mut lines = value.lines();
            lines.next() == Some(APP_ID) && lines.next().map(Path::new) == Some(exe.as_path())
        });
    if existed && marker_matches {
        return Ok(false);
    }

    if let Some(parent) = shortcut.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("could not create Start Menu folder: {error}"))?;
    }
    create_shortcut(&exe, &shortcut)?;

    if let Some(marker) = marker {
        if let Some(parent) = marker.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let content = format!("{APP_ID}\n{}", exe.display());
        if let Err(error) = std::fs::write(&marker, content) {
            eprintln!("[aumid] could not record shortcut target: {error}");
        }
    }

    Ok(!existed)
}

#[cfg(windows)]
fn set_process_aumid() -> Result<(), String> {
    use windows::core::PCWSTR;

    let app_id: Vec<u16> = APP_ID.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(PCWSTR(app_id.as_ptr()))
    }
    .map_err(|error| format!("{error}"))
}

#[cfg(not(windows))]
fn set_process_aumid() -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn create_shortcut(exe: &Path, shortcut: &Path) -> Result<(), String> {
    let exe = exe.to_path_buf();
    let shortcut = shortcut.to_path_buf();
    // COM lives on a dedicated thread so we never fight the UI thread's apartment.
    std::thread::spawn(move || create_shortcut_inner(&exe, &shortcut))
        .join()
        .map_err(|_| "shortcut worker thread panicked".to_string())?
}

#[cfg(not(windows))]
fn create_shortcut(_exe: &Path, _shortcut: &Path) -> Result<(), String> {
    Err("shortcuts are only supported on Windows".to_string())
}

#[cfg(windows)]
fn create_shortcut_inner(exe: &Path, shortcut: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::{PROPERTYKEY, RPC_E_CHANGED_MODE};
    use windows::Win32::System::Com::StructuredStorage::{
        PROPVARIANT, PROPVARIANT_0_0, PropVariantClear,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemAlloc, CoUninitialize, IPersistFile,
    };
    use windows::Win32::System::Variant::VT_LPWSTR;
    use windows::Win32::UI::Shell::IShellLinkW;
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::core::{GUID, Interface, PCWSTR, PWSTR};

    const CLSID_SHELL_LINK: GUID = GUID {
        data1: 0x0002_1401,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    // {9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}, PID 5
    const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID {
            data1: 0x9F4C_2855,
            data2: 0x9F79,
            data3: 0x4B39,
            data4: [0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3],
        },
        pid: 5,
    };

    fn wide(value: &std::ffi::OsStr) -> Vec<u16> {
        value.encode_wide().chain(std::iter::once(0)).collect()
    }

    let exe_wide = wide(exe.as_os_str());
    let shortcut_wide = wide(shortcut.as_os_str());
    let workdir_wide = exe
        .parent()
        .map(|dir| wide(dir.as_os_str()))
        .unwrap_or_else(|| wide(std::ffi::OsStr::new(".")));
    let description: Vec<u16> = "DayLedge - daily tasks"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let should_uninitialize = hr.is_ok();
    if hr.is_err() && hr != RPC_E_CHANGED_MODE {
        return Err(format!("CoInitializeEx failed: {hr}"));
    }

    let result = (|| -> Result<(), String> {
        let link: IShellLinkW = unsafe {
            CoCreateInstance(
                &CLSID_SHELL_LINK,
                None::<&windows::core::IUnknown>,
                CLSCTX_INPROC_SERVER,
            )
        }
        .map_err(|error| format!("CoCreateInstance(ShellLink) failed: {error}"))?;

        unsafe {
            link.SetPath(PCWSTR(exe_wide.as_ptr()))
                .map_err(|error| format!("IShellLink::SetPath failed: {error}"))?;
            link.SetWorkingDirectory(PCWSTR(workdir_wide.as_ptr()))
                .map_err(|error| format!("IShellLink::SetWorkingDirectory failed: {error}"))?;
            link.SetDescription(PCWSTR(description.as_ptr()))
                .map_err(|error| format!("IShellLink::SetDescription failed: {error}"))?;
            link.SetIconLocation(PCWSTR(exe_wide.as_ptr()), 0)
                .map_err(|error| format!("IShellLink::SetIconLocation failed: {error}"))?;
        }

        let store: IPropertyStore = link
            .cast()
            .map_err(|error| format!("ShellLink -> IPropertyStore failed: {error}"))?;
        let aumid: Vec<u16> = APP_ID.encode_utf16().chain(std::iter::once(0)).collect();
        let aumid_ptr =
            unsafe { CoTaskMemAlloc(aumid.len() * std::mem::size_of::<u16>()) } as *mut u16;
        if aumid_ptr.is_null() {
            return Err("CoTaskMemAlloc failed for the AUMID".into());
        }
        unsafe {
            std::ptr::copy_nonoverlapping(aumid.as_ptr(), aumid_ptr, aumid.len());
        }

        let mut value = PROPVARIANT::default();
        let set_result = unsafe {
            let inner: &mut PROPVARIANT_0_0 = &mut value.Anonymous.Anonymous;
            inner.vt = VT_LPWSTR;
            inner.Anonymous.pwszVal = PWSTR(aumid_ptr);
            store
                .SetValue(&PKEY_APP_USER_MODEL_ID, &value)
                .map_err(|error| format!("IPropertyStore::SetValue(AUMID) failed: {error}"))
        };
        // SetValue copies the string; free the CoTaskMemAlloc'd buffer either way.
        unsafe {
            let _ = PropVariantClear(&mut value);
        }
        set_result?;

        let persist: IPersistFile = link
            .cast()
            .map_err(|error| format!("ShellLink -> IPersistFile failed: {error}"))?;
        unsafe { persist.Save(PCWSTR(shortcut_wide.as_ptr()), true) }
            .map_err(|error| format!("IPersistFile::Save failed: {error}"))
    })();

    if should_uninitialize {
        unsafe { CoUninitialize() };
    }
    result
}

fn header(language: Language) -> &'static str {
    match language {
        Language::En => "Reminder",
        Language::Ru => "Напоминание",
    }
}

fn action_labels(language: Language) -> (&'static str, &'static str) {
    match language {
        Language::En => ("Done", "Snooze 10 min"),
        Language::Ru => ("Готово", "Отложить 10 мин"),
    }
}

/// Whether `now` falls inside the configured quiet-hours window.
pub fn is_quiet_time(settings: &Settings, now: DateTime<Local>) -> bool {
    settings.is_quiet_hour(now.hour())
}

/// Pending repeat reminders shared with snooze callbacks.
type RepeatMap = Arc<Mutex<HashMap<DeliveryKey, DateTime<Local>>>>;

/// Spawns the single background scheduler loop (first tick immediately).
pub fn start_scheduler(shared: SharedStore, hwnd: isize) {
    std::thread::spawn(move || {
        let mut delivered_memory: HashSet<DeliveryKey> = HashSet::new();
        let repeat_next: RepeatMap = Arc::new(Mutex::new(HashMap::new()));
        let mut last_tick = Local::now();
        loop {
            tick(
                &shared,
                hwnd,
                &mut delivered_memory,
                &repeat_next,
                &mut last_tick,
            );
            std::thread::sleep(TICK);
        }
    });
}

fn reminder_lookback(elapsed_seconds: u64) -> chrono::Duration {
    chrono::Duration::seconds(elapsed_seconds.clamp(15 * 60, 12 * 60 * 60) as i64)
}

fn collect_due_reminders(
    data: &AppData,
    now: DateTime<Local>,
    lookback: chrono::Duration,
    delivered_memory: &HashSet<DeliveryKey>,
) -> Vec<engine::DueReminder> {
    if !data.settings.notifications_enabled {
        return Vec::new();
    }
    engine::due_reminders_with_lookback(data, now, data.settings.day_start_hour, lookback)
        .into_iter()
        .filter(|reminder| {
            !delivered_memory.contains(&(
                reminder.logical_date,
                reminder.task_id,
                reminder.reminder_time,
            ))
        })
        .collect()
}

fn lock_repeats(
    repeat_next: &RepeatMap,
) -> std::sync::MutexGuard<'_, HashMap<DeliveryKey, DateTime<Local>>> {
    repeat_next
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

fn tick(
    shared: &SharedStore,
    hwnd: isize,
    delivered_memory: &mut HashSet<DeliveryKey>,
    repeat_next: &RepeatMap,
    last_tick: &mut DateTime<Local>,
) {
    tick_at(
        Local::now(),
        shared,
        hwnd,
        delivered_memory,
        repeat_next,
        last_tick,
        send_reminder,
    );
}

#[allow(clippy::too_many_arguments)]
fn tick_at(
    now: DateTime<Local>,
    shared: &SharedStore,
    hwnd: isize,
    delivered_memory: &mut HashSet<DeliveryKey>,
    repeat_next: &RepeatMap,
    last_tick: &mut DateTime<Local>,
    mut deliver: impl FnMut(
        &SharedStore,
        isize,
        Uuid,
        &str,
        NaiveTime,
        NaiveDate,
        RepeatMap,
    ) -> Result<(), String>,
) {
    let elapsed = (now - *last_tick).num_seconds().max(0) as u64;
    let lookback = reminder_lookback(elapsed);
    let (day_changed, today, due, suppressed, repeat_due, repeat_interval) = {
        let mut store = shared.lock();
        let day_changed = store.refresh_today();
        let today = store.today;
        let quiet = is_quiet_time(&store.data.settings, now);
        let candidates = collect_due_reminders(&store.data, now, lookback, &*delivered_memory);
        let (due, suppressed) = if quiet {
            (Vec::new(), candidates)
        } else {
            (candidates, Vec::new())
        };
        let repeat_interval = store.data.settings.reminder_repeat_minutes;
        let yesterday = today.pred_opt().unwrap_or(today);
        let mut repeat_due: Vec<(DeliveryKey, engine::DueReminder)> = Vec::new();
        {
            let mut repeats = lock_repeats(repeat_next);
            repeats.retain(|(date, _, _), _| *date >= yesterday);
            if !store.data.settings.notifications_enabled || repeat_interval == 0 {
                repeats.clear();
            } else if !repeats.is_empty() {
                let mut remove = Vec::new();
                for (key, next_at) in repeats.iter() {
                    let (date, task_id, reminder_time) = *key;
                    if date < today || store.data.task(task_id).is_none() {
                        remove.push(*key);
                        continue;
                    }
                    if quiet || now < *next_at {
                        continue;
                    }
                    let active = store.data.task(task_id).is_some_and(|task| {
                        !task.archived
                            && task.reminder_time == Some(reminder_time)
                            && !store.data.is_completed_on(task_id, date)
                            && !store.data.is_skipped_on(task_id, date)
                            && engine::task_view_on_at(&store.data, task, date, today)
                                .is_some_and(|view| !view.completed)
                    });
                    if active {
                        if let Some(task) = store.data.task(task_id) {
                            repeat_due.push((
                                *key,
                                engine::DueReminder {
                                    task_id,
                                    title: task.title.clone(),
                                    reminder_time,
                                    logical_date: date,
                                },
                            ));
                        } else {
                            remove.push(*key);
                        }
                    } else {
                        remove.push(*key);
                    }
                }
                for key in remove {
                    repeats.remove(&key);
                }
            }
        }
        (
            day_changed,
            today,
            due,
            suppressed,
            repeat_due,
            repeat_interval,
        )
    };
    if day_changed {
        shared.bump();
    }

    // Deliver first; only successful deliveries are recorded as fired. If persistence
    // fails, the in-memory set still prevents a 20-second retry storm this session.
    let mut delivered = Vec::new();
    for reminder in &due {
        match deliver(
            shared,
            hwnd,
            reminder.task_id,
            &reminder.title,
            reminder.reminder_time,
            reminder.logical_date,
            repeat_next.clone(),
        ) {
            Ok(()) => {
                delivered.push(reminder.clone());
                delivered_memory.insert((
                    reminder.logical_date,
                    reminder.task_id,
                    reminder.reminder_time,
                ));
                if repeat_interval > 0 {
                    let key = (
                        reminder.logical_date,
                        reminder.task_id,
                        reminder.reminder_time,
                    );
                    lock_repeats(repeat_next).insert(
                        key,
                        now + chrono::Duration::minutes(i64::from(repeat_interval)),
                    );
                }
            }
            Err(error) => eprintln!("[scheduler] {error}"),
        }
    }
    for (key, reminder) in &repeat_due {
        match deliver(
            shared,
            hwnd,
            reminder.task_id,
            &reminder.title,
            reminder.reminder_time,
            reminder.logical_date,
            repeat_next.clone(),
        ) {
            Ok(()) => {
                if repeat_interval > 0 {
                    lock_repeats(repeat_next).insert(
                        *key,
                        now + chrono::Duration::minutes(i64::from(repeat_interval)),
                    );
                } else {
                    lock_repeats(repeat_next).remove(key);
                }
            }
            Err(error) => {
                eprintln!("[scheduler] {error}");
                lock_repeats(repeat_next).insert(*key, now + chrono::Duration::minutes(1));
            }
        }
    }

    if !suppressed.is_empty() {
        for reminder in &suppressed {
            delivered_memory.insert((
                reminder.logical_date,
                reminder.task_id,
                reminder.reminder_time,
            ));
        }
        let mut store = shared.lock();
        let result = store.mutate(|data| {
            mark_delivered_fired(data, &suppressed, today);
            Ok(())
        });
        match result {
            Ok(()) => shared.bump(),
            Err(error) => eprintln!("[scheduler] could not persist quiet-hours state: {error}"),
        }
    }

    if !delivered.is_empty() {
        let mut store = shared.lock();
        let result = store.mutate(|data| {
            mark_delivered_fired(data, &delivered, today);
            Ok(())
        });
        match result {
            Ok(()) => shared.bump(),
            Err(error) => eprintln!("[scheduler] could not persist tick state: {error}"),
        }
    }

    let yesterday = today.pred_opt().unwrap_or(today);
    delivered_memory.retain(|(date, _, _)| *date >= yesterday);
    lock_repeats(repeat_next).retain(|(date, _, _), _| *date >= yesterday);
    *last_tick = now;
}

fn mark_delivered_fired(data: &mut AppData, delivered: &[engine::DueReminder], today: NaiveDate) {
    for reminder in delivered {
        let still_active = data.task(reminder.task_id).is_some_and(|task| {
            !task.archived
                && task.reminder_time == Some(reminder.reminder_time)
                && !data.is_completed_on(reminder.task_id, reminder.logical_date)
                && !data.is_skipped_on(reminder.task_id, reminder.logical_date)
                && engine::task_view_on_at(data, task, reminder.logical_date, today).is_some()
        });
        if still_active {
            engine::mark_reminders_fired(data, reminder.logical_date, &[reminder.task_id]);
        }
    }
}

fn complete_in_data(
    data: &mut AppData,
    task_id: Uuid,
    logical_date: NaiveDate,
) -> Result<(), String> {
    let task = data
        .task(task_id)
        .cloned()
        .ok_or_else(|| "task not found".to_string())?;
    let today = engine::logical_date(Local::now(), data.settings.day_start_hour);

    match task.recurrence {
        RecurrenceRule::Once { .. } => {
            // Early reminders (remind_before across midnight) belong to the
            // upcoming logical day; stale toasts complete the current day.
            let target = if logical_date >= today {
                logical_date
            } else {
                today
            };
            if engine::task_view_on_at(data, &task, target, today).is_none() {
                return Err("task is not visible today".to_string());
            }
            engine::set_one_off_completed(data, task_id, target, true);
        }
        _ => {
            // An early reminder for tomorrow completes tomorrow's occurrence.
            // A stale or snoozed toast clicked after midnight completes today's
            // occurrence when it exists; otherwise fall back to the toast date.
            let target = if logical_date > today {
                logical_date
            } else if engine::task_view_on_at(data, &task, today, today).is_some() {
                today
            } else {
                logical_date
            };
            if engine::task_view_on_at(data, &task, target, today).is_none() {
                return Err("task is not scheduled on this date".to_string());
            }
            engine::set_recurring_completed(data, task_id, target, true);
        }
    }
    Ok(())
}

/// Marks the occurrence behind a toast as completed.
fn complete_from_toast(shared: &SharedStore, task_id: Uuid, logical_date: NaiveDate) {
    let result = {
        let mut store = shared.lock();
        store.mutate(|data| complete_in_data(data, task_id, logical_date))
    };
    match result {
        Ok(()) => shared.bump(),
        Err(error) => eprintln!("[notifications] could not complete task: {error}"),
    }
}

fn snooze_payload(
    data: &AppData,
    task_id: Uuid,
    logical_date: NaiveDate,
) -> Option<(String, NaiveTime, Language)> {
    if !data.settings.notifications_enabled {
        return None;
    }
    let today = engine::logical_date(Local::now(), data.settings.day_start_hour);
    data.task(task_id).and_then(|task| {
        if task.archived {
            return None;
        }
        let view = engine::task_view_on_at(data, task, logical_date, today)?;
        if view.completed {
            return None;
        }
        Some((
            task.title.clone(),
            task.reminder_time?,
            data.settings.language,
        ))
    })
}

fn snooze_generations() -> &'static Mutex<HashMap<(Uuid, NaiveDate), u64>> {
    static GENERATIONS: OnceLock<Mutex<HashMap<(Uuid, NaiveDate), u64>>> = OnceLock::new();
    GENERATIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn next_snooze_generation(key: (Uuid, NaiveDate)) -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let generation = NEXT.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut generations) = snooze_generations().lock() {
        generations.insert(key, generation);
    }
    generation
}

fn snooze_is_current(key: (Uuid, NaiveDate), generation: u64) -> bool {
    snooze_generations()
        .lock()
        .ok()
        .and_then(|generations| generations.get(&key).copied())
        == Some(generation)
}

fn finish_snooze_generation(key: (Uuid, NaiveDate), generation: u64) {
    if let Ok(mut generations) = snooze_generations().lock()
        && generations.get(&key).copied() == Some(generation)
    {
        generations.remove(&key);
    }
}

fn schedule_snooze(
    shared: SharedStore,
    hwnd: isize,
    task_id: Uuid,
    logical_date: NaiveDate,
    repeat_next: RepeatMap,
) {
    let initial_payload = {
        let store = shared.lock();
        snooze_payload(&store.data, task_id, logical_date)
    };
    let Some((_, reminder_time, _)) = initial_payload else {
        return;
    };
    let repeat_key = (logical_date, task_id, reminder_time);
    lock_repeats(&repeat_next).remove(&repeat_key);
    let key = (task_id, logical_date);
    let generation = next_snooze_generation(key);
    std::thread::spawn(move || {
        std::thread::sleep(StdDuration::from_secs(SNOOZE_SECS));
        loop {
            if !snooze_is_current(key, generation) {
                return;
            }
            let now = Local::now();
            let (payload, quiet_wait) = {
                let store = shared.lock();
                let payload = snooze_payload(&store.data, task_id, logical_date)
                    .filter(|(_, time, _)| *time == reminder_time);
                let quiet_wait = if payload.is_some() && is_quiet_time(&store.data.settings, now) {
                    store
                        .data
                        .settings
                        .quiet_end_after(now.naive_local())
                        .and_then(|end| end.signed_duration_since(now.naive_local()).to_std().ok())
                } else {
                    None
                };
                (payload, quiet_wait)
            };
            let Some((title, reminder_time, _language)) = payload else {
                finish_snooze_generation(key, generation);
                return;
            };
            if let Some(wait) = quiet_wait {
                std::thread::sleep(if wait.is_zero() {
                    StdDuration::from_millis(50)
                } else {
                    wait
                });
                continue;
            }
            if !snooze_is_current(key, generation) {
                return;
            }
            finish_snooze_generation(key, generation);
            if let Err(error) = send_reminder(
                &shared,
                hwnd,
                task_id,
                &title,
                reminder_time,
                logical_date,
                repeat_next.clone(),
            ) {
                eprintln!("[notifications] snoozed reminder failed: {error}");
            } else {
                let repeat_interval = {
                    let store = shared.lock();
                    store.data.settings.reminder_repeat_minutes
                };
                if repeat_interval > 0 {
                    lock_repeats(&repeat_next).insert(
                        (logical_date, task_id, reminder_time),
                        Local::now() + chrono::Duration::minutes(i64::from(repeat_interval)),
                    );
                }
            }
            return;
        }
    });
}

#[cfg(windows)]
pub fn send_reminder(
    shared: &SharedStore,
    hwnd: isize,
    task_id: Uuid,
    title: &str,
    reminder_time: NaiveTime,
    logical_date: NaiveDate,
    repeat_next: RepeatMap,
) -> Result<(), String> {
    use tauri_winrt_notification::{Duration as ToastDuration, Sound, Toast};

    let (language, time_format, sound) = {
        let store = shared.lock();
        (
            store.data.settings.language,
            store.data.settings.time_format,
            store.data.settings.notification_sound,
        )
    };
    let body = format!(
        "{} · {}",
        format_time_with(
            reminder_time,
            time_format,
            crate::i18n::Lang::from(language)
        ),
        title
    );
    let (done, snooze) = action_labels(language);
    let store_for_action = shared.clone();

    Toast::new(APP_ID)
        .title(header(language))
        .text1(&body)
        .duration(ToastDuration::Long)
        .sound(if sound { Some(Sound::Default) } else { None })
        .add_button(done, "done")
        .add_button(snooze, "snooze")
        .on_activated(move |action| {
            match action.as_deref() {
                Some("done") => complete_from_toast(&store_for_action, task_id, logical_date),
                Some("snooze") => schedule_snooze(
                    store_for_action.clone(),
                    hwnd,
                    task_id,
                    logical_date,
                    repeat_next.clone(),
                ),
                _ => {
                    if hwnd != 0 {
                        crate::win32::focus_visible_hwnd(hwnd);
                    }
                }
            }
            Ok(())
        })
        .show()
        .map_err(|error| format!("toast delivery failed: {error}"))
}

#[cfg(not(windows))]
pub fn send_reminder(
    _shared: &SharedStore,
    _hwnd: isize,
    _task_id: Uuid,
    _title: &str,
    _reminder_time: NaiveTime,
    _logical_date: NaiveDate,
    _repeat_next: RepeatMap,
) -> Result<(), String> {
    Err("notifications are only supported on Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::engine::logical_date;
    use crate::domain::models::Task;
    use crate::storage::{self, StoragePaths};
    use crate::store::Store;

    #[test]
    fn delivered_reminders_mark_only_still_active_tasks() {
        let today = logical_date(Local::now(), 0);
        let time = NaiveTime::from_hms_opt(9, 0, 0).expect("time");
        let active = Task::new("Active", RecurrenceRule::Daily, today, Some(time), 0);
        let active_id = active.id;
        let completed = Task::new("Done", RecurrenceRule::Daily, today, Some(time), 1);
        let completed_id = completed.id;
        let archived = {
            let mut task = Task::new("Archived", RecurrenceRule::Daily, today, Some(time), 2);
            task.archived = true;
            task
        };
        let archived_id = archived.id;
        let undated = Task::new(
            "Undated once",
            RecurrenceRule::Once { date: None },
            today - chrono::Duration::days(2),
            Some(time),
            3,
        );
        let undated_id = undated.id;
        let mut data = AppData::default();
        data.tasks.extend([active, completed, archived, undated]);
        engine::set_recurring_completed(&mut data, completed_id, today, true);
        let due = vec![
            engine::DueReminder {
                task_id: active_id,
                title: "Active".into(),
                reminder_time: time,
                logical_date: today,
            },
            engine::DueReminder {
                task_id: completed_id,
                title: "Done".into(),
                reminder_time: time,
                logical_date: today,
            },
            engine::DueReminder {
                task_id: archived_id,
                title: "Archived".into(),
                reminder_time: time,
                logical_date: today,
            },
            engine::DueReminder {
                task_id: Uuid::new_v4(),
                title: "Missing".into(),
                reminder_time: time,
                logical_date: today,
            },
            engine::DueReminder {
                task_id: undated_id,
                title: "Undated once".into(),
                reminder_time: time,
                logical_date: today,
            },
        ];
        mark_delivered_fired(&mut data, &due, today);
        let fired: Vec<Uuid> = data
            .fired_reminders
            .get(&today)
            .cloned()
            .unwrap_or_default();
        assert!(fired.contains(&active_id));
        assert!(fired.contains(&undated_id));
        assert!(!fired.contains(&completed_id));
        assert!(!fired.contains(&archived_id));
        assert_eq!(fired.len(), 2);
    }

    #[test]
    fn completing_from_toast_marks_occurrence_done() {
        let today = logical_date(Local::now(), 0);
        let task = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        let id = task.id;
        let mut data = AppData::default();
        data.tasks.push(task);

        complete_in_data(&mut data, id, today).expect("complete");
        assert!(data.is_completed_on(id, today));

        let once = Task::new(
            "Once",
            RecurrenceRule::Once { date: Some(today) },
            today,
            None,
            1,
        );
        let once_id = once.id;
        data.tasks.push(once);
        complete_in_data(&mut data, once_id, today).expect("complete once");
        assert!(data.one_off_completions.contains_key(&once_id));
    }

    #[test]
    fn snooze_payload_skips_completed_or_disabled_tasks() {
        let today = logical_date(Local::now(), 0);
        let mut task = Task::new(
            "Timed",
            RecurrenceRule::Daily,
            today,
            Some(NaiveTime::from_hms_opt(9, 30, 0).expect("time")),
            0,
        );
        let id = task.id;
        let mut data = AppData::default();
        data.tasks.push(task.clone());

        assert!(snooze_payload(&data, id, today).is_some());
        engine::set_recurring_completed(&mut data, id, today, true);
        assert!(snooze_payload(&data, id, today).is_none());

        engine::set_recurring_completed(&mut data, id, today, false);
        data.settings.notifications_enabled = false;
        assert!(snooze_payload(&data, id, today).is_none());

        data.settings.notifications_enabled = true;
        task.reminder_time = None;
        data.tasks[0] = task;
        assert!(snooze_payload(&data, id, today).is_none());
    }

    fn shared_store(data: AppData) -> (tempfile::TempDir, SharedStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let paths = StoragePaths::in_dir(dir.path().join("data"));
        let store = Store {
            data,
            paths,
            read_only: false,
            warnings: Vec::new(),
            today: logical_date(Local::now(), 0),
        };
        (dir, SharedStore::new(store))
    }

    #[test]
    fn early_reminder_done_completes_upcoming_occurrence() {
        let today = logical_date(Local::now(), 0);
        let tomorrow = today.succ_opt().expect("tomorrow");
        let mut data = AppData::default();
        let daily = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        let daily_id = daily.id;
        let once = Task::new(
            "Tomorrow once",
            RecurrenceRule::Once {
                date: Some(tomorrow),
            },
            tomorrow,
            None,
            1,
        );
        let once_id = once.id;
        data.tasks.extend([daily, once]);

        complete_in_data(&mut data, daily_id, tomorrow).expect("early daily");
        assert!(data.is_completed_on(daily_id, tomorrow));
        assert!(!data.is_completed_on(daily_id, today));

        complete_in_data(&mut data, once_id, tomorrow).expect("early once");
        assert_eq!(
            data.one_off_completions
                .get(&once_id)
                .expect("completed once")
                .logical_date,
            tomorrow
        );
    }

    #[test]
    fn quiet_hours_cover_wrapping_and_same_day_windows() {
        let mut settings = Settings::default();
        let now = |hour: u32| {
            use chrono::TimeZone;
            Local
                .with_ymd_and_hms(2026, 12, 15, hour, 0, 0)
                .single()
                .expect("local time")
        };
        assert!(!is_quiet_time(&settings, now(23)));
        settings.quiet_hours_enabled = true;
        settings.quiet_hours_start = 22;
        settings.quiet_hours_end = 8;
        for hour in [22, 23, 0, 7] {
            assert!(is_quiet_time(&settings, now(hour)), "hour {hour}");
        }
        for hour in [8, 12, 21] {
            assert!(!is_quiet_time(&settings, now(hour)), "hour {hour}");
        }
        settings.quiet_hours_start = 13;
        settings.quiet_hours_end = 15;
        assert!(is_quiet_time(&settings, now(13)));
        assert!(is_quiet_time(&settings, now(14)));
        assert!(!is_quiet_time(&settings, now(15)));
        settings.quiet_hours_start = 5;
        settings.quiet_hours_end = 5;
        assert!(!is_quiet_time(&settings, now(5)));

        settings.quiet_hours_start = 22;
        settings.quiet_hours_end = 8;
        let late = chrono::NaiveDate::from_ymd_opt(2026, 12, 15)
            .expect("date")
            .and_hms_opt(23, 30, 0)
            .expect("time");
        assert_eq!(
            settings.quiet_end_after(late),
            chrono::NaiveDate::from_ymd_opt(2026, 12, 16)
                .expect("date")
                .and_hms_opt(8, 0, 0)
        );
        let early = chrono::NaiveDate::from_ymd_opt(2026, 12, 15)
            .expect("date")
            .and_hms_opt(7, 0, 0)
            .expect("time");
        assert_eq!(
            settings.quiet_end_after(early),
            chrono::NaiveDate::from_ymd_opt(2026, 12, 15)
                .expect("date")
                .and_hms_opt(8, 0, 0)
        );
    }

    #[test]
    fn notification_texts_match_language() {
        assert_eq!(header(Language::En), "Reminder");
        assert_eq!(header(Language::Ru), "Напоминание");
        assert_eq!(action_labels(Language::En), ("Done", "Snooze 10 min"));
        assert_eq!(action_labels(Language::Ru), ("Готово", "Отложить 10 мин"));
    }

    #[test]
    fn complete_in_data_handles_errors_and_one_off_edge_cases() {
        let today = logical_date(Local::now(), 0);
        let yesterday = today.pred_opt().expect("yesterday");
        let tomorrow = today.succ_opt().expect("tomorrow");
        let mut data = AppData::default();
        let daily = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        let daily_id = daily.id;
        let fresh_once = Task::new(
            "Today once",
            RecurrenceRule::Once { date: Some(today) },
            today,
            None,
            1,
        );
        let fresh_once_id = fresh_once.id;
        let stale_once = Task::new(
            "Stale once",
            RecurrenceRule::Once {
                date: Some(yesterday),
            },
            yesterday,
            None,
            2,
        );
        let stale_id = stale_once.id;
        let future_once = Task::new(
            "Future once",
            RecurrenceRule::Once {
                date: Some(tomorrow),
            },
            tomorrow,
            None,
            3,
        );
        let future_id = future_once.id;
        let unscheduled_once = Task::new(
            "Unscheduled once",
            RecurrenceRule::Once { date: None },
            tomorrow,
            None,
            4,
        );
        let unscheduled_id = unscheduled_once.id;
        data.tasks
            .extend([daily, fresh_once, stale_once, future_once, unscheduled_once]);

        assert_eq!(
            complete_in_data(&mut data, Uuid::new_v4(), today).expect_err("missing"),
            "task not found"
        );
        // A stale toast for a repeating task completes today's occurrence.
        complete_in_data(&mut data, daily_id, yesterday).expect("complete stale daily");
        assert!(data.is_completed_on(daily_id, today));
        let archived_daily = Task::new("Future daily", RecurrenceRule::Daily, tomorrow, None, 10);
        let future_daily_id = archived_daily.id;
        data.tasks.push(archived_daily);
        assert_eq!(
            complete_in_data(&mut data, future_daily_id, yesterday).expect_err("not scheduled"),
            "task is not scheduled on this date"
        );
        complete_in_data(&mut data, future_id, tomorrow).expect("early future once");
        assert_eq!(
            data.one_off_completions
                .get(&future_id)
                .expect("future completion")
                .logical_date,
            tomorrow
        );
        assert_eq!(
            complete_in_data(&mut data, unscheduled_id, today).expect_err("unscheduled once"),
            "task is not visible today"
        );

        complete_in_data(&mut data, daily_id, today).expect("complete daily");
        assert!(data.is_completed_on(daily_id, today));

        complete_in_data(&mut data, fresh_once_id, today).expect("complete fresh once");
        assert_eq!(
            data.one_off_completions
                .get(&fresh_once_id)
                .expect("fresh completion")
                .logical_date,
            today
        );

        // A stale toast completes a one-off on the current logical day.
        complete_in_data(&mut data, stale_id, yesterday).expect("complete stale once");
        assert_eq!(
            data.one_off_completions
                .get(&stale_id)
                .expect("stale completion")
                .logical_date,
            today
        );
        // Repeating the stale click is harmless.
        complete_in_data(&mut data, stale_id, yesterday).expect("repeat stale once");
    }

    #[test]
    fn snooze_payload_covers_archived_missing_and_payload_fields() {
        let today = logical_date(Local::now(), 0);
        let time = NaiveTime::from_hms_opt(9, 30, 0).expect("time");
        let task = Task::new("Timed", RecurrenceRule::Daily, today, Some(time), 0);
        let id = task.id;
        let archived = {
            let mut task = Task::new("Archived", RecurrenceRule::Daily, today, Some(time), 1);
            task.archived = true;
            task
        };
        let archived_id = archived.id;
        let mut data = AppData::default();
        data.tasks.extend([task, archived]);
        data.settings.language = Language::Ru;

        assert_eq!(
            snooze_payload(&data, id, today),
            Some(("Timed".to_string(), time, Language::Ru))
        );
        assert!(snooze_payload(&data, Uuid::new_v4(), today).is_none());
        assert!(snooze_payload(&data, archived_id, today).is_none());
        let yesterday = today.pred_opt().expect("yesterday");
        assert!(snooze_payload(&data, id, yesterday).is_none());
    }

    #[test]
    fn complete_from_toast_persists_and_bumps_only_on_success() {
        let today = logical_date(Local::now(), 0);
        let task = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        let id = task.id;
        let mut data = AppData::default();
        data.tasks.push(task);
        let (_dir, shared) = shared_store(data);
        let paths = shared.lock().paths.clone();
        assert_eq!(shared.revision(), 0);
        assert!(!paths.data_file().exists());

        complete_from_toast(&shared, id, today);
        assert_eq!(shared.revision(), 1);
        assert!(shared.lock().data.is_completed_on(id, today));
        assert!(paths.data_file().exists());
        let saved = storage::load(&paths);
        assert!(saved.data.is_completed_on(id, today));

        complete_from_toast(&shared, Uuid::new_v4(), today);
        assert_eq!(shared.revision(), 1);
        assert!(shared.lock().data.is_completed_on(id, today));
    }

    #[test]
    fn reminder_lookback_clamps_between_bounds() {
        assert_eq!(reminder_lookback(0), chrono::Duration::minutes(15));
        assert_eq!(reminder_lookback(15 * 60), chrono::Duration::minutes(15));
        assert_eq!(reminder_lookback(2 * 60 * 60), chrono::Duration::hours(2));
        assert_eq!(reminder_lookback(12 * 60 * 60), chrono::Duration::hours(12));
        assert_eq!(
            reminder_lookback(12 * 60 * 60 + 1),
            chrono::Duration::hours(12)
        );
        assert_eq!(reminder_lookback(24 * 60 * 60), chrono::Duration::hours(12));
    }

    fn local_today_at(hour: u32, minute: u32) -> DateTime<Local> {
        let date = Local::now().date_naive();
        date.and_hms_opt(hour, minute, 0)
            .expect("local time")
            .and_local_timezone(Local)
            .single()
            .expect("unambiguous local time")
    }

    #[test]
    fn tick_delivers_once_repeats_and_stops_after_completion() {
        let now = local_today_at(10, 0);
        let today = logical_date(now, 0);
        let reminder_time = NaiveTime::from_hms_opt(10, 0, 0).expect("time");
        let task = Task::new(
            "Reminder",
            RecurrenceRule::Daily,
            today,
            Some(reminder_time),
            0,
        );
        let task_id = task.id;
        let mut data = AppData::default();
        data.settings.reminder_repeat_minutes = 5;
        data.tasks.push(task);
        let (_dir, shared) = shared_store(data);
        let repeat_next: RepeatMap = Arc::new(Mutex::new(HashMap::new()));
        let mut delivered_memory = HashSet::new();
        let mut last_tick = now - chrono::Duration::seconds(20);
        let mut calls: Vec<(Uuid, NaiveDate, NaiveTime)> = Vec::new();

        tick_at(
            now,
            &shared,
            0,
            &mut delivered_memory,
            &repeat_next,
            &mut last_tick,
            |_, _, task_id, _, time, date, _| {
                calls.push((task_id, date, time));
                Ok(())
            },
        );
        assert_eq!(calls, vec![(task_id, today, reminder_time)]);
        assert!(delivered_memory.contains(&(today, task_id, reminder_time)));
        assert!(
            shared
                .lock()
                .data
                .fired_reminders
                .get(&today)
                .is_some_and(|fired| fired.contains(&task_id))
        );
        let key = (today, task_id, reminder_time);
        assert!(lock_repeats(&repeat_next).contains_key(&key));

        calls.clear();
        tick_at(
            now + chrono::Duration::minutes(1),
            &shared,
            0,
            &mut delivered_memory,
            &repeat_next,
            &mut last_tick,
            |_, _, task_id, _, time, date, _| {
                calls.push((task_id, date, time));
                Ok(())
            },
        );
        assert!(calls.is_empty(), "repeat waits for its interval");

        calls.clear();
        tick_at(
            now + chrono::Duration::minutes(6),
            &shared,
            0,
            &mut delivered_memory,
            &repeat_next,
            &mut last_tick,
            |_, _, task_id, _, time, date, _| {
                calls.push((task_id, date, time));
                Ok(())
            },
        );
        assert_eq!(calls, vec![(task_id, today, reminder_time)]);
        assert!(lock_repeats(&repeat_next).contains_key(&key));

        {
            let mut store = shared.lock();
            store
                .mutate(|data| {
                    engine::set_recurring_completed(data, task_id, today, true);
                    Ok(())
                })
                .expect("complete task");
        }
        calls.clear();
        tick_at(
            now + chrono::Duration::minutes(12),
            &shared,
            0,
            &mut delivered_memory,
            &repeat_next,
            &mut last_tick,
            |_, _, task_id, _, time, date, _| {
                calls.push((task_id, date, time));
                Ok(())
            },
        );
        assert!(calls.is_empty());
        assert!(!lock_repeats(&repeat_next).contains_key(&key));
    }

    #[test]
    fn tick_suppresses_due_reminders_during_quiet_hours() {
        let now = local_today_at(10, 0);
        let today = logical_date(now, 0);
        let reminder_time = NaiveTime::from_hms_opt(10, 0, 0).expect("time");
        let task = Task::new(
            "Quiet",
            RecurrenceRule::Daily,
            today,
            Some(reminder_time),
            0,
        );
        let task_id = task.id;
        let mut data = AppData::default();
        data.settings.quiet_hours_enabled = true;
        data.settings.quiet_hours_start = 9;
        data.settings.quiet_hours_end = 11;
        data.tasks.push(task);
        let (_dir, shared) = shared_store(data);
        let repeat_next: RepeatMap = Arc::new(Mutex::new(HashMap::new()));
        let mut delivered_memory = HashSet::new();
        let mut last_tick = now - chrono::Duration::seconds(20);
        let mut calls = 0;

        tick_at(
            now,
            &shared,
            0,
            &mut delivered_memory,
            &repeat_next,
            &mut last_tick,
            |_, _, _, _, _, _, _| {
                calls += 1;
                Ok(())
            },
        );
        assert_eq!(calls, 0);
        assert!(delivered_memory.contains(&(today, task_id, reminder_time)));
        assert!(
            shared
                .lock()
                .data
                .fired_reminders
                .get(&today)
                .is_some_and(|fired| fired.contains(&task_id))
        );
        assert!(lock_repeats(&repeat_next).is_empty());
    }

    #[test]
    fn tick_clears_pending_repeats_when_notifications_are_disabled() {
        let now = local_today_at(10, 0);
        let today = logical_date(now, 0);
        let reminder_time = NaiveTime::from_hms_opt(10, 0, 0).expect("time");
        let task = Task::new(
            "Disabled",
            RecurrenceRule::Daily,
            today,
            Some(reminder_time),
            0,
        );
        let task_id = task.id;
        let mut data = AppData::default();
        data.settings.notifications_enabled = false;
        data.tasks.push(task);
        let (_dir, shared) = shared_store(data);
        let repeat_next: RepeatMap = Arc::new(Mutex::new(HashMap::new()));
        lock_repeats(&repeat_next).insert(
            (today, task_id, reminder_time),
            now - chrono::Duration::minutes(1),
        );
        let mut delivered_memory = HashSet::new();
        let mut last_tick = now - chrono::Duration::seconds(20);
        let mut calls = 0;

        tick_at(
            now,
            &shared,
            0,
            &mut delivered_memory,
            &repeat_next,
            &mut last_tick,
            |_, _, _, _, _, _, _| {
                calls += 1;
                Ok(())
            },
        );
        assert_eq!(calls, 0);
        assert!(lock_repeats(&repeat_next).is_empty());
    }

    #[test]
    fn collect_due_reminders_gates_and_filters_delivered() {
        use chrono::Timelike;

        let now = Local::now();
        let today = logical_date(now, 0);
        let reminder_time = NaiveTime::from_hms_opt(now.hour(), now.minute(), 0).expect("time");
        let first = Task::new(
            "First",
            RecurrenceRule::Daily,
            today,
            Some(reminder_time),
            0,
        );
        let first_id = first.id;
        let second = Task::new(
            "Second",
            RecurrenceRule::Daily,
            today,
            Some(reminder_time),
            1,
        );
        let second_id = second.id;
        let mut data = AppData::default();
        data.tasks.extend([first, second]);

        let lookback = reminder_lookback(20 * 60);
        let empty = std::collections::HashSet::new();
        let due = collect_due_reminders(&data, now, lookback, &empty);
        assert_eq!(due.len(), 2);
        assert!(due.iter().any(|reminder| reminder.task_id == first_id));
        assert!(due.iter().any(|reminder| reminder.task_id == second_id));

        let mut delivered = std::collections::HashSet::new();
        delivered.insert((today, first_id, reminder_time));
        let due = collect_due_reminders(&data, now, lookback, &delivered);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].task_id, second_id);

        data.settings.notifications_enabled = false;
        let due = collect_due_reminders(&data, now, lookback, &empty);
        assert!(due.is_empty());
    }
}
