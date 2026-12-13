//! Recurrence / logical-day engine: the single source of truth for what is due when.
//!
//! The frontend must never re-implement these rules; it only renders DTOs from here.

use crate::domain::models::{
    AppData, DayView, MonthView, Priority, RecurrenceRule, Task, TaskView,
};
use chrono::{
    DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc,
};
use uuid::Uuid;
/// Returns the logical date for `now` honoring the configurable day rollover hour.
///
/// With `day_start_hour = 4`, `03:59` still belongs to the previous logical day.
pub fn logical_date(now: DateTime<Local>, day_start_hour: u8) -> NaiveDate {
    if now.hour() < u32::from(day_start_hour) {
        now.date_naive() - Duration::days(1)
    } else {
        now.date_naive()
    }
}

/// Number of days in a month, leap years included.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|first| first.pred_opt())
        .map(|last| last.day())
        .unwrap_or(28)
}

/// `day` clamped to the real length of the given month.
pub fn clamp_day(year: i32, month: u32, day: u32) -> u32 {
    day.clamp(1, 31).min(days_in_month(year, month))
}

/// Matches the recurrence exactly on `date` (used for calendar dots).
pub fn scheduled_on(rule: &RecurrenceRule, start_date: NaiveDate, date: NaiveDate) -> bool {
    match rule {
        RecurrenceRule::Once { date: due } => due.is_some_and(|due| due == date),
        RecurrenceRule::Daily => date >= start_date,
        RecurrenceRule::Weekly { weekdays } => {
            date >= start_date && weekdays.contains(&(date.weekday().number_from_monday() as u8))
        }
        RecurrenceRule::Monthly { day } => {
            date >= start_date && date.day() == clamp_day(date.year(), date.month(), *day)
        }
        RecurrenceRule::Yearly { month, day } => {
            date >= start_date
                && date.month() == *month
                && date.day() == clamp_day(date.year(), *month, *day)
        }
        RecurrenceRule::EveryNDays { days } => {
            let interval = i64::from((*days).max(1));
            date >= start_date && (date - start_date).num_days() % interval == 0
        }
    }
}

/// Whether a task may appear on `date` (one-off tasks stay visible after their due date).
pub fn appears_on(rule: &RecurrenceRule, start_date: NaiveDate, date: NaiveDate) -> bool {
    match rule {
        // A dated one-off appears on its due date even if the task was created later;
        // it then carries over as overdue. Undated one-offs start at their creation date.
        RecurrenceRule::Once { date: Some(due) } => date >= *due,
        RecurrenceRule::Once { date: None } => date >= start_date,
        other => scheduled_on(other, start_date, date),
    }
}

/// Builds the view model for one task on one logical date using that date as "today".
pub fn task_view_on(data: &AppData, task: &Task, date: NaiveDate) -> Option<TaskView> {
    task_view_on_at(data, task, date, date)
}

/// Builds the view model for one task on `date`, using the current logical day for overdue state.
pub fn task_view_on_at(
    data: &AppData,
    task: &Task,
    date: NaiveDate,
    logical_today: NaiveDate,
) -> Option<TaskView> {
    if task.archived {
        return None;
    }

    match &task.recurrence {
        RecurrenceRule::Once { date: due } => {
            // A completed one-off stays visible (checked) until the end of the completion day.
            if let Some(completion) = data.one_off_completions.get(&task.id) {
                return (completion.logical_date == date).then(|| TaskView {
                    task: task.clone(),
                    completed: true,
                    completed_at: Some(completion.completed_at),
                    is_overdue: false,
                });
            }

            let visible = match due {
                // Dated one-offs appear on their due date, and carry over only into Today.
                Some(due) => date == *due || (date == logical_today && *due < logical_today),
                None => date >= task.start_date,
            };
            if !visible {
                return None;
            }
            let is_overdue = due.is_some_and(|due| due < logical_today);
            Some(TaskView {
                task: task.clone(),
                completed: false,
                completed_at: None,
                is_overdue,
            })
        }
        rule => {
            if data.is_skipped_on(task.id, date) {
                return None;
            }
            if !scheduled_on(rule, task.start_date, date) {
                return None;
            }
            let completed_at = data.completion_at(task.id, date);
            Some(TaskView {
                task: task.clone(),
                completed: completed_at.is_some(),
                completed_at,
                is_overdue: false,
            })
        }
    }
}

/// Renders and sorts all tasks for a logical day, using the date as the current day.
pub fn day_view(data: &AppData, date: NaiveDate) -> DayView {
    day_view_at(data, date, date)
}

