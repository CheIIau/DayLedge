//! Native Windows 11 toast notifications with AUMID identity and click-to-focus.

use crate::domain::engine;
use crate::domain::models::{Language, RecurrenceRule};
use crate::win_aumid::APP_ID;
use crate::AppState;
use chrono::{Local, NaiveDate, NaiveTime};
use tauri::{AppHandle, Emitter, Manager};
use tauri_winrt_notification::{Duration as ToastDuration, Toast};
use uuid::Uuid;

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

/// Marks the occurrence behind a toast as completed.
fn complete_from_toast(app: &AppHandle, task_id: Uuid, logical_date: NaiveDate) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let result = state.mutate(|data| {
        let task = data
            .task(task_id)
            .cloned()
            .ok_or_else(|| "task not found".to_string())?;
        let today = engine::logical_date(Local::now(), data.settings.day_start_hour);

        match task.recurrence {
            RecurrenceRule::Once { .. } => {
                // A stale toast may be clicked after midnight; completing it on the
                // current logical day is the useful interpretation for one-offs.
                if engine::task_view_on_at(data, &task, today, today).is_none() {
                    return Err("task is not visible today".to_string());
                }
                engine::set_one_off_completed(data, task_id, today, true);
            }
            _ => {
                if engine::task_view_on_at(data, &task, logical_date, today).is_none() {
                    return Err("task is not scheduled on this date".to_string());
                }
                engine::set_recurring_completed(data, task_id, logical_date, true);
            }
        }
        Ok(())
    });

    if let Err(error) = result {
        eprintln!("[notifications] could not complete task: {error}");
        return;
    }
    let _ = app.emit("state-updated", ());
}

fn schedule_snooze(app: AppHandle, task_id: Uuid, logical_date: NaiveDate) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(10 * 60)).await;
        let payload = {
            let Some(state) = app.try_state::<AppState>() else {
                return;
            };
            let data = state.lock_data();
            if !data.settings.notifications_enabled {
                None
            } else {
                let today = engine::logical_date(Local::now(), data.settings.day_start_hour);
                data.task(task_id).and_then(|task| {
                    if task.archived {
                        return None;
                    }
                    let view = engine::task_view_on_at(&data, task, logical_date, today)?;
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
        };
        let Some((title, reminder_time, language)) = payload else {
            return;
        };
        if let Err(error) =
            send_reminder(&app, task_id, &title, reminder_time, logical_date, language)
        {
            eprintln!("[notifications] snoozed reminder failed: {error}");
        }
    });
}

/// Delivers a reminder toast for a task.
pub fn send_reminder(
    app: &AppHandle,
    task_id: Uuid,
    title: &str,
    reminder_time: NaiveTime,
    logical_date: NaiveDate,
    language: Language,
) -> Result<(), String> {
    let body = format!("{} · {}", reminder_time.format("%H:%M"), title);
    let (done, snooze) = action_labels(language);
    let app_for_action = app.clone();

    Toast::new(APP_ID)
        .title(header(language))
        .text1(&body)
        .duration(ToastDuration::Long)
        .add_button(done, "done")
        .add_button(snooze, "snooze")
        .on_activated(move |action| {
            match action.as_deref() {
                Some("done") => complete_from_toast(&app_for_action, task_id, logical_date),
                Some("snooze") => schedule_snooze(app_for_action.clone(), task_id, logical_date),
                _ => crate::win_dwm::focus_window(&app_for_action),
            }
            Ok(())
        })
        .show()
        .map_err(|error| format!("toast delivery failed: {error}"))
}
