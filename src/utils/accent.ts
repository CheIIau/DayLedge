import type { MessageKey } from "../i18n/en";

/** Six Fluent-friendly accent presets plus the theme default. */
export const ACCENT_PRESETS: ReadonlyArray<{ value: string; label: MessageKey }> = [
  { value: "#4cc2ff", label: "settings.accentBlue" },
  { value: "#4dd6c1", label: "settings.accentTeal" },
  { value: "#6ccb5f", label: "settings.accentGreen" },
  { value: "#f7d64a", label: "settings.accentAmber" },
  { value: "#ff99a4", label: "settings.accentRose" },
  { value: "#b99cff", label: "settings.accentViolet" },
];

const DEFAULT_DARK = "#60cdff";
const DEFAULT_LIGHT = "#0067c0";

/** Accent used by the theme when no custom value is stored. */
export function defaultAccent(theme: "dark" | "light"): string {
  return theme === "light" ? DEFAULT_LIGHT : DEFAULT_DARK;
}

/** Black or white, whichever reads better on the supplied accent. */
export function accentForeground(color: string): "#000000" | "#ffffff" {
  const match = /^#([0-9a-f]{6})$/i.exec(color.trim());
  if (!match) return "#000000";
  const value = Number.parseInt(match[1], 16);
  const channels = [(value >> 16) & 0xff, (value >> 8) & 0xff, value & 0xff].map(
    (channel) => {
      const normalized = channel / 255;
      return normalized <= 0.04045
        ? normalized / 12.92
        : ((normalized + 0.055) / 1.055) ** 2.4;
    },
  );
  const luminance =
    0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
  return luminance > 0.179 ? "#000000" : "#ffffff";
}

/** Accent hover stays in the same hue and gets a touch brighter. */
export function accentHover(color: string): string {
  return `color-mix(in srgb, ${color} 86%, white)`;
}
