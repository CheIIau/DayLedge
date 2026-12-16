//! Masked day/month/year editor used by the task editor date field.
//!
//! The behavior mirrors a native segmented date input: digits replace the
//! selected segment, typing advances to the next segment once no further digit
//! could be valid, and the calendar picker remains available beside the field.

use chrono::{Datelike, Local, NaiveDate};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DateSegment {
    Day,
    Month,
    Year,
}

impl DateSegment {
    pub const ALL: [Self; 3] = [Self::Day, Self::Month, Self::Year];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateMask {
    day: Option<u32>,
    month: Option<u32>,
    year: Option<u32>,
    /// Digits typed into the year segment before all four digits are present.
    year_buffer: Option<(u32, u8)>,
    segment: DateSegment,
    /// First digit of an incomplete two-digit day/month segment.
    pending_digit: Option<u32>,
    order: [DateSegment; 3],
}

impl Default for DateMask {
    fn default() -> Self {
        Self::empty()
    }
}

impl DateMask {
    pub fn empty() -> Self {
        Self {
            day: None,
            month: None,
            year: None,
            year_buffer: None,
            segment: DateSegment::Day,
            pending_digit: None,
            order: DateSegment::ALL,
        }
    }

    #[cfg(test)]
    pub fn from_date(date: Option<NaiveDate>) -> Self {
        let mut this = Self::empty();
        if let Some(date) = date {
            this.set_date(Some(date));
        }
        this
    }

    pub fn from_date_with_order(date: Option<NaiveDate>, order: [DateSegment; 3]) -> Self {
        let mut this = Self::empty();
        this.set_order(order);
        this.set_date(date);
        this
    }

    pub fn set_order(&mut self, order: [DateSegment; 3]) {
        self.order = order;
        if !self.order.contains(&self.segment) {
            self.segment = self.order[0];
        }
    }

    pub fn order(&self) -> [DateSegment; 3] {
        self.order
    }

    fn advance_segment(&mut self) {
        let Some(index) = self
            .order
            .iter()
            .position(|segment| *segment == self.segment)
        else {
            return;
        };
        if let Some(next) = self.order.get(index + 1) {
            self.segment = *next;
        }
    }

