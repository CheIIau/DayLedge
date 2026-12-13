import { afterEach, beforeEach } from "vitest";
import { setLocale } from "../i18n";

beforeEach(() => {
  setLocale("ru");
  document.documentElement.dataset.theme = "dark";
  document.documentElement.dataset.backdrop = "solid";
  document.documentElement.dataset.mode = "widget";
});

afterEach(() => {
  document.body.innerHTML = "";
});