/// Renders and sorts all tasks for a logical day, with overdue state based on `logical_today`.
pub fn day_view_at(data: &AppData, date: NaiveDate, logical_today: NaiveDate) -> DayView {
    let mut tasks: Vec<TaskView> = data
        .tasks
        .iter()
        .filter_map(|task| task_view_on_at(data, task, date, logical_today))
        .collect();
    sort_views(&mut tasks, date, data.settings.day_start_hour);

    let total_count = tasks.len() as u32;
    let completed_count = tasks.iter().filter(|view| view.completed).count() as u32;

    DayView {
        date,
        tasks,
        completed_count,
        total_count,
    }
}

/// Days of the month that have at least one scheduled occurrence (calendar dots).
pub fn month_view(data: &AppData, year: i32, month: u32) -> MonthView {
    let mut days_with_tasks = Vec::new();
    let last_day = days_in_month(year, month);
    for day in 1..=last_day {
        let Some(date) = NaiveDate::from_ymd_opt(year, month, day) else {
            continue;
        };
        let has_task = data.tasks.iter().any(|task| {
            !task.archived
                && !data.is_skipped_on(task.id, date)
                && scheduled_on(&task.recurrence, task.start_date, date)
        });
        if has_task {
            days_with_tasks.push(date);
        }
    }
    MonthView {
        year,
        month,
        days_with_tasks,
    }
}

/// Marks a recurring task complete/incomplete for a logical day.
pub fn set_recurring_completed(
    data: &mut AppData,
    task_id: Uuid,
    date: NaiveDate,
    completed: bool,
) {
    if data.is_completed_on(task_id, date) == completed {
        return;
    }
    let list = data.completions.entry(date).or_default();
    list.retain(|completion| completion.task_id != task_id);
    if completed {
        list.push(crate::domain::models::Completion {
            task_id,
            completed_at: Utc::now(),
        });
    }
    if list.is_empty() {
        data.completions.remove(&date);
    }
}

/// Marks a recurring occurrence skipped/restored for a logical day.
pub fn set_recurring_skipped(data: &mut AppData, task_id: Uuid, date: NaiveDate, skipped: bool) {
    let list = data.skipped.entry(date).or_default();
    list.retain(|id| *id != task_id);
    if skipped {
        list.push(task_id);
    }
    if list.is_empty() {
        data.skipped.remove(&date);
    }
}

/// Marks a one-off task complete/incomplete on `logical_date`.
pub fn set_one_off_completed(
    data: &mut AppData,
    task_id: Uuid,
    logical_date: NaiveDate,
    completed: bool,
) {
    if data.one_off_completions.contains_key(&task_id) == completed {
        return;
    }
    if completed {
        data.one_off_completions.insert(
            task_id,
            crate::domain::models::OneOffCompletion {
                logical_date,
                completed_at: Utc::now(),
            },
        );
    } else {
        data.one_off_completions.remove(&task_id);
    }
}

/// Wall-clock moment of a reminder for a logical day.
///
/// Reminders earlier than the day start hour belong to the next calendar day.
pub fn reminder_wall_clock(
    logical_date: NaiveDate,
    reminder: NaiveTime,
    day_start_hour: u8,
) -> NaiveDateTime {
    let date = if reminder.hour() < u32::from(day_start_hour) {
        logical_date + Duration::days(1)
    } else {
        logical_date
    };
    date.and_time(reminder)
}

/// A reminder that should be delivered right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueReminder {
    pub task_id: Uuid,
    pub title: String,
    pub reminder_time: NaiveTime,
    pub logical_date: NaiveDate,
}

/// Reminders whose 15-minute delivery window contains `now` and that were not fired yet.
///
/// Also checks the previous logical day so a reminder just before the rollover is not
/// lost when the machine wakes up a few minutes after midnight.
pub fn due_reminders(data: &AppData, now: DateTime<Local>, day_start_hour: u8) -> Vec<DueReminder> {
    due_reminders_with_lookback(data, now, day_start_hour, Duration::minutes(15))
}

