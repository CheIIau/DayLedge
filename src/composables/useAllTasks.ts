import { ref } from "vue";
import { getAllTasks } from "../api/commands";
import type { Task } from "../types/domain";
import { useI18n } from "../i18n";
import { errorMessage } from "../utils/errors";

/** Template list for the All Tasks view. */
export function useAllTasks(hiddenTaskIds: Set<string>) {
  const { t } = useI18n();
  const allTasks = ref<Task[]>([]);
  const allLoading = ref(false);
  const allError = ref<string | null>(null);
  let allSeq = 0;

  async function loadAllTasks(showLoading = true): Promise<void> {
    const token = ++allSeq;
    if (showLoading) allLoading.value = true;
    try {
      const tasks = await getAllTasks();
      if (token !== allSeq) return;
      allTasks.value = hiddenTaskIds.size
        ? tasks.filter((task) => !hiddenTaskIds.has(task.id))
        : tasks;
      allError.value = null;
    } catch (value) {
      if (token === allSeq) {
        allError.value = errorMessage(value, t("error.load"));
      }
    } finally {
      if (token === allSeq) allLoading.value = false;
    }
  }

  return { allTasks, allLoading, allError, loadAllTasks };
}
