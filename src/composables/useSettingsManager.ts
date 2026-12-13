import { computed, ref, toRaw, type Ref } from "vue";
import { getDay, getSnapshot, updateSettings } from "../api/commands";
import type {
  AppSnapshot,
  DayView,
  ResolvedTheme,
  Settings,
  SettingsPatch,
} from "../types/domain";
import type { MainView } from "../types/ui";
import { addDaysIso, setLocale, useI18n } from "../i18n";
import { errorMessage } from "../utils/errors";

interface SettingsManagerOptions {
  snapshot: Ref<AppSnapshot | null>;
  confirmedSettings: Ref<Settings | null>;
  theme: Ref<ResolvedTheme>;
  backdropActive: Ref<boolean>;
  warnings: Ref<string[]>;
  error: Ref<string | null>;
  refreshError: Ref<string | null>;
  today: Ref<string>;
  selectedDate: Ref<string>;
  view: Ref<MainView>;
  todayView: Ref<DayView | null>;
  tomorrowView: Ref<DayView | null>;
  applySnapshot: (snap: AppSnapshot, options?: { forceSettings?: boolean }) => void;
  syncDate: (iso: string) => void;
  filterDay: (day: DayView | null) => DayView | null;
  loadCalendar: (showLoading?: boolean) => Promise<void>;
  loadAllTasks: (showLoading?: boolean) => Promise<void>;
  markDataChanged: () => void;
  markSettingsChanged: () => void;
}

/** Serializes optimistic settings patches and reconciles backend side effects. */
export function useSettingsManager(options: SettingsManagerOptions) {
  const { t } = useI18n();
  const pendingPatches = ref<SettingsPatch[]>([]);
  const settingsBusy = computed(() => pendingPatches.value.length > 0);
  let settingsQueue: Promise<void> = Promise.resolve();

  function mergePatches(base: Settings, patches: SettingsPatch[]): Settings {
    let merged = { ...base };
    for (const patch of patches) {
      merged = { ...merged, ...patch };
    }
    return merged;
  }

  function refreshOptimisticSettings(): void {
    if (!options.confirmedSettings.value) return;
    const merged = mergePatches(
      options.confirmedSettings.value,
      pendingPatches.value,
    );
    if (options.snapshot.value) options.snapshot.value.settings = merged;
    setLocale(merged.language);
  }

  function removePendingPatch(patch: SettingsPatch): void {
    const raw = toRaw(patch);
    pendingPatches.value = pendingPatches.value.filter(
      (item) => toRaw(item) !== raw,
    );
  }

  async function reloadAfterFailedPatch(): Promise<void> {
    try {
      const snap = await getSnapshot();
      options.applySnapshot(snap, { forceSettings: true });
      refreshOptimisticSettings();
      options.todayView.value = options.filterDay(await getDay(snap.today));
      options.tomorrowView.value = options.filterDay(
        await getDay(addDaysIso(snap.today, 1)),
      );
      if (options.view.value === "calendar") await options.loadCalendar();
      else if (options.view.value === "all") await options.loadAllTasks(false);
    } catch (value) {
      options.refreshError.value = errorMessage(value, t("error.load"));
      if (options.confirmedSettings.value && options.snapshot.value) {
        options.snapshot.value.settings = mergePatches(
          options.confirmedSettings.value,
          pendingPatches.value,
        );
        setLocale(options.snapshot.value.settings.language);
      }
    }
  }

  function queueSettingsPatch(patch: SettingsPatch): void {
    pendingPatches.value.push(patch);
    options.markDataChanged();
    options.markSettingsChanged();
    refreshOptimisticSettings();

    settingsQueue = settingsQueue
      .then(async () => {
        const previousDayStart = options.confirmedSettings.value?.day_start_hour;
        const previousToday = options.today.value;
        try {
          const result = await updateSettings(patch);
          options.confirmedSettings.value = result.settings;
          removePendingPatch(patch);
          options.markSettingsChanged();
          refreshOptimisticSettings();
          options.theme.value = result.theme;
          options.backdropActive.value = result.backdrop_active;
          if (result.warnings.length > 0) {
            options.warnings.value = [
              ...new Set([...options.warnings.value, ...result.warnings]),
            ];
          }
          if (result.settings.day_start_hour !== previousDayStart) {
            try {
              const snap = await getSnapshot();
              options.applySnapshot(snap, { forceSettings: true });
              refreshOptimisticSettings();
              if (options.selectedDate.value === previousToday) {
                options.syncDate(snap.today);
              }
              options.todayView.value = options.filterDay(
                await getDay(snap.today),
              );
              options.tomorrowView.value = options.filterDay(
                await getDay(addDaysIso(snap.today, 1)),
              );
              if (options.view.value === "calendar") await options.loadCalendar();
              else if (options.view.value === "all") {
                await options.loadAllTasks(false);
              }
            } catch (value) {
              options.refreshError.value = errorMessage(value, t("error.load"));
            }
          }
        } catch (value) {
          options.error.value = errorMessage(value, t("error.save"));
          removePendingPatch(patch);
          await reloadAfterFailedPatch();
        }
      })
      .catch(() => {
        /* keep the settings queue alive */
      })
      .finally(() => {
        removePendingPatch(patch);
        if (pendingPatches.value.length === 0) {
          settingsQueue = Promise.resolve();
        }
      });
  }

  return {
    settingsBusy,
    queueSettingsPatch,
    refreshOptimisticSettings,
  };
}