/// Like [`due_reminders`], but allows a wider catch-up window after sleep/hibernate.
pub fn due_reminders_with_lookback(
    data: &AppData,
    now: DateTime<Local>,
    day_start_hour: u8,
    lookback: Duration,
) -> Vec<DueReminder> {
    let today = logical_date(now, day_start_hour);
    let now_local = now.naive_local();
    let mut dates = vec![today];
    if let Some(previous) = today.pred_opt() {
        dates.push(previous);
    }

    let mut due = Vec::new();
    for date in dates {
        let fired = data.fired_reminders.get(&date);
        for task in data.tasks.iter().filter(|task| !task.archived) {
            let Some(reminder) = task.reminder_time else {
                continue;
            };
            let Some(view) = task_view_on_at(data, task, date, today) else {
                continue;
            };
            if view.completed {
                continue;
            }
            let due_at = reminder_wall_clock(date, reminder, day_start_hour);
            if now_local < due_at || now_local - due_at > lookback {
                continue;
            }
            if fired.is_some_and(|ids| ids.contains(&task.id)) {
                continue;
            }
            due.push(DueReminder {
                task_id: task.id,
                title: task.title.clone(),
                reminder_time: reminder,
                logical_date: date,
            });
        }
    }
    due
}

/// Records delivered reminders for the logical day.
pub fn mark_reminders_fired(data: &mut AppData, logical_date: NaiveDate, task_ids: &[Uuid]) {
    if task_ids.is_empty() {
        return;
    }
    let list = data.fired_reminders.entry(logical_date).or_default();
    for id in task_ids {
        if !list.contains(id) {
            list.push(*id);
        }
    }
}

/// Drops reminder history older than 7 days and completion/skip history older
/// than one year. One-off completions are kept: they are the only record that
/// hides a completed one-off.
pub fn prune_history(data: &mut AppData, today: NaiveDate) {
    let fired_cutoff = today - Duration::days(7);
    data.fired_reminders.retain(|date, _| *date >= fired_cutoff);

    let history_cutoff = today - Duration::days(365);
    data.completions.retain(|date, _| *date >= history_cutoff);
    data.skipped.retain(|date, _| *date >= history_cutoff);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SortGroup {
    Overdue,
    Timed,
    Plain,
    Done,
}

fn sort_group(view: &TaskView) -> SortGroup {
    if view.completed {
        SortGroup::Done
    } else if view.is_overdue {
        SortGroup::Overdue
    } else if view.task.reminder_time.is_some() {
        SortGroup::Timed
    } else {
        SortGroup::Plain
    }
}

fn due_date(view: &TaskView) -> Option<NaiveDate> {
    match view.task.recurrence {
        RecurrenceRule::Once { date } => date,
        _ => None,
    }
}

/// Sorting rules from SPEC §4.3.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SortKey {
    group: SortGroup,
    priority: u8,
    due: Option<NaiveDate>,
    reminder_at: Option<NaiveDateTime>,
    order: i32,
    completed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    title_lower: String,
}

fn sort_key(view: &TaskView, date: NaiveDate, day_start_hour: u8) -> SortKey {
    let group = sort_group(view);
    let priority = if group != SortGroup::Done && view.task.priority == Priority::Important {
        0
    } else {
        1
    };
    let due = if group == SortGroup::Overdue {
        due_date(view)
    } else {
        None
    };
    let reminder_at = if group == SortGroup::Timed {
        view.task
            .reminder_time
            .map(|reminder| reminder_wall_clock(date, reminder, day_start_hour))
    } else {
        None
    };
    let order = if matches!(group, SortGroup::Overdue | SortGroup::Done) {
        0
    } else {
        view.task.order
    };
    let completed_at = if group == SortGroup::Done {
        view.completed_at
    } else {
        None
    };

    SortKey {
        group,
        priority,
        due,
        reminder_at,
        order,
        completed_at,
        created_at: view.task.created_at,
        title_lower: view.task.title.to_lowercase(),
    }
}

