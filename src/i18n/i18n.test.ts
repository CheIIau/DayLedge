import { describe, expect, it } from "vitest";
import {
  addDaysIso,
  formatLongDate,
  formatMonthName,
  formatMonthYear,
  formatShortDate,
  parseIso,
  setLocale,
  toIso,
  useI18n,
  weekdayKey,
} from "./index";
import { en } from "./en";
import { ru } from "./ru";

describe("i18n dictionaries", () => {
  it("have exactly the same keys", () => {
    expect(Object.keys(ru).sort()).toEqual(Object.keys(en).sort());
  });

  it("interpolates parameters", () => {
    setLocale("ru");
    const { t } = useI18n();
    expect(t("titlebar.progress", { done: 2, total: 5 })).toBe("2 / 5");
    expect(t("calendar.addFor", { date: "18 дек." })).toBe("Добавить на 18 дек.");
  });

  it("switches language reactively", () => {
    const { t } = useI18n();
    setLocale("en");
    expect(t("nav.today")).toBe("Today");
    setLocale("ru");
    expect(t("nav.today")).toBe("Сегодня");
  });
});

describe("date helpers", () => {
  it("round-trips ISO dates in local time", () => {
    expect(toIso(parseIso("2026-12-13"))).toBe("2026-12-13");
    expect(addDaysIso("2026-12-31", 1)).toBe("2027-01-01");
    expect(addDaysIso("2026-01-01", -1)).toBe("2025-12-31");
  });

  it("formats the header date per locale", () => {
    setLocale("ru");
    expect(formatLongDate("2026-12-13")).toBe("13 декабря, Вс");
    setLocale("en");
    expect(formatLongDate("2026-12-13")).toBe("Sun, Dec 13");
  });

  it("formats short dates and month labels", () => {
    setLocale("ru");
    expect(formatShortDate("2026-12-13")).toMatch(/13/);
    expect(formatShortDate("2026-12-13")).toMatch(/дек/);
    expect(formatMonthYear(2026, 12)).toContain("Декабрь 2026");
    expect(formatMonthName(2)).toMatch(/Февраль/);
    setLocale("en");
    expect(formatShortDate("2026-12-13")).toBe("Dec 13");
    expect(formatMonthYear(2026, 12)).toBe("December 2026");
    expect(formatMonthName(2)).toBe("February");
  });

  it("maps ISO weekdays to keys", () => {
    expect(weekdayKey(1)).toBe("weekday.mon");
    expect(weekdayKey(7)).toBe("weekday.sun");
  });
});
