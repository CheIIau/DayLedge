import { describe, expect, it } from "vitest";
import { accentForeground, accentHover, defaultAccent } from "./accent";

describe("accent helpers", () => {
  it("picks a readable foreground for light and dark accents", () => {
    expect(accentForeground("#60cdff")).toBe("#000000");
    expect(accentForeground("#0067c0")).toBe("#ffffff");
    expect(accentForeground("#c42b1c")).toBe("#ffffff");
    expect(accentForeground("not-a-color")).toBe("#000000");
  });

  it("exposes theme defaults and a brightened hover color", () => {
    expect(defaultAccent("dark")).toBe("#60cdff");
    expect(defaultAccent("light")).toBe("#0067c0");
    expect(accentHover("#4cc2ff")).toContain("#4cc2ff");
  });
});