/// Sorts task views according to SPEC §4.3, using the logical date for reminder wall clock.
pub fn sort_views(views: &mut [TaskView], date: NaiveDate, day_start_hour: u8) {
    views.sort_by_cached_key(|view| sort_key(view, date, day_start_hour));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::{Completion, OneOffCompletion, RecurrenceRule, Settings, Task};
    use chrono::TimeZone;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("valid test date")
    }

    fn time(hour: u32, minute: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).expect("valid test time")
    }

    fn local_at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(year, month, day, hour, minute, 0)
            .single()
            .expect("unambiguous local time")
    }

    fn task(rule: RecurrenceRule, start: NaiveDate, reminder: Option<NaiveTime>) -> Task {
        Task::new("Task", rule, start, reminder, 0)
    }

    fn data_with(tasks: Vec<Task>) -> AppData {
        AppData {
            tasks,
            ..AppData::default()
        }
    }

    // ---- logical day ----------------------------------------------------------------

    #[test]
    fn logical_date_day_start_zero_uses_calendar_date() {
        assert_eq!(
            logical_date(local_at(2026, 12, 12, 0, 5), 0),
            date(2026, 12, 12)
        );
        assert_eq!(
            logical_date(local_at(2026, 12, 12, 23, 59), 0),
            date(2026, 12, 12)
        );
    }

    #[test]
    fn logical_date_day_start_four_rolls_before_0400() {
        assert_eq!(
            logical_date(local_at(2026, 12, 12, 3, 59), 4),
            date(2026, 12, 11)
        );
        assert_eq!(
            logical_date(local_at(2026, 12, 12, 4, 0), 4),
            date(2026, 12, 12)
        );
        assert_eq!(
            logical_date(local_at(2026, 12, 12, 0, 10), 4),
            date(2026, 12, 11)
        );
        // Year boundary: 02:00 on Jan 1 still belongs to Dec 31.
        assert_eq!(
            logical_date(local_at(2026, 1, 1, 2, 0), 4),
            date(2025, 12, 31)
        );
    }

    // ---- once -----------------------------------------------------------------------

    #[test]
    fn undated_once_stays_active_on_every_day_until_completed() {
        let task = task(RecurrenceRule::Once { date: None }, date(2026, 1, 1), None);
        let data = data_with(vec![task.clone()]);
        for day in [date(2026, 1, 1), date(2026, 6, 15), date(2027, 3, 1)] {
            assert!(
                task_view_on(&data, &task, day).is_some(),
                "visible on {day}"
            );
        }
    }

    #[test]
    fn dated_once_appears_on_due_date_and_overdue_after() {
        let task = task(
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 15)),
            },
            date(2026, 12, 1),
            None,
        );
        let data = data_with(vec![task.clone()]);

        assert!(task_view_on(&data, &task, date(2026, 12, 14)).is_none());
        let due = task_view_on(&data, &task, date(2026, 12, 15)).expect("due day");
        assert!(!due.is_overdue && !due.completed);
        let late = task_view_on(&data, &task, date(2026, 12, 16)).expect("next day");
        assert!(late.is_overdue);
    }

    #[test]
    fn completed_once_visible_on_completion_day_then_disappears() {
        let task = task(
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 10)),
            },
            date(2026, 12, 1),
            None,
        );
        let mut data = data_with(vec![task.clone()]);
        data.one_off_completions.insert(
            task.id,
            OneOffCompletion {
                logical_date: date(2026, 12, 12),
                completed_at: Utc::now(),
            },
        );

        let completed = task_view_on(&data, &task, date(2026, 12, 12)).expect("completion day");
        assert!(completed.completed);
        assert!(!completed.is_overdue);
        assert!(task_view_on(&data, &task, date(2026, 12, 13)).is_none());
    }

    #[test]
    fn undated_once_hides_the_day_after_completion() {
        let task = task(RecurrenceRule::Once { date: None }, date(2026, 12, 1), None);
        let mut data = data_with(vec![task.clone()]);
        data.one_off_completions.insert(
            task.id,
            OneOffCompletion {
                logical_date: date(2026, 12, 12),
                completed_at: Utc::now(),
            },
        );
        assert!(task_view_on(&data, &task, date(2026, 12, 12)).is_some());
        assert!(task_view_on(&data, &task, date(2026, 12, 13)).is_none());
    }

    // ---- recurrence variants --------------------------------------------------------

    #[test]
    fn daily_starts_on_start_date() {
        let task = task(RecurrenceRule::Daily, date(2026, 12, 10), None);
        let data = data_with(vec![task.clone()]);
        assert!(task_view_on(&data, &task, date(2026, 12, 9)).is_none());
        assert!(task_view_on(&data, &task, date(2026, 12, 10)).is_some());
        assert!(task_view_on(&data, &task, date(2027, 1, 1)).is_some());
    }

    #[test]
    fn weekly_matches_each_selected_weekday() {
        // 2026-12-14 is a Monday.
        let task = task(
            RecurrenceRule::Weekly {
                weekdays: vec![1, 3, 5],
            },
            date(2026, 12, 1),
            None,
        );
        let data = data_with(vec![task.clone()]);
        for (day, expected) in [
            (14, true),  // Mon
            (15, false), // Tue
            (16, true),  // Wed
            (18, true),  // Fri
            (19, false), // Sat
            (20, false), // Sun
        ] {
            assert_eq!(
                task_view_on(&data, &task, date(2026, 12, day)).is_some(),
                expected,
                "December {day}"
            );
        }
    }

    #[test]
    fn weekly_repeats_every_week() {
        let task = task(
            RecurrenceRule::Weekly { weekdays: vec![2] },
            date(2026, 12, 1),
            None,
        );
        let data = data_with(vec![task.clone()]);
        assert!(task_view_on(&data, &task, date(2026, 12, 15)).is_some());
        assert!(task_view_on(&data, &task, date(2026, 12, 22)).is_some());
        assert!(task_view_on(&data, &task, date(2026, 12, 23)).is_none());
    }

    #[test]
    fn monthly_day_31_clamps_to_short_months() {
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(2028, 2), 29);
        assert_eq!(days_in_month(2026, 4), 30);

        let task_rule = RecurrenceRule::Monthly { day: 31 };
        assert!(scheduled_on(
            &task_rule,
            date(2026, 1, 1),
            date(2026, 1, 31)
        ));
        assert!(scheduled_on(
            &task_rule,
            date(2026, 1, 1),
            date(2026, 2, 28)
        ));
        assert!(!scheduled_on(
            &task_rule,
            date(2026, 1, 1),
            date(2026, 2, 27)
        ));
        assert!(scheduled_on(
            &task_rule,
            date(2026, 1, 1),
            date(2028, 2, 29)
        ));
        assert!(scheduled_on(
            &task_rule,
            date(2026, 1, 1),
            date(2026, 4, 30)
        ));
        assert!(!scheduled_on(
            &task_rule,
            date(2026, 1, 1),
            date(2026, 4, 29)
        ));
    }

    #[test]
    fn yearly_feb_29_clamps_to_feb_28_in_non_leap_years() {
        let rule = RecurrenceRule::Yearly { month: 2, day: 29 };
        assert!(scheduled_on(&rule, date(2020, 1, 1), date(2028, 2, 29)));
        assert!(scheduled_on(&rule, date(2020, 1, 1), date(2027, 2, 28)));
        assert!(!scheduled_on(&rule, date(2020, 1, 1), date(2027, 3, 1)));
        assert!(!scheduled_on(&rule, date(2020, 1, 1), date(2027, 2, 27)));
    }

    #[test]
    fn every_n_days_is_anchored_to_the_start_date() {
        let rule = RecurrenceRule::EveryNDays { days: 14 };
        assert!(scheduled_on(&rule, date(2026, 12, 1), date(2026, 12, 1)));
        assert!(scheduled_on(&rule, date(2026, 12, 1), date(2026, 12, 15)));
        assert!(scheduled_on(&rule, date(2026, 12, 1), date(2027, 1, 12)));
        assert!(!scheduled_on(&rule, date(2026, 12, 1), date(2026, 12, 14)));
        assert!(!scheduled_on(&rule, date(2026, 12, 1), date(2026, 11, 30)));

        let long = RecurrenceRule::EveryNDays { days: 180 };
        assert!(scheduled_on(&long, date(2026, 1, 1), date(2026, 6, 30)));
        assert!(!scheduled_on(&long, date(2026, 1, 1), date(2026, 6, 29)));
    }

    // ---- sorting & progress ---------------------------------------------------------

    #[test]
    fn sort_views_uses_spec_order() {
        let now = Utc::now();
        let mut overdue_old = task(
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 1)),
            },
            date(2026, 12, 1),
            None,
        );
        let mut overdue_new = task(
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 5)),
            },
            date(2026, 12, 5),
            None,
        );
        let mut timed_late = task(RecurrenceRule::Daily, date(2026, 1, 1), Some(time(18, 0)));
        let mut timed_early = task(RecurrenceRule::Daily, date(2026, 1, 1), Some(time(9, 0)));
        let mut plain = task(RecurrenceRule::Daily, date(2026, 1, 1), None);
        let mut done = task(RecurrenceRule::Daily, date(2026, 1, 1), None);

        overdue_old.created_at = now - Duration::days(10);
        overdue_new.created_at = now - Duration::days(9);
        timed_late.created_at = now - Duration::days(8);
        timed_early.created_at = now - Duration::days(7);
        plain.created_at = now - Duration::days(6);
        done.created_at = now - Duration::days(5);

        let mut data = data_with(vec![
            done.clone(),
            plain.clone(),
            timed_late.clone(),
            timed_early.clone(),
            overdue_new.clone(),
            overdue_old.clone(),
        ]);
        data.completions.insert(
            date(2026, 12, 12),
            vec![Completion {
                task_id: done.id,
                completed_at: now,
            }],
        );

        let view = day_view(&data, date(2026, 12, 12));
        let ids: Vec<Uuid> = view.tasks.iter().map(|v| v.task.id).collect();
        assert_eq!(
            ids,
            vec![
                overdue_old.id,
                overdue_new.id,
                timed_early.id,
                timed_late.id,
                plain.id,
                done.id
            ]
        );
    }

    #[test]
    fn important_tasks_sort_before_normal_within_group() {
        let normal = task(RecurrenceRule::Daily, date(2026, 1, 1), None);
        let mut important = task(RecurrenceRule::Daily, date(2026, 1, 1), None);
        important.priority = Priority::Important;
        important.order = 1;
        let data = data_with(vec![normal.clone(), important.clone()]);
        let view = day_view(&data, date(2026, 12, 12));
        let ids: Vec<Uuid> = view.tasks.iter().map(|entry| entry.task.id).collect();
        assert_eq!(ids, vec![important.id, normal.id]);
    }

    #[test]
    fn skipped_recurring_occurrence_hides_and_restores() {
        let daily = task(RecurrenceRule::Daily, date(2026, 1, 1), None);
        let mut data = data_with(vec![daily.clone()]);
        let day = date(2026, 12, 12);
        assert!(task_view_on(&data, &daily, day).is_some());

        set_recurring_skipped(&mut data, daily.id, day, true);
        assert!(task_view_on(&data, &daily, day).is_none());
        assert!(day_view(&data, day).tasks.is_empty());

        set_recurring_skipped(&mut data, daily.id, day, false);
        assert!(task_view_on(&data, &daily, day).is_some());
    }

    #[test]
    fn progress_counts_completed_and_total() {
        let first = task(RecurrenceRule::Daily, date(2026, 1, 1), None);
        let second = Task::new("Second", RecurrenceRule::Daily, date(2026, 1, 1), None, 1);
        let mut data = data_with(vec![first.clone(), second]);
        data.completions.insert(
            date(2026, 12, 12),
            vec![Completion {
                task_id: first.id,
                completed_at: Utc::now(),
            }],
        );

        let view = day_view(&data, date(2026, 12, 12));
        assert_eq!(view.completed_count, 1);
        assert_eq!(view.total_count, 2);
        assert_eq!(view.tasks.len(), 2);
        assert!(view.tasks.last().expect("completed last").completed);
    }

    // ---- reminders ------------------------------------------------------------------

    fn reminder_data(reminder: NaiveTime, day_start_hour: u8, now: DateTime<Local>) -> AppData {
        let settings = Settings {
            day_start_hour,
            ..Settings::default()
        };
        let today = logical_date(now, day_start_hour);
        AppData {
            settings,
            tasks: vec![task(RecurrenceRule::Daily, today, Some(reminder))],
            ..AppData::default()
        }
    }

    #[test]
    fn reminder_fires_inside_the_fifteen_minute_window_once() {
        let now = local_at(2026, 12, 12, 9, 5);
        let mut data = reminder_data(time(9, 0), 0, now);
        let due = due_reminders(&data, now, 0);
        assert_eq!(due.len(), 1);

        mark_reminders_fired(&mut data, due[0].logical_date, &[due[0].task_id]);
        assert!(due_reminders(&data, now, 0).is_empty());
    }

    #[test]
    fn reminder_does_not_fire_before_time_or_after_the_window() {
        let data = reminder_data(time(9, 0), 0, local_at(2026, 12, 12, 9, 5));
        assert!(due_reminders(&data, local_at(2026, 12, 12, 8, 59), 0).is_empty());
        assert!(due_reminders(&data, local_at(2026, 12, 12, 9, 15), 0).len() == 1);
        assert!(due_reminders(&data, local_at(2026, 12, 12, 9, 16), 0).is_empty());
    }

    #[test]
    fn reminder_catches_up_after_sleep_with_a_wider_window() {
        let now = local_at(2026, 12, 12, 9, 20);
        let data = reminder_data(time(9, 0), 0, now);
        assert!(due_reminders(&data, now, 0).is_empty());
        assert_eq!(
            due_reminders_with_lookback(&data, now, 0, Duration::minutes(30)).len(),
            1
        );
    }

    #[test]
    fn reminder_before_day_start_belongs_to_next_wall_clock_day() {
        // day_start_hour = 4, reminder 01:00 on logical 2026-12-11 → wall clock 12-12 01:00.
        let now = local_at(2026, 12, 12, 1, 5);
        let data = reminder_data(time(1, 0), 4, now);
        assert_eq!(logical_date(now, 4), date(2026, 12, 11));
        let due = due_reminders(&data, now, 4);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].logical_date, date(2026, 12, 11));
        assert_eq!(
            reminder_wall_clock(date(2026, 12, 11), time(1, 0), 4),
            date(2026, 12, 12).and_time(time(1, 0))
        );
    }

    #[test]
    fn completed_task_never_fires_a_reminder() {
        let now = local_at(2026, 12, 12, 9, 5);
        let mut data = reminder_data(time(9, 0), 0, now);
        let id = data.tasks[0].id;
        set_recurring_completed(&mut data, id, date(2026, 12, 12), true);
        assert!(due_reminders(&data, now, 0).is_empty());
    }

    #[test]
    fn recompleting_an_occurrence_keeps_the_original_timestamp() {
        let mut data = AppData::default();
        let id = Uuid::new_v4();
        let day = date(2026, 12, 12);
        set_recurring_completed(&mut data, id, day, true);
        let first = data.completion_at(id, day).expect("completion");
        set_recurring_completed(&mut data, id, day, true);
        assert_eq!(data.completion_at(id, day), Some(first));
        assert_eq!(data.completions.get(&day).map(Vec::len), Some(1));

        set_recurring_completed(&mut data, id, day, false);
        set_recurring_completed(&mut data, id, day, false);
        assert!(data.completions.is_empty());
    }

    #[test]
    fn skipped_occurrence_never_fires_a_reminder() {
        let now = local_at(2026, 12, 12, 9, 5);
        let mut data = reminder_data(time(9, 0), 0, now);
        let id = data.tasks[0].id;
        let day = date(2026, 12, 12);
        set_recurring_skipped(&mut data, id, day, true);
        assert!(due_reminders(&data, now, 0).is_empty());
        set_recurring_skipped(&mut data, id, day, false);
        assert_eq!(due_reminders(&data, now, 0).len(), 1);
    }

    // ---- calendar & pruning ---------------------------------------------------------

    #[test]
    fn skipped_day_loses_its_calendar_dot() {
        let daily = task(RecurrenceRule::Daily, date(2026, 12, 10), None);
        let mut data = data_with(vec![daily.clone()]);
        let day = date(2026, 12, 13);
        assert!(month_view(&data, 2026, 12).days_with_tasks.contains(&day));
        set_recurring_skipped(&mut data, daily.id, day, true);
        assert!(!month_view(&data, 2026, 12).days_with_tasks.contains(&day));
        set_recurring_skipped(&mut data, daily.id, day, false);
        assert!(month_view(&data, 2026, 12).days_with_tasks.contains(&day));
    }

    #[test]
    fn month_view_lists_scheduled_days() {
        let mut data = data_with(vec![
            task(RecurrenceRule::Daily, date(2026, 12, 10), None),
            task(
                RecurrenceRule::Once {
                    date: Some(date(2026, 12, 20)),
                },
                date(2026, 1, 1),
                None,
            ),
        ]);

        let view = month_view(&data, 2026, 12);
        assert!(!view.days_with_tasks.contains(&date(2026, 12, 9)));
        assert!(view.days_with_tasks.contains(&date(2026, 12, 10)));
        assert!(view.days_with_tasks.contains(&date(2026, 12, 20)));
        assert_eq!(view.days_with_tasks.len(), 22);

        // Weekly-only task: December 21 (Monday) gets a dot, December 22 does not.
        data.tasks.clear();
        data.tasks.push(task(
            RecurrenceRule::Weekly { weekdays: vec![1] },
            date(2026, 12, 1),
            None,
        ));
        let weekly = month_view(&data, 2026, 12);
        assert!(weekly.days_with_tasks.contains(&date(2026, 12, 21)));
        assert!(!weekly.days_with_tasks.contains(&date(2026, 12, 22)));
    }

    #[test]
    fn prune_history_keeps_only_the_last_seven_days() {
        let mut data = AppData::default();
        let today = date(2026, 12, 12);
        let id = Uuid::new_v4();
        data.fired_reminders.insert(date(2026, 12, 4), vec![id]);
        data.fired_reminders.insert(date(2026, 12, 5), vec![id]);
        data.fired_reminders.insert(date(2026, 12, 6), vec![id]);
        data.fired_reminders.insert(today, vec![id]);
        data.completions.insert(
            date(2025, 12, 11),
            vec![Completion {
                task_id: id,
                completed_at: Utc::now(),
            }],
        );
        data.completions.insert(
            date(2025, 12, 12),
            vec![Completion {
                task_id: id,
                completed_at: Utc::now(),
            }],
        );
        data.completions.insert(
            today,
            vec![Completion {
                task_id: id,
                completed_at: Utc::now(),
            }],
        );
        data.skipped.insert(date(2025, 12, 1), vec![id]);
        data.skipped.insert(today, vec![id]);
        let completed_id = Uuid::new_v4();
        data.one_off_completions.insert(
            completed_id,
            OneOffCompletion {
                logical_date: date(2026, 11, 1),
                completed_at: Utc::now(),
            },
        );

        prune_history(&mut data, today);
        assert!(!data.fired_reminders.contains_key(&date(2026, 12, 4)));
        assert!(data.fired_reminders.contains_key(&date(2026, 12, 5)));
        assert!(data.fired_reminders.contains_key(&date(2026, 12, 6)));
        assert!(data.fired_reminders.contains_key(&today));
        assert!(!data.completions.contains_key(&date(2025, 12, 11)));
        assert!(data.completions.contains_key(&date(2025, 12, 12)));
        assert!(data.completions.contains_key(&today));
        assert!(!data.skipped.contains_key(&date(2025, 12, 1)));
        assert!(data.skipped.contains_key(&today));
        // Pruning must never resurrect a completed one-off.
        assert!(data.one_off_completions.contains_key(&completed_id));
    }

    #[test]
    fn timed_sort_uses_wall_clock_across_rollover() {
        let mut data = AppData::default();
        data.settings.day_start_hour = 4;
        let evening = task(RecurrenceRule::Daily, date(2026, 12, 1), Some(time(23, 0)));
        let after_midnight = task(RecurrenceRule::Daily, date(2026, 12, 1), Some(time(1, 0)));
        data.tasks = vec![after_midnight.clone(), evening.clone()];

        let view = day_view_at(&data, date(2026, 12, 11), date(2026, 12, 11));
        let ids: Vec<Uuid> = view.tasks.iter().map(|item| item.task.id).collect();
        assert_eq!(ids, vec![evening.id, after_midnight.id]);
    }

    #[test]
    fn overdue_is_relative_to_current_logical_day() {
        let mut data = data_with(vec![task(
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 20)),
            },
            date(2026, 12, 1),
            None,
        )]);

        let future = day_view_at(&data, date(2026, 12, 25), date(2026, 12, 13));
        assert!(future.tasks.is_empty());

        let today = day_view_at(&data, date(2026, 12, 13), date(2026, 12, 13));
        assert!(today.tasks.is_empty());

        data.tasks[0].recurrence = RecurrenceRule::Once {
            date: Some(date(2026, 12, 10)),
        };
        let task = &data.tasks[0];
        let today = day_view_at(&data, date(2026, 12, 13), date(2026, 12, 13));
        assert!(today.tasks[0].is_overdue);
        assert!(task_view_on_at(&data, task, date(2026, 12, 13), date(2026, 12, 13)).is_some());
    }

    #[test]
    fn once_overdue_carry_over_appears_only_in_today() {
        let data = data_with(vec![task(
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 10)),
            },
            date(2026, 12, 1),
            None,
        )]);

        // Its due date is browsable, but intermediate past dates do not repeat it.
        assert!(
            day_view_at(&data, date(2026, 12, 10), date(2026, 12, 15))
                .tasks
                .len()
                == 1
        );
        assert!(day_view_at(&data, date(2026, 12, 12), date(2026, 12, 15))
            .tasks
            .is_empty());
        // It carries over into Today as overdue.
        let today = day_view_at(&data, date(2026, 12, 15), date(2026, 12, 15));
        assert_eq!(today.tasks.len(), 1);
        assert!(today.tasks[0].is_overdue);
    }

    #[test]
    fn undated_once_does_not_appear_before_start_date() {
        let task = task(
            RecurrenceRule::Once { date: None },
            date(2026, 12, 10),
            None,
        );
        let data = data_with(vec![task.clone()]);
        assert!(task_view_on_at(&data, &task, date(2026, 12, 9), date(2026, 12, 13)).is_none());
        assert!(task_view_on_at(&data, &task, date(2026, 12, 10), date(2026, 12, 13)).is_some());
    }

    #[test]
    fn reminder_just_before_rollover_is_not_lost_after_midnight() {
        let mut data = AppData::default();
        data.settings.day_start_hour = 0;
        data.tasks = vec![task(
            RecurrenceRule::Daily,
            date(2026, 12, 1),
            Some(time(23, 55)),
        )];

        let now = local_at(2026, 12, 13, 0, 5);
        let due = due_reminders(&data, now, 0);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].logical_date, date(2026, 12, 12));
    }
}
