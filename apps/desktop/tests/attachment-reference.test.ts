import { describe, expect, test } from "vitest";
import { parseReferences, referenceText, referenceTo, splitReferences, uniqueNames } from "../src/renderer/lib/attachment-reference.ts";

const image = { name: "shot.png", mediaType: "image/png", path: "/a/shot.png" };
const notes = { name: "notes.txt", mediaType: "text/plain", path: "/a/notes.txt" };

describe("attachment references", () => {
  test("say whether they point at an image or a file", () => {
    expect(referenceText(referenceTo(image))).toBe("[Image: shot.png]");
    expect(referenceText(referenceTo(notes))).toBe("[File: notes.txt]");
  });

  test("read back from text exactly as they were written", () => {
    const text = `see ${referenceText(referenceTo(image))}\nand ${referenceText(referenceTo(notes))}`;
    expect(parseReferences(text)).toEqual(["see ", { kind: "image", name: "shot.png" }, "\nand ", { kind: "file", name: "notes.txt" }]);
    expect(parseReferences("no [Link: here] [Image: ]")).toEqual(["no [Link: here] [Image: ]"]);
  });

  test("a name already in the message gets a number, before its extension", () => {
    expect(uniqueNames(["image.png", "image.png", "README"], ["image.png", "README"])).toEqual(["image (2).png", "image (3).png", "README (2)"]);
  });

  test("split a message around the attachments it names, and leave the rest as text", () => {
    expect(splitReferences("see [Image: shot.png] and [Image: gone.png]!", [image])).toEqual(["see ", image, " and [Image: gone.png]!"]);
    expect(splitReferences("[File: notes.txt]", [notes])).toEqual([notes]);
  });
});
