import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import ToggleSwitch from "./ToggleSwitch.vue";

describe("ToggleSwitch", () => {
  it("exposes switch semantics and toggles", async () => {
    const wrapper = mount(ToggleSwitch, {
      props: { checked: false, label: "Always on top" },
    });
    const button = wrapper.get('[role="switch"]');
    expect(button.attributes("aria-checked")).toBe("false");
    await button.trigger("click");
    expect(wrapper.emitted("toggle")).toHaveLength(1);
  });

  it("does not emit while disabled", async () => {
    const wrapper = mount(ToggleSwitch, {
      props: { checked: true, label: "Disabled", disabled: true },
    });
    await wrapper.get('[role="switch"]').trigger("click");
    expect(wrapper.emitted("toggle")).toBeUndefined();
  });
});
