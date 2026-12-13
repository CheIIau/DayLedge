import { describe, expect, it } from "vitest";
import { setLocale, useI18n } from "../i18n";
import { recurrenceIcon, recurrenceLabel } from "./task";
import { makeTask } from "../test/fixtures";

function label(task: ReturnType<typeof makeTask>): string {
  const { t } = useI18n();
  return recurrenceLabel(task, t);
}

describe("recurrenceLabel", () => {
  it("formats daily, monthly and yearly in Russian", () => {
    setLocale("ru");
    expect(label(makeTask({ recurrence: { type: "daily" } }))).toBe("Ежедн.");
    expect(label(makeTask({ recurrence: { type: "monthly", day: 31 } }))).toBe("Ежемес.");
    expect(label(makeTask({ recurrence: { type: "yearly", month: 2, day: 29 } }))).toBe(
      "Ежегод.",
    );
  });

  it("formats weekly weekdays and prefixes them in English", () => {
    const task = makeTask({ recurrence: { type: "weekly", weekdays: [3, 1] } });
    setLocale("ru");
    expect(label(task)).toBe("Пн, Ср");
    setLocale("en");
    expect(label(task)).toBe("Every Mon, Wed");
  });

  it("formats a dated one-off and hides an undated one", () => {
    setLocale("ru");
    expect(
      label(makeTask({ recurrence: { type: "once", date: "2026-12-13" } })),
    ).toMatch(/13/);
    expect(label(makeTask({ recurrence: { type: "once", date: null } }))).toBe("");
  });

  it("formats a custom day interval", () => {
    setLocale("ru");
    expect(label(makeTask({ recurrence: { type: "every_n_days", days: 14 } }))).toBe(
      "Каждые 14 дн.",
    );
    setLocale("en");
    expect(label(makeTask({ recurrence: { type: "every_n_days", days: 180 } }))).toBe(
      "Every 180 d.",
    );
  });
});

describe("recurrenceIcon", () => {
  it("uses a calendar for one-offs and arrows for repeats", () => {
    expect(recurrenceIcon(makeTask({ recurrence: { type: "once", date: null } }))).toBe(
      "calendar",
    );
    expect(recurrenceIcon(makeTask({ recurrence: { type: "daily" } }))).toBe("repeat");
  });
});
