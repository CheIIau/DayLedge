import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import TitleBar from "./TitleBar.vue";

describe("TitleBar", () => {
  it("renders progress and window actions", async () => {
    const wrapper = mount(TitleBar, {
      props: { done: 2, total: 5, pinned: true },
    });
    expect(wrapper.text()).toContain("DayLedge");
    expect(wrapper.text()).toContain("2 / 5");

    const pin = wrapper.get('[aria-label="Поверх всех окон"]');
    expect(pin.classes()).toContain("is-active");

    await pin.trigger("click");
    await wrapper.get('[aria-label="Свернуть в виджет"]').trigger("click");
    await wrapper.get('[aria-label="Настройки"]').trigger("click");
    await wrapper.get('[aria-label="Скрыть в трей"]').trigger("click");

    expect(wrapper.emitted("togglePin")).toHaveLength(1);
    expect(wrapper.emitted("collapse")).toHaveLength(1);
    expect(wrapper.emitted("settings")).toHaveLength(1);
    expect(wrapper.emitted("close")).toHaveLength(1);
  });
});
