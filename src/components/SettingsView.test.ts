import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import SettingsView from "./SettingsView.vue";
import { makeSettings, makeTag } from "../test/fixtures";

function mountSettings(
  overrides: Partial<ReturnType<typeof makeSettings>> = {},
  tags = [] as ReturnType<typeof makeTag>[],
) {
  return mount(SettingsView, {
    props: {
      settings: makeSettings(overrides),
      warnings: [],
      dataFolder: "C:\\Users\\test\\AppData\\Roaming\\DayLedge",
      tags,
    },
  });
}

function buttonByText(wrapper: ReturnType<typeof mountSettings>, text: string) {
  const button = wrapper.findAll("button").find((item) => item.text() === text);
  if (!button) throw new Error(`button ${text} not found`);
  return button;
}

describe("SettingsView", () => {
  it("emits partial patches instead of the whole settings object", async () => {
    const wrapper = mountSettings();
    await buttonByText(wrapper, "English").trigger("click");
    expect(wrapper.emitted("patch")?.[0]).toEqual([{ language: "en" }]);

    await buttonByText(wrapper, "Тёмная").trigger("click");
    expect(wrapper.emitted("patch")?.[1]).toEqual([{ theme: "dark" }]);

    await buttonByText(wrapper, "Сплошной").trigger("click");
    expect(wrapper.emitted("patch")?.[2]).toEqual([{ backdrop: "solid" }]);

    await buttonByText(wrapper, "Обычное окно").trigger("click");
    expect(wrapper.emitted("patch")?.[3]).toEqual([{ window_mode: "standard" }]);
  });

  it("emits toggles, rollover and action events", async () => {
    const wrapper = mountSettings();
    const switches = wrapper.findAll('[role="switch"]');
    await switches[0].trigger("click");
    expect(wrapper.emitted("patch")?.[0]).toEqual([{ always_on_top: false }]);

    await wrapper.get("select").setValue("4");
    expect(wrapper.emitted("patch")?.[1]).toEqual([{ day_start_hour: 4 }]);

    await buttonByText(wrapper, "Открыть папку").trigger("click");
    await wrapper.get('[aria-label="Назад"]').trigger("click");

    expect(wrapper.emitted("openFolder")).toHaveLength(1);
    expect(wrapper.emitted("back")).toHaveLength(1);
  });

  it("edits and adds tags", async () => {
    const tag = makeTag();
    const wrapper = mountSettings({}, [tag]);
    expect(wrapper.text()).toContain("Дом");

    const name = wrapper.get(".tag-row .tag-name");
    await name.setValue("Семья");
    await name.trigger("change");
    expect(wrapper.emitted("updateTag")?.[0]).toEqual([
      { id: tag.id, name: "Семья" },
    ]);

    const selects = wrapper.findAll(".tag-row .tag-select");
    await selects[0].setValue("heart");
    expect(wrapper.emitted("updateTag")?.at(-1)).toEqual([
      { id: tag.id, icon: "heart" },
    ]);
    await selects[1].setValue("green");
    expect(wrapper.emitted("updateTag")?.at(-1)).toEqual([
      { id: tag.id, color: "green" },
    ]);

    await wrapper.get('[aria-label="Удалить тег"]').trigger("click");
    expect(wrapper.emitted("deleteTag")).toBeUndefined();
    await wrapper.get('[aria-label="Подтвердить удаление тега"]').trigger("click");
    expect(wrapper.emitted("deleteTag")?.[0]).toEqual([tag.id]);

    await wrapper.get(".tag-add .tag-name").setValue("Новый");
    await buttonByText(wrapper, "Добавить").trigger("click");
    expect(wrapper.emitted("createTag")?.[0]).toEqual(["Новый", "tag", "gray"]);
  });

  it("shows warnings and the data folder", () => {
    const wrapper = mount(SettingsView, {
      props: {
        settings: makeSettings(),
        warnings: ["mica unavailable"],
        dataFolder: "C:\\data",
      },
    });
    expect(wrapper.text()).toContain("Предупреждения");
    expect(wrapper.text()).toContain("mica unavailable");
    expect(wrapper.text()).toContain("C:\\data");
  });
});
