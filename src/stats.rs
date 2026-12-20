//! Completion statistics computed from the persisted history.

use crate::domain::engine::{self, scheduled_on};
use crate::domain::models::{AppData, FirstDayOfWeek, RecurrenceRule};
use chrono::{Datelike, Duration, NaiveDate};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PeriodStats {
    pub completed: u32,
    pub planned: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HabitStreak {
    pub task_id: Uuid,
    pub title: String,
    pub current_streak: u32,
    pub completed_total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagCount {
    pub tag_id: Option<Uuid>,
    pub completed: u32,
}

/// Number of completed occurrences per logical day, including one-off tasks.
pub fn daily_counts(data: &AppData) -> BTreeMap<NaiveDate, u32> {
    let active: std::collections::HashSet<Uuid> = data
        .tasks
        .iter()
        .filter(|task| !task.archived)
        .map(|task| task.id)
        .collect();
    let mut counts: BTreeMap<NaiveDate, u32> = BTreeMap::new();
    for (date, completions) in &data.completions {
        let count = completions
            .iter()
            .filter(|completion| active.contains(&completion.task_id))
            .count() as u32;
        if count > 0 {
            *counts.entry(*date).or_insert(0) += count;
        }
    }
    for (task_id, completion) in &data.one_off_completions {
        if active.contains(task_id) {
            *counts.entry(completion.logical_date).or_insert(0) += 1;
        }
    }
    counts
}

/// Current streak (ending today, with a grace for today) and best streak in history.
pub fn completion_streaks(data: &AppData, today: NaiveDate) -> (u32, u32) {
    let counts = daily_counts(data);
    let has = |date: NaiveDate| counts.get(&date).copied().unwrap_or(0) > 0;

    let mut cursor = if has(today) {
        today
    } else {
        today.pred_opt().unwrap_or(today)
    };
    let mut current = 0;
    while has(cursor) {
        current += 1;
        let Some(previous) = cursor.pred_opt() else {
            break;
        };
        cursor = previous;
    }

    let mut best = 0;
    let mut run = 0;
    let mut previous: Option<NaiveDate> = None;
    for (date, count) in &counts {
        if *count == 0 {
            continue;
        }
        run = match previous {
            Some(prev) if *date == prev + Duration::days(1) => run + 1,
            _ => 1,
        };
        best = best.max(run);
        previous = Some(*date);
    }
    (current, best.max(current))
}

/// Planned and completed occurrences in `[start, end]`, ignoring future days.
/// Each day is evaluated with the same rules as the Today view, so carried-over
/// one-off tasks and undated one-offs are counted consistently.
pub fn period_stats(
    data: &AppData,
    start: NaiveDate,
    end: NaiveDate,
    today: NaiveDate,
) -> PeriodStats {
    period_stats_with_tags(data, start, end, today).0
}

/// Same as [`period_stats`], also returning completed occurrences grouped by tag.
pub fn period_stats_with_tags(
    data: &AppData,
    start: NaiveDate,
    end: NaiveDate,
    today: NaiveDate,
) -> (PeriodStats, Vec<TagCount>) {
    let end = end.min(today);
    if start > end {
        return (PeriodStats::default(), Vec::new());
    }
    let mut stats = PeriodStats::default();
    let mut counts: std::collections::HashMap<Option<Uuid>, u32> = std::collections::HashMap::new();
    let mut date = start;
    while date <= end {
        let day = engine::day_view_at(data, date, date);
        stats.planned = stats.planned.saturating_add(day.total_count);
        stats.completed = stats.completed.saturating_add(day.completed_count);
        for view in day.tasks.iter().filter(|view| view.completed) {
            *counts.entry(view.task.tag_id).or_insert(0) += 1;
        }
        let Some(next) = date.succ_opt() else {
            break;
        };
        date = next;
    }
    let mut result: Vec<TagCount> = counts
        .into_iter()
        .map(|(tag_id, completed)| TagCount { tag_id, completed })
        .collect();
    result.sort_by(|a, b| {
        b.completed
            .cmp(&a.completed)
            .then_with(|| a.tag_id.cmp(&b.tag_id))
    });
    (stats, result)
}

/// Today's progress, matching the Today view counters (including overdue one-offs).
pub fn today_stats(data: &AppData, today: NaiveDate) -> PeriodStats {
    period_stats(data, today, today, today)
}

/// Completed occurrences in `[start, end]`, grouped by the task's tag.
#[cfg(test)]
pub fn tag_counts(
    data: &AppData,
    start: NaiveDate,
    end: NaiveDate,
    today: NaiveDate,
) -> Vec<TagCount> {
    period_stats_with_tags(data, start, end, today).1
}

/// Start of the week containing `date`, honoring the configured first weekday.
pub fn week_start(date: NaiveDate, first_day: FirstDayOfWeek) -> NaiveDate {
    let offset = match first_day {
        FirstDayOfWeek::Monday => date.weekday().num_days_from_monday(),
        FirstDayOfWeek::Sunday => date.weekday().num_days_from_sunday(),
    };
    date - Duration::days(i64::from(offset))
}

/// Inclusive range of the week containing `today`.
pub fn week_range(today: NaiveDate, first_day: FirstDayOfWeek) -> (NaiveDate, NaiveDate) {
    let start = week_start(today, first_day);
    let end = start + Duration::days(6);
    (start, end)
}

/// Inclusive range of the calendar month containing `today`.
pub fn month_range(today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
    let days = engine::days_in_month(today.year(), today.month());
    let end = NaiveDate::from_ymd_opt(today.year(), today.month(), days).unwrap_or(today);
    (start, end)
}

/// Activity grid for the last `weeks` weeks as columns of 7 days.
pub fn heatmap_days(
    data: &AppData,
    today: NaiveDate,
    weeks: u32,
    first_day: FirstDayOfWeek,
) -> Vec<Vec<(NaiveDate, u32)>> {
    let counts = daily_counts(data);
    let current_start = week_start(today, first_day);
    let start = current_start - Duration::days(7 * i64::from(weeks.max(1)) - 7);
    let mut columns = Vec::with_capacity(weeks as usize);
    for week in 0..weeks {
        let mut column = Vec::with_capacity(7);
        for day in 0..7 {
            let date = start + Duration::days(i64::from(week * 7 + day));
            let count = if date <= today {
                counts.get(&date).copied().unwrap_or(0)
            } else {
                0
            };
            column.push((date, count));
        }
        columns.push(column);
    }
    columns
}

/// Recurring tasks ranked by their current consecutive completion streak.
pub fn habit_streaks(data: &AppData, today: NaiveDate, limit: usize) -> Vec<HabitStreak> {
    let mut totals: std::collections::HashMap<Uuid, u32> = std::collections::HashMap::new();
    for completions in data.completions.values() {
        for completion in completions {
            *totals.entry(completion.task_id).or_insert(0) += 1;
        }
    }
    let mut streaks: Vec<HabitStreak> = data
        .tasks
        .iter()
        .filter(|task| !task.archived && !matches!(task.recurrence, RecurrenceRule::Once { .. }))
        .map(|task| {
            let mut cursor = today;
            if scheduled_on(&task.recurrence, task.start_date, today)
                && !data.is_completed_on(task.id, today)
            {
                // Allow the current day to remain open without breaking the streak.
                if let Some(previous) = today.pred_opt() {
                    cursor = previous;
                }
            }
            let mut current = 0;
            while cursor >= task.start_date {
                if scheduled_on(&task.recurrence, task.start_date, cursor) {
                    if data.is_skipped_on(task.id, cursor) {
                        // Skipping an occurrence is neutral for the streak.
                    } else if data.is_completed_on(task.id, cursor) {
                        current += 1;
                    } else {
                        break;
                    }
                }
                let Some(previous) = cursor.pred_opt() else {
                    break;
                };
                cursor = previous;
            }
            HabitStreak {
                task_id: task.id,
                title: task.title.clone(),
                current_streak: current,
                completed_total: totals.get(&task.id).copied().unwrap_or(0),
            }
        })
        .collect();
    streaks.sort_by(|a, b| {
        b.current_streak
            .cmp(&a.current_streak)
            .then_with(|| b.completed_total.cmp(&a.completed_total))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    streaks.truncate(limit);
    streaks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::engine::{set_one_off_completed, set_recurring_completed};
    use crate::domain::models::Task;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("valid date")
    }

    #[test]
    fn daily_counts_include_completions_and_one_off_tasks() {
        let mut data = AppData::default();
        let daily = Task::new("Daily", RecurrenceRule::Daily, date(2026, 12, 1), None, 0);
        let once = Task::new(
            "Once",
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 14)),
            },
            date(2026, 12, 14),
            None,
            1,
        );
        let once_id = once.id;
        let daily_id = daily.id;
        data.tasks.extend([daily, once]);
        set_recurring_completed(&mut data, daily_id, date(2026, 12, 14), true);
        set_recurring_completed(&mut data, daily_id, date(2026, 12, 15), true);
        set_one_off_completed(&mut data, once_id, date(2026, 12, 14), true);

        let counts = daily_counts(&data);
        assert_eq!(counts.get(&date(2026, 12, 14)), Some(&2));
        assert_eq!(counts.get(&date(2026, 12, 15)), Some(&1));
        assert_eq!(counts.get(&date(2026, 12, 13)), None);
    }

    #[test]
    fn completion_streaks_count_today_and_grace_when_today_is_open() {
        let mut data = AppData::default();
        let task = Task::new("Daily", RecurrenceRule::Daily, date(2026, 12, 1), None, 0);
        let id = task.id;
        data.tasks.push(task);
        for day in [12, 13, 14] {
            set_recurring_completed(&mut data, id, date(2026, 12, day), true);
        }
        assert_eq!(
            completion_streaks(&data, date(2026, 12, 14)),
            (3, 3),
            "streak includes today"
        );
        assert_eq!(
            completion_streaks(&data, date(2026, 12, 15)),
            (3, 3),
            "today not completed yet keeps the streak alive"
        );
        assert_eq!(
            completion_streaks(&data, date(2026, 12, 16)),
            (0, 3),
            "a missed whole day breaks the current streak"
        );
    }

    #[test]
    fn period_stats_count_scheduled_days_and_skip_future_days() {
        let mut data = AppData::default();
        let task = Task::new("Daily", RecurrenceRule::Daily, date(2026, 12, 10), None, 0);
        let id = task.id;
        data.tasks.push(task);
        set_recurring_completed(&mut data, id, date(2026, 12, 14), true);
        let stats = period_stats(
            &data,
            date(2026, 12, 14),
            date(2026, 12, 20),
            date(2026, 12, 15),
        );
        assert_eq!(stats.planned, 2);
        assert_eq!(stats.completed, 1);

        engine::set_recurring_skipped(&mut data, id, date(2026, 12, 15), true);
        let stats = period_stats(
            &data,
            date(2026, 12, 14),
            date(2026, 12, 20),
            date(2026, 12, 15),
        );
        assert_eq!(stats.planned, 1);
        assert_eq!(stats.completed, 1);
    }

    #[test]
    fn heatmap_and_week_ranges_respect_first_day_of_week() {
        let mut data = AppData::default();
        let task = Task::new("Daily", RecurrenceRule::Daily, date(2026, 12, 1), None, 0);
        let id = task.id;
        data.tasks.push(task);
        set_recurring_completed(&mut data, id, date(2026, 12, 14), true);

        assert_eq!(
            week_start(date(2026, 12, 16), FirstDayOfWeek::Monday),
            date(2026, 12, 14)
        );
        assert_eq!(
            week_start(date(2026, 12, 16), FirstDayOfWeek::Sunday),
            date(2026, 12, 13)
        );
        let (start, end) = week_range(date(2026, 12, 16), FirstDayOfWeek::Sunday);
        assert_eq!((start, end), (date(2026, 12, 13), date(2026, 12, 19)));

        let grid = heatmap_days(&data, date(2026, 12, 16), 2, FirstDayOfWeek::Monday);
        assert_eq!(grid.len(), 2);
        assert_eq!(grid[0].len(), 7);
        assert_eq!(grid[0][0].0, date(2026, 12, 7));
        assert_eq!(grid[1][0].0, date(2026, 12, 14));
        assert_eq!(grid[1][0].1, 1);
        assert_eq!(grid[1][6].0, date(2026, 12, 20));
    }

    #[test]
    fn habit_streaks_rank_recurring_tasks_and_grace_today() {
        let mut data = AppData::default();
        let daily = Task::new("Daily", RecurrenceRule::Daily, date(2026, 12, 1), None, 0);
        let daily_id = daily.id;
        let weekly = Task::new(
            "Weekly",
            RecurrenceRule::Weekly { weekdays: vec![1] },
            date(2026, 12, 1),
            None,
            1,
        );
        let weekly_id = weekly.id;
        data.tasks.extend([daily, weekly]);
        set_recurring_completed(&mut data, daily_id, date(2026, 12, 13), true);
        set_recurring_completed(&mut data, daily_id, date(2026, 12, 14), true);
        // Monday 2026-12-14 was completed for the weekly task as well.
        set_recurring_completed(&mut data, weekly_id, date(2026, 12, 14), true);

        let habits = habit_streaks(&data, date(2026, 12, 15), 5);
        assert_eq!(habits.len(), 2);
        assert_eq!(habits[0].task_id, daily_id);
        assert_eq!(habits[0].current_streak, 2);
        let weekly_habit = habits
            .iter()
            .find(|habit| habit.task_id == weekly_id)
            .expect("weekly habit");
        assert_eq!(weekly_habit.current_streak, 1);
    }

    #[test]
    fn skipped_occurrence_is_neutral_for_habit_streak() {
        let mut data = AppData::default();
        let daily = Task::new("Daily", RecurrenceRule::Daily, date(2026, 12, 1), None, 0);
        let id = daily.id;
        data.tasks.push(daily);
        for day in [10, 11, 12] {
            set_recurring_completed(&mut data, id, date(2026, 12, day), true);
        }
        engine::set_recurring_skipped(&mut data, id, date(2026, 12, 13), true);
        let habits = habit_streaks(&data, date(2026, 12, 14), 5);
        assert_eq!(habits[0].current_streak, 3);
    }

    #[test]
    fn tag_counts_group_completed_occurrences_without_future_or_archived_tasks() {
        let tag_a = Uuid::from_u128(11);
        let tag_b = Uuid::from_u128(22);
        let mut daily = Task::new("Daily", RecurrenceRule::Daily, date(2026, 12, 1), None, 0);
        daily.tag_id = Some(tag_a);
        let daily_id = daily.id;
        let mut once = Task::new(
            "Once",
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 10)),
            },
            date(2026, 12, 10),
            None,
            1,
        );
        once.tag_id = Some(tag_b);
        let once_id = once.id;
        let untagged = Task::new("Free", RecurrenceRule::Daily, date(2026, 12, 1), None, 2);
        let untagged_id = untagged.id;
        let mut archived = Task::new(
            "Archived",
            RecurrenceRule::Daily,
            date(2026, 12, 1),
            None,
            3,
        );
        archived.tag_id = Some(tag_b);
        archived.archived = true;
        let archived_id = archived.id;
        let mut data = AppData::default();
        data.tasks.extend([daily, once, untagged, archived]);
        set_recurring_completed(&mut data, daily_id, date(2026, 12, 10), true);
        set_recurring_completed(&mut data, daily_id, date(2026, 12, 11), true);
        set_recurring_completed(&mut data, daily_id, date(2026, 12, 25), true);
        set_one_off_completed(&mut data, once_id, date(2026, 12, 10), true);
        set_recurring_completed(&mut data, untagged_id, date(2026, 12, 10), true);
        set_recurring_completed(&mut data, archived_id, date(2026, 12, 10), true);

        let counts = tag_counts(
            &data,
            date(2026, 12, 1),
            date(2026, 12, 31),
            date(2026, 12, 20),
        );
        assert_eq!(
            counts[0],
            TagCount {
                tag_id: Some(tag_a),
                completed: 2
            }
        );
        let untagged_count = counts
            .iter()
            .find(|entry| entry.tag_id.is_none())
            .expect("untagged");
        assert_eq!(untagged_count.completed, 1);
        let tag_b_count = counts
            .iter()
            .find(|entry| entry.tag_id == Some(tag_b))
            .expect("tag b");
        assert_eq!(tag_b_count.completed, 1);
        assert_eq!(counts.iter().map(|entry| entry.completed).sum::<u32>(), 4);
    }

    #[test]
    fn period_stats_match_today_and_exclude_archived_tasks() {
        let mut data = AppData::default();
        let once = Task::new(
            "Once",
            RecurrenceRule::Once {
                date: Some(date(2026, 12, 10)),
            },
            date(2026, 12, 10),
            None,
            0,
        );
        let once_id = once.id;
        let undated = Task::new(
            "Undated",
            RecurrenceRule::Once { date: None },
            date(2026, 12, 10),
            None,
            1,
        );
        let undated_id = undated.id;
        let mut archived = Task::new(
            "Archived",
            RecurrenceRule::Daily,
            date(2026, 12, 1),
            None,
            2,
        );
        archived.archived = true;
        let archived_id = archived.id;
        data.tasks.extend([once, undated, archived]);
        set_one_off_completed(&mut data, once_id, date(2026, 12, 12), true);
        set_one_off_completed(&mut data, undated_id, date(2026, 12, 12), true);
        set_recurring_completed(&mut data, archived_id, date(2026, 12, 12), true);

        let week = period_stats(
            &data,
            date(2026, 12, 10),
            date(2026, 12, 12),
            date(2026, 12, 12),
        );
        assert_eq!(week.completed, 2);
        assert_eq!(week.planned, 2);
        assert_eq!(week, today_stats(&data, date(2026, 12, 12)));
        assert_eq!(daily_counts(&data).get(&date(2026, 12, 12)), Some(&2));
    }
}