    pub fn set_date(&mut self, date: Option<NaiveDate>) {
        self.pending_digit = None;
        self.year_buffer = None;
        self.segment = self.order[0];
        match date {
            Some(date) if (1..=9999).contains(&date.year()) => {
                self.day = Some(date.day());
                self.month = Some(date.month());
                self.year = Some(date.year() as u32);
            }
            _ => {
                self.day = None;
                self.month = None;
                self.year = None;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.day.is_none()
            && self.month.is_none()
            && self.year.is_none()
            && self.year_buffer.is_none()
            && self.pending_digit.is_none()
    }

    pub fn date(&self) -> Option<NaiveDate> {
        if self.year_buffer.is_some() {
            return None;
        }
        let day = self.day?;
        let month = self.month?;
        let year = self.year?;
        NaiveDate::from_ymd_opt(year as i32, month, day)
    }

    #[cfg(test)]
    pub fn day(&self) -> Option<u32> {
        self.day
    }

    #[cfg(test)]
    pub fn month(&self) -> Option<u32> {
        self.month
    }

    pub fn day_text(&self) -> Option<String> {
        self.day.map(|day| format!("{day:02}"))
    }

    pub fn month_text(&self) -> Option<String> {
        self.month.map(|month| format!("{month:02}"))
    }

    pub fn year_text(&self) -> Option<String> {
        if let Some((value, count)) = self.year_buffer {
            Some(format!("{value:0width$}", width = count as usize))
        } else {
            self.year.map(|year| format!("{year:04}"))
        }
    }

    pub fn segment(&self) -> DateSegment {
        self.segment
    }

    pub fn select_segment(&mut self, segment: DateSegment) {
        if self.segment != segment {
            self.finish_partial_segment();
        }
        self.pending_digit = None;
        self.segment = segment;
    }

    fn finish_partial_segment(&mut self) {
        match self.segment {
            DateSegment::Day => {
                if self.day == Some(0) {
                    self.day = None;
                }
            }
            DateSegment::Month => {
                if self.month == Some(0) {
                    self.month = None;
                }
            }
            DateSegment::Year => {
                // Leave an incomplete year edit: the previous year is restored
                // (or stays empty when there was none).
                self.year_buffer = None;
            }
        }
    }

    pub fn input_digit(&mut self, digit: u32) -> bool {
        if digit > 9 {
            return false;
        }
        match self.segment {
            DateSegment::Day => self.input_two_digit(digit, 1, 31),
            DateSegment::Month => self.input_two_digit(digit, 1, 12),
            DateSegment::Year => self.input_year_digit(digit),
        }
    }

    fn input_two_digit(&mut self, digit: u32, min: u32, max: u32) -> bool {
        let (value, complete) = match self.pending_digit.take() {
            Some(first) if (min..=max).contains(&(first * 10 + digit)) => {
                (first * 10 + digit, true)
            }
            _ => (digit, digit * 10 > max),
        };
        let changed = match self.segment {
            DateSegment::Day => {
                let changed = self.day != Some(value);
                self.day = Some(value);
                changed
            }
            DateSegment::Month => {
                let changed = self.month != Some(value);
                self.month = Some(value);
                changed
            }
            DateSegment::Year => false,
        };
        if complete {
            self.pending_digit = None;
            self.advance_segment();
        } else {
            self.pending_digit = Some(digit);
        }
        changed || complete
    }

    fn input_year_digit(&mut self, digit: u32) -> bool {
        let (value, count) = match self.year_buffer.take() {
            Some((value, count)) => (value * 10 + digit, count + 1),
            None => (digit, 1),
        };
        if count >= 4 {
            self.year = if (1..=9999).contains(&value) {
                Some(value)
            } else {
                None
            };
            self.year_buffer = None;
            self.advance_segment();
        } else {
            self.year_buffer = Some((value, count));
        }
        true
    }

    pub fn step(&mut self, delta: i32) -> bool {
        if delta == 0 {
            return false;
        }
        self.pending_digit = None;
        match self.segment {
            DateSegment::Day => {
                let max = match (self.month, self.year) {
                    (Some(month), Some(year)) if (1..=12).contains(&month) => {
                        days_in_month(year, month)
                    }
                    _ => 31,
                };
                let next = match self.day {
                    Some(day) if (1..=max).contains(&day) => {
                        wrap_value(day as i32, delta, 1, max as i32)
                    }
                    _ => {
                        if delta > 0 {
                            1
                        } else {
                            max
                        }
                    }
                };
                self.day = Some(next);
                true
            }
            DateSegment::Month => {
                let next = match self.month {
                    Some(month) if (1..=12).contains(&month) => {
                        wrap_value(month as i32, delta, 1, 12)
                    }
                    _ => {
                        if delta > 0 {
                            1
                        } else {
                            12
                        }
                    }
                };
                self.month = Some(next);
                true
            }
            DateSegment::Year => {
                self.year_buffer = None;
                let current = self.year.map(|year| year as i32);
                let next = match current {
                    Some(year) => (year + delta).clamp(1, 9999) as u32,
                    None => {
                        let now = Local::now().date_naive().year();
                        (now + delta).clamp(1, 9999) as u32
                    }
                };
                let changed = self.year != Some(next);
                self.year = Some(next);
                changed
            }
        }
    }

    pub fn clear_segment(&mut self) -> bool {
        self.pending_digit = None;
        let had_buffer = self.year_buffer.take().is_some();
        let changed = match self.segment {
            DateSegment::Day => self.day.take().is_some(),
            DateSegment::Month => self.month.take().is_some(),
            DateSegment::Year => self.year.take().is_some(),
        };
        changed || had_buffer
    }

    pub fn move_segment(&mut self, offset: isize) -> bool {
        let Some(current) = self
            .order
            .iter()
            .position(|segment| *segment == self.segment)
        else {
            return false;
        };
        let Some(next) = current
            .checked_add_signed(offset)
            .and_then(|index| self.order.get(index).copied())
        else {
            return false;
        };
        if next == self.segment {
            return false;
        }
        self.select_segment(next);
        true
    }
}

fn wrap_value(value: i32, delta: i32, min: i32, max: i32) -> u32 {
    let span = max - min + 1;
    (value - min + delta).rem_euclid(span) as u32 + min as u32
}

fn days_in_month(year: u32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year as i32, next_month, 1)
        .and_then(|date| date.pred_opt())
        .map(|date| date.day())
        .unwrap_or(31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("date")
    }

    fn type_digits(mask: &mut DateMask, digits: &str) {
        for ch in digits.chars() {
            mask.input_digit(ch.to_digit(10).expect("digit"));
        }
    }

    #[test]
    fn from_date_round_trips_and_empty_is_undated() {
        let value = date(2026, 12, 15);
        let mask = DateMask::from_date(Some(value));
        assert_eq!(mask.date(), Some(value));
        assert_eq!(mask.day_text().as_deref(), Some("15"));
        assert_eq!(mask.month_text().as_deref(), Some("12"));
        assert_eq!(mask.year_text().as_deref(), Some("2026"));
        assert!(!mask.is_empty());

        let empty = DateMask::empty();
        assert!(empty.is_empty());
        assert_eq!(empty.date(), None);
        assert_eq!(empty.day_text(), None);
    }

    #[test]
    fn typing_advances_day_month_year_and_forms_date() {
        let mut mask = DateMask::empty();
        type_digits(&mut mask, "15022026");
        assert_eq!(mask.segment(), DateSegment::Year);
        assert_eq!(mask.date(), Some(date(2026, 2, 15)));
        assert_eq!(mask.day_text().as_deref(), Some("15"));
        assert_eq!(mask.month_text().as_deref(), Some("02"));
        assert_eq!(mask.year_text().as_deref(), Some("2026"));
    }

    #[test]
    fn single_digits_that_cannot_start_a_pair_advance_immediately() {
        let mut mask = DateMask::empty();
        mask.input_digit(4);
        assert_eq!(mask.segment(), DateSegment::Month);
        assert_eq!(mask.day(), Some(4));
        mask.input_digit(2);
        assert_eq!(mask.segment(), DateSegment::Year);
        assert_eq!(mask.month(), Some(2));
        type_digits(&mut mask, "2026");
        assert_eq!(mask.date(), Some(date(2026, 2, 4)));
    }

    #[test]
    fn an_invalid_pair_restarts_from_the_second_digit() {
        let mut mask = DateMask::empty();
        type_digits(&mut mask, "39");
        assert_eq!(mask.day(), Some(9));
        assert_eq!(mask.segment(), DateSegment::Month);

        let mut mask = DateMask::empty();
        mask.select_segment(DateSegment::Month);
        type_digits(&mut mask, "15");
        assert_eq!(mask.month(), Some(5));
        assert_eq!(mask.segment(), DateSegment::Year);
    }

    #[test]
    fn leading_zero_waits_for_the_second_digit() {
        let mut mask = DateMask::empty();
        type_digits(&mut mask, "05");
        assert_eq!(mask.day(), Some(5));
        assert_eq!(mask.segment(), DateSegment::Month);
    }

    #[test]
    fn partial_year_shows_digits_and_without_four_digits_is_not_a_date() {
        let value = date(2026, 12, 15);
        let mut mask = DateMask::from_date(Some(value));
        mask.select_segment(DateSegment::Year);
        mask.input_digit(2);
        mask.input_digit(0);
        assert_eq!(mask.year_text().as_deref(), Some("20"));
        assert_eq!(mask.date(), None);

        // Leaving the year segment restores the previous year.
        mask.select_segment(DateSegment::Day);
        assert_eq!(mask.year_text().as_deref(), Some("2026"));
        assert_eq!(mask.date(), Some(value));
    }

    #[test]
    fn invalid_date_is_not_returned() {
        let mut mask = DateMask::from_date(Some(date(2026, 1, 1)));
        mask.select_segment(DateSegment::Month);
        type_digits(&mut mask, "02");
        mask.select_segment(DateSegment::Day);
        type_digits(&mut mask, "31");
        assert_eq!(mask.date(), None);
        assert_eq!(mask.day_text().as_deref(), Some("31"));
        assert_eq!(mask.month_text().as_deref(), Some("02"));
    }

    #[test]
    fn step_wraps_month_and_respects_days_in_month() {
        let mut mask = DateMask::from_date(Some(date(2024, 2, 29)));
        mask.select_segment(DateSegment::Month);
        assert!(mask.step(1));
        assert_eq!(mask.month(), Some(3));
        assert!(mask.step(-3));
        assert_eq!(mask.month(), Some(12));
        mask.select_segment(DateSegment::Day);
        assert!(mask.step(1));
        assert_eq!(mask.day(), Some(30));
        mask.select_segment(DateSegment::Month);
        assert!(mask.step(-10));
        assert_eq!(mask.month(), Some(2));
        mask.select_segment(DateSegment::Day);
        assert!(mask.step(1));
        assert_eq!(mask.day(), Some(1));

        let mut leap = DateMask::from_date(Some(date(2024, 2, 29)));
        leap.select_segment(DateSegment::Day);
        assert!(leap.step(1));
        assert_eq!(leap.day(), Some(1));
    }

    #[test]
    fn custom_order_supports_year_month_day_and_advances_segments() {
        let mut mask = DateMask::from_date_with_order(
            None,
            [DateSegment::Year, DateSegment::Month, DateSegment::Day],
        );
        assert_eq!(mask.segment(), DateSegment::Year);
        type_digits(&mut mask, "20261231");
        assert_eq!(mask.date(), Some(date(2026, 12, 31)));
        assert_eq!(
            mask.order(),
            [DateSegment::Year, DateSegment::Month, DateSegment::Day]
        );

        let mut filled = DateMask::from_date_with_order(
            Some(date(2026, 12, 31)),
            [DateSegment::Year, DateSegment::Month, DateSegment::Day],
        );
        assert!(filled.move_segment(1));
        assert_eq!(filled.segment(), DateSegment::Month);
        assert!(filled.move_segment(-1));
        assert_eq!(filled.segment(), DateSegment::Year);
        assert!(!filled.move_segment(-1));

        let mut month_first = DateMask::from_date_with_order(
            None,
            [DateSegment::Month, DateSegment::Day, DateSegment::Year],
        );
        type_digits(&mut month_first, "12312026");
        assert_eq!(month_first.date(), Some(date(2026, 12, 31)));
    }

    #[test]
    fn clear_and_move_segments() {
        let mut mask = DateMask::from_date(Some(date(2026, 12, 15)));
        assert!(mask.move_segment(1));
        assert_eq!(mask.segment(), DateSegment::Month);
        assert!(mask.clear_segment());
        assert_eq!(mask.month(), None);
        assert_eq!(mask.date(), None);
        assert!(mask.move_segment(-1));
        assert_eq!(mask.segment(), DateSegment::Day);
        assert!(!mask.move_segment(-1));

        let mut empty = DateMask::empty();
        assert!(empty.is_empty());
        empty.select_segment(DateSegment::Day);
        empty.input_digit(0);
        empty.select_segment(DateSegment::Month);
        assert_eq!(empty.day(), None);
        assert!(empty.is_empty());
    }
}
