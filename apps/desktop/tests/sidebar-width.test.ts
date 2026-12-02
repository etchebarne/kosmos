import { describe, expect, test } from "vitest";
import { clampSidebarWidth, collapsesAt, maxSidebarWidth, MIN_SIDEBAR_WIDTH } from "../src/renderer/components/sidebar/sidebar-width.ts";

describe("sidebar width", () => {
  test("leaves the main area at least 640px, but never drops below the minimum", () => {
    expect(maxSidebarWidth(1400)).toBe(760);
    expect(maxSidebarWidth(700)).toBe(MIN_SIDEBAR_WIDTH);
    expect(clampSidebarWidth(1000, 1400)).toBe(760);
    expect(clampSidebarWidth(100, 1400)).toBe(MIN_SIDEBAR_WIDTH);
    expect(clampSidebarWidth(300, 1400)).toBe(300);
  });

  test("hides only when dragged below a quarter of the minimum", () => {
    expect(collapsesAt(MIN_SIDEBAR_WIDTH * 0.25)).toBe(false);
    expect(collapsesAt(MIN_SIDEBAR_WIDTH * 0.25 - 1)).toBe(true);
    expect(collapsesAt(150)).toBe(false);
  });
});
