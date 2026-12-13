import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import CompactPill from "./CompactPill.vue";

describe("CompactPill", () => {
  it("shows progress and emits expand", async () => {
    const wrapper = mount(CompactPill, { props: { done: 2, total: 5 } });
    expect(wrapper.text()).toContain("2/5");
    expect(wrapper.text()).toContain("готово");
    await wrapper.get('[aria-label="Развернуть"]').trigger("click");
    expect(wrapper.emitted("expand")).toHaveLength(1);
  });
});
