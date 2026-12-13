//! Background scheduler: one lightweight 20-second tick handles day rollover and reminders.
//!
//! No timers are ever created in the frontend; this is the only polling loop in the app.

use crate::domain::engine::{self, DueReminder};
use crate::{notifications, AppState};
use chrono::{DateTime, Local, NaiveDate, NaiveTime};
use std::collections::HashSet;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::time::MissedTickBehavior;
use uuid::Uuid;

const TICK: Duration = Duration::from_secs(20);

type DeliveryKey = (NaiveDate, Uuid, NaiveTime);

/// Spawns the single scheduler task.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(TICK);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        // Session-local dedup: if persisting fired_reminders fails, we still must not
        // re-toast the same reminder every 20 seconds.
        let mut delivered_memory: HashSet<DeliveryKey> = HashSet::new();
        let mut last_tick = Local::now();
        loop {
            ticker.tick().await;
            if let Err(error) = tick(&app, &mut delivered_memory, &mut last_tick) {
                eprintln!("[scheduler] {error}");
            }
        }
    });
}

fn tick(
    app: &AppHandle,
    delivered_memory: &mut HashSet<DeliveryKey>,
    last_tick: &mut DateTime<Local>,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let now = Local::now();
    let elapsed = (now - *last_tick).num_seconds().max(0) as u64;
    let lookback = chrono::Duration::seconds(elapsed.clamp(15 * 60, 12 * 60 * 60) as i64);

    let (day_changed, today, due, language) = {
        let data = state.lock_data();
        let today = engine::logical_date(now, data.settings.day_start_hour);
        let day_changed = {
            let last = state
                .last_logical_date
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            *last != today
        };
        let due: Vec<DueReminder> = if data.settings.notifications_enabled {
            engine::due_reminders_with_lookback(&data, now, data.settings.day_start_hour, lookback)
                .into_iter()
                .filter(|reminder| {
                    !delivered_memory.contains(&(
                        reminder.logical_date,
                        reminder.task_id,
                        reminder.reminder_time,
                    ))
                })
                .collect()
        } else {
            Vec::new()
        };
        (day_changed, today, due, data.settings.language)
    };

    // Deliver first; only successful deliveries are recorded as fired. If persistence
    // fails, the in-memory set still prevents a 20-second retry storm this session.
    let mut delivered: Vec<DueReminder> = Vec::new();
    for reminder in &due {
        match notifications::send_reminder(
            app,
            reminder.task_id,
            &reminder.title,
            reminder.reminder_time,
            reminder.logical_date,
            language,
        ) {
            Ok(()) => {
                delivered.push(reminder.clone());
                delivered_memory.insert((
                    reminder.logical_date,
                    reminder.task_id,
                    reminder.reminder_time,
                ));
            }
            Err(error) => eprintln!("[scheduler] {error}"),
        }
    }

    let needs_write = day_changed || !delivered.is_empty();
    let persisted = if needs_write {
        match state.mutate(|data| {
            if day_changed {
                engine::prune_history(data, today);
            }
            for reminder in &delivered {
                engine::mark_reminders_fired(data, reminder.logical_date, &[reminder.task_id]);
            }
            Ok(())
        }) {
            Ok(()) => true,
            Err(error) => {
                eprintln!("[scheduler] could not persist tick state: {error}");
                false
            }
        }
    } else {
        true
    };

    if let Some(yesterday) = today.pred_opt() {
        delivered_memory.retain(|(date, _, _)| *date >= yesterday);
    }

    // Keep the rollover pending until its prune/fired state is actually durable.
    if day_changed && persisted {
        let mut last = state
            .last_logical_date
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *last = today;
        drop(last);
        let _ = app.emit("day-changed", today.to_string());
    }

    if (day_changed && persisted) || !delivered.is_empty() {
        let _ = app.emit("state-updated", ());
    }

    *last_tick = now;
    Ok(())
}
