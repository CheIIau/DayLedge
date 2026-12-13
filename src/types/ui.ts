export type MainView = "today" | "tomorrow" | "calendar" | "all";

export interface ContextMenuState {
  task: import("./domain").Task;
  x: number;
  y: number;
}
