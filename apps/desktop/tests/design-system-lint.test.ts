import { readFileSync } from "node:fs";
import { describe, expect, test } from "vitest";
import { type Check, colorTokensIn, DESIGN_SYSTEM_CHECKS } from "../lint/design-system-checks.ts";
import { candidateClasses, utilityOf } from "../lint/utility-classes.ts";

const colorTokens = colorTokensIn(readFileSync(new URL("../src/renderer/index.css", import.meta.url), "utf8"));

/** The rules a string breaks, as the plugin would report them. */
function brokenRules(text: string): string[] {
  const broken = new Set<string>();
  for (const word of candidateClasses(text)) {
    for (const [rule, check] of Object.entries(DESIGN_SYSTEM_CHECKS) as [string, Check][]) {
      if (check(word, utilityOf(word), { colorTokens })) broken.add(rule);
    }
  }
  return [...broken];
}

describe("utility classes", () => {
  test.each([
    ["hover:bg-accent", "bg-accent"],
    ["data-[state=open]:text-foreground", "text-foreground"],
    ["[&_svg:not([class*='size-'])]:size-3", "size-3"],
    ["dark:group-data-[variant=line]/tabs-list:data-active:bg-transparent", "bg-transparent"],
    ["!text-sm", "text-sm"],
    ["-translate-x-[3px]", "translate-x-[3px]"],
    ["[--stripe:2px]", "[--stripe:2px]"],
  ])("%s applies %s", (className, utility) => {
    expect(utilityOf(className)).toBe(utility);
  });
});

describe("design system checks", () => {
  test("reads the semantic colors from the theme, without the palette reset", () => {
    expect(colorTokens.has("muted-foreground")).toBe(true);
    expect(colorTokens.has("faint-foreground")).toBe(true);
    expect(colorTokens.has("*")).toBe(false);
  });

  test.each([
    "bg-background text-foreground hover:bg-accent",
    "text-sm/6 text-label text-caption",
    "bg-destructive/15 bg-foreground/5 focus-visible:ring-ring/50",
    "rounded-md rounded-t-lg depth-well tone-fill shadow-drop-sm shadow-none",
    "h-[calc(100%-1px)] min-w-[calc(var(--spacing)*2)] [--stripe:2px] translate-y-[calc(-50%-2px)]",
    "[--tint:var(--destructive)] bg-transparent text-current",
    "On pace for 80% — limit reached at #3",
  ])("%s keeps to the system", (text) => {
    expect(brokenRules(text)).toEqual([]);
  });

  test.each([
    ["bg-white", "no-default-palette"],
    ["hover:text-red-500/50", "no-default-palette"],
    ["bg-black/10", "no-default-palette"],
    ["from-[#ff0000]", "no-raw-color"],
    ["bg-[color-mix(in_oklab,var(--warning),white_30%)]", "no-raw-color"],
    ["border-[var(--neutral-a6)]", "no-raw-color"],
    ["border-[white]", "no-raw-color"],
    ["linear-gradient(to right, #fff, transparent)", "no-raw-color"],
    ["0 0 14px color-mix(in oklab, red 45%, transparent)", "no-raw-color"],
    ["text-[13px]", "no-arbitrary-font-size"],
    ["text-[0.8em]", "no-arbitrary-font-size"],
    ["rounded-[5px]", "no-arbitrary-radius"],
    ["data-[size=sm]:rounded-[min(var(--radius-md),10px)]", "no-arbitrary-radius"],
    ["shadow-[var(--drop-sm)]", "no-arbitrary-shadow"],
    ["text-muted-foreground/60", "no-faded-text"],
    ["bg-foreground/[0.07]", "no-arbitrary-opacity"],
    ["h-[22px]", "no-arbitrary-spacing"],
    ["-mt-[3px]", "no-arbitrary-spacing"],
  ])("%s breaks %s", (text, rule) => {
    expect(brokenRules(text)).toContain(rule);
  });

  test("points spacing at the scale step that matches", () => {
    expect(DESIGN_SYSTEM_CHECKS["no-arbitrary-spacing"]?.("h-[22px]", "h-[22px]", { colorTokens })).toContain("h-5.5");
  });
});
