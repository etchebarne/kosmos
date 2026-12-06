import type { ChatAttachment } from "@kosmos/contracts";

export type ReferenceKind = "image" | "file";

/** Where a prompt names one of its attachments, as its text holds it. */
export interface Reference {
  readonly kind: ReferenceKind;
  readonly name: string;
}

export function isImage(attachment: Pick<ChatAttachment, "mediaType">): boolean {
  return attachment.mediaType.startsWith("image/");
}

export function referenceTo(attachment: Pick<ChatAttachment, "name" | "mediaType">): Reference {
  return { kind: isImage(attachment) ? "image" : "file", name: attachment.name };
}

/**
 * How a prompt's text points at an attachment where it was put: `[Image: shot.png]`. The agent
 * matches it by name to the attachment lines that follow the text, so names in a message are unique.
 */
export function referenceText({ kind, name }: Reference): string {
  return `[${kind === "image" ? "Image" : "File"}: ${name}]`;
}

const REFERENCE = /\[(Image|File): ([^\]\n]+)\]/g;

/** The text, cut around every reference in it. */
export function parseReferences(text: string): (string | Reference)[] {
  const parts: (string | Reference)[] = [];
  let from = 0;
  for (const match of text.matchAll(REFERENCE)) {
    if (match.index > from) parts.push(text.slice(from, match.index));
    parts.push({ kind: match[1] === "Image" ? "image" : "file", name: match[2]! });
    from = match.index + match[0].length;
  }
  if (from < text.length) parts.push(text.slice(from));
  return parts;
}

/** The text cut around the references that name one of its attachments, for showing each in place. */
export function splitReferences(text: string, attachments: readonly ChatAttachment[]): (string | ChatAttachment)[] {
  const parts: (string | ChatAttachment)[] = [];
  for (const part of parseReferences(text)) {
    const attachment = typeof part === "string" ? undefined : attachments.find((candidate) => candidate.name === part.name);
    const shown = typeof part === "string" ? part : (attachment ?? referenceText(part));
    const last = parts.at(-1);
    // A reference to nothing attached stays the text it was.
    if (typeof shown === "string" && typeof last === "string") parts[parts.length - 1] = last + shown;
    else parts.push(shown);
  }
  return parts;
}

/** Names not already taken: a second `image.png` becomes `image (2).png`. */
export function uniqueNames(names: readonly string[], taken: readonly string[]): string[] {
  const used = new Set(taken);
  return names.map((name) => {
    const dot = name.lastIndexOf(".");
    const [stem, extension] = dot > 0 ? [name.slice(0, dot), name.slice(dot)] : [name, ""];
    let candidate = name;
    for (let copy = 2; used.has(candidate); copy++) candidate = `${stem} (${copy})${extension}`;
    used.add(candidate);
    return candidate;
  });
}
