import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { nextTick } from "vue";
import AppContextMenu from "./AppContextMenu.vue";
import { makeTask } from "../test/fixtures";

function mountMenu(overrides: Record<string, unknown> = {}) {
  const menu = { task: makeTask({ title: "Задача" }), x: 20, y: 30 };
  return mount(AppContextMenu, {
    attachTo: document.body,
    props: {
      menu,
      busy: false,
      canMoveToTomorrow: true,
      canMoveToToday: false,
      canSkipToday: true,
      canTogglePriority: true,
      ...overrides,
    },
  });
}

describe("AppContextMenu", () => {
  it("focuses the first enabled item when it opens", async () => {
    const wrapper = mountMenu();
    await nextTick();
    expect(document.activeElement?.textContent).toContain("Изменить задачу");
    wrapper.unmount();
  });

  it("refocuses on a later menu update", async () => {
    const wrapper = mountMenu();
    await nextTick();
    (wrapper.get(".context-item.is-danger").element as HTMLElement).focus();
    expect(document.activeElement?.textContent).toContain("Удалить задачу");

    await wrapper.setProps({
      menu: { task: makeTask(), x: 40, y: 50 },
    });
    await nextTick();
    await nextTick();
    expect(document.activeElement?.textContent).toContain("Изменить задачу");
    wrapper.unmount();
  });

  it("emits the selected action and keeps Tab inside the menu", async () => {
    const wrapper = mountMenu();
    await nextTick();
    const items = wrapper.findAll(".context-item");
    await items[0].trigger("click");
    expect(wrapper.emitted("edit")).toHaveLength(1);

    const last = items[items.length - 1];
    (last.element as HTMLElement).focus();
    await last.trigger("keydown", { key: "Tab" });
    expect(document.activeElement?.textContent).toContain("Изменить задачу");
    wrapper.unmount();
  });
});
