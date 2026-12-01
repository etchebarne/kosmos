import { describe, expect, test } from "vitest";
import { hexToHsv, hexToOklch, hsvToHex, isHexColor, oklchToHex } from "../src/renderer/lib/color-space.ts";
import { neutralScale, themePalette } from "../src/renderer/lib/palette.ts";

const colors = (background: string, accent: string) => ({ background, accent, surface: null, text: null, border: null });

describe("color space", () => {
  test.each(["#000000", "#ffffff", "#050506", "#3b9eff", "#ff7a45", "#9a5b00"])("%s survives OKLCH and HSV", (hex) => {
    expect(oklchToHex(hexToOklch(hex))).toBe(hex);
    expect(hsvToHex(hexToHsv(hex))).toBe(hex);
  });

  test("pulls colors outside sRGB back in by chroma, keeping them valid", () => {
    expect(isHexColor(oklchToHex({ l: 0.6, c: 0.37, h: 150 }))).toBe(true);
    expect(isHexColor(oklchToHex({ l: 1.4, c: 0.2, h: 30 }))).toBe(true);
  });
});

describe("neutral scale", () => {
  test.each([
    ["dark", "#050506", 0],
    ["dark", "#13111b", 0],
    ["light", "#f9f9fb", 1],
    ["light", "#faf8f2", 1],
  ] as const)("puts the %s background %s exactly where the theme paints it", (mode, background, step) => {
    const scale = neutralScale(background, mode);
    expect(scale).toHaveLength(12);
    expect(scale[step]).toBe(background);
    expect(scale.every(isHexColor)).toBe(true);
  });

  test("runs from the background toward the text in a dark theme", () => {
    const lightness = neutralScale("#0a111c", "dark").map((hex) => hexToOklch(hex).l);
    expect(lightness).toEqual([...lightness].sort((a, b) => a - b));
  });

  test("runs from the background toward the text in a light theme", () => {
    const lightness = neutralScale("#f3f7fb", "light").slice(1).map((hex) => hexToOklch(hex).l);
    expect(lightness).toEqual([...lightness].sort((a, b) => b - a));
  });
});

describe("theme palette", () => {
  test("gives bright accents dark text and dark accents white text", () => {
    expect(themePalette(colors("#050506", "#ffc53d"), "dark")["--hue-contrast"]).not.toBe("#ffffff");
    expect(themePalette(colors("#050506", "#ededef"), "dark")["--hue-contrast"]).not.toBe("#ffffff");
    expect(themePalette(colors("#f9f9fb", "#0d74ce"), "light")["--hue-contrast"]).toBe("#ffffff");
  });

  test("applies overrides over what it derived, and only those it was given", () => {
    const derived = themePalette(colors("#050506", "#3b9eff"), "dark");
    expect(derived["--card"]).toBeUndefined();
    const overridden = themePalette({ ...colors("#050506", "#3b9eff"), surface: "#222222", text: "#eeeeee", border: "#333333" }, "dark");
    expect(overridden["--card"]).toBe("#222222");
    expect(overridden["--neutral-12"]).toBe("#eeeeee");
    expect(overridden["--border"]).toBe("#333333");
  });
});
