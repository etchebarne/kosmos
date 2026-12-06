import { describe, expect, test } from "vitest";
import { promptText, promptValue } from "../src/renderer/components/composer/prompt-editor.ts";

describe("prompt editor", () => {
  test("a draft's references become chips and write back as the same text", () => {
    const text = "check [Image: shot (2).png] and [File: notes.txt]\nthen [Link: not a chip]";
    const value = promptValue(text);
    expect(value.filter((part) => typeof part !== "string")).toMatchObject([
      { type: "image", value: "shot (2).png", label: "shot (2).png" },
      { type: "file", value: "notes.txt", label: "notes.txt" },
    ]);
    expect(promptText(value)).toBe(text);
  });
});
