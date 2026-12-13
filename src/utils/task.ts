import type { Task } from "../types/domain";
import type { MessageKey } from "../i18n/en";
import { formatShortDate, weekdayKey } from "../i18n";

type Translate = (key: MessageKey, params?: Record<string, string | number>) => string;

/** Human-readable recurrence label used in rows and the All Tasks view. */
export function recurrenceLabel(task: Task, t: Translate): string {
  const rule = task.recurrence;
  switch (rule.type) {
    case "once":
      return rule.date ? formatShortDate(rule.date) : "";
    case "daily":
      return t("recurrence.dailyShort");
    case "weekly": {
      const days = [...rule.weekdays].sort((a, b) => a - b);
      return t("recurrence.everyWeekdays", {
        days: days.map((day) => t(weekdayKey(day))).join(", "),
      });
    }
    case "monthly":
      return t("recurrence.monthlyShort");
    case "yearly":
      return t("recurrence.yearlyShort");
    case "every_n_days":
      return t("recurrence.everyDaysShort", { count: rule.days });
  }
}

/** Icons match the badge meaning: a one-off date is a calendar, repeats are arrows. */
export function recurrenceIcon(task: Task): "calendar" | "repeat" {
  return task.recurrence.type === "once" ? "calendar" : "repeat";
}
