// Lightweight typed i18n: reactive locale + date helpers, no external libraries.

import { computed, ref } from "vue";
import type { Language } from "../types/domain";
import { en, type MessageKey } from "./en";
import { ru } from "./ru";

const dictionaries: Record<Language, Record<MessageKey, string>> = { en, ru };
const locale = ref<Language>("en");

export function setLocale(language: Language): void {
  locale.value = language;
  document.documentElement.lang = language;
}

export function currentLocale(): Language {
  return locale.value;
}

export function useI18n() {
  const language = computed(() => locale.value);

  const t = (key: MessageKey, params?: Record<string, string | number>): string => {
    let text = dictionaries[locale.value][key] ?? key;
    if (params) {
      for (const [name, value] of Object.entries(params)) {
        text = text.replaceAll(`{{${name}}}`, String(value));
      }
    }
    return text;
  };

  return { t, language };
}

function intlTag(): string {
  return locale.value === "ru" ? "ru-RU" : "en-US";
}

function capitalize(value: string): string {
  return value.length === 0 ? value : value[0].toUpperCase() + value.slice(1);
}

const formatterCache = new Map<string, Intl.DateTimeFormat>();

function formatter(options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const tag = intlTag();
  const key = `${tag}:${JSON.stringify(options)}`;
  let instance = formatterCache.get(key);
  if (!instance) {
    instance = new Intl.DateTimeFormat(tag, options);
    formatterCache.set(key, instance);
  }
  return instance;
}

export function parseIso(iso: string): Date {
  const [year, month, day] = iso.split("-").map(Number);
  return new Date(year, (month ?? 1) - 1, day ?? 1);
}

export function toIso(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export function todayIso(): string {
  return toIso(new Date());
}

export function addDaysIso(iso: string, days: number): string {
  const date = parseIso(iso);
  date.setDate(date.getDate() + days);
  return toIso(date);
}

/** `12 декабря, Сб` / `Sat, Dec 12`. */
export function formatLongDate(iso: string): string {
  const date = parseIso(iso);
  const weekday = capitalize(formatter({ weekday: "short" }).format(date));
  if (locale.value === "ru") {
    const dayMonth = formatter({ day: "numeric", month: "long" }).format(date);
    return `${dayMonth}, ${weekday}`;
  }
  const month = formatter({ month: "short" }).format(date);
  return `${weekday}, ${month} ${date.getDate()}`;
}

/** `18 дек.` / `Dec 18`. */
export function formatShortDate(iso: string): string {
  const date = parseIso(iso);
  return formatter({ day: "numeric", month: "short" }).format(date);
}

/** `Декабрь 2026` / `December 2026`. */
export function formatMonthYear(year: number, month: number): string {
  const label = formatter({ month: "long", year: "numeric" }).format(
    new Date(year, month - 1, 1),
  );
  return capitalize(label);
}

/** Localized long month name for pickers. */
export function formatMonthName(month: number): string {
  const label = formatter({ month: "long" }).format(new Date(2024, month - 1, 1));
  return capitalize(label);
}

export const WEEKDAY_KEYS = [
  "weekday.mon",
  "weekday.tue",
  "weekday.wed",
  "weekday.thu",
  "weekday.fri",
  "weekday.sat",
  "weekday.sun",
] as const;

export function weekdayKey(isoWeekday: number): (typeof WEEKDAY_KEYS)[number] {
  return WEEKDAY_KEYS[Math.min(6, Math.max(0, isoWeekday - 1))];
}
