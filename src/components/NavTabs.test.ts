import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import NavTabs from "./NavTabs.vue";

describe("NavTabs", () => {
  it("marks the active tab and shows the remaining badge", () => {
    const wrapper = mount(NavTabs, {
      props: { active: "today", todayRemaining: 3 },
    });
    expect(wrapper.get('[role="tab"][aria-selected="true"]').text()).toContain("Сегодня");
    expect(wrapper.text()).toContain("3");
  });

  it("emits view changes and standard window actions", async () => {
    const wrapper = mount(NavTabs, {
      props: {
        active: "today",
        todayRemaining: 0,
        showWindowActions: true,
        pinned: false,
      },
    });
    const tabs = wrapper.findAll('[role="tab"]');
    await tabs[1].trigger("click");
    expect(wrapper.emitted("change")?.[0]).toEqual(["tomorrow"]);
    await tabs[2].trigger("click");
    expect(wrapper.emitted("change")?.[1]).toEqual(["calendar"]);

    await wrapper.get('[aria-label="Поверх всех окон"]').trigger("click");
    await wrapper.get('[aria-label="Настройки"]').trigger("click");
    expect(wrapper.emitted("togglePin")).toHaveLength(1);
    expect(wrapper.emitted("settings")).toHaveLength(1);
  });
});
