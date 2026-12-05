import { readFile } from "node:fs/promises";
import type { ChatAttachment } from "@kosmos/contracts";

/** The image types every agent's model takes as a picture; anything else is handed over as a file to read. */
const INLINE_IMAGE_TYPES: ReadonlySet<string> = new Set(["image/png", "image/jpeg", "image/gif", "image/webp"]);

/** Bigger than this, an image is passed as a path like any other file. */
const MAX_INLINE_IMAGE_BYTES = 5 * 1024 * 1024;

export interface InlineImage {
  readonly mediaType: string;
  /** Base64. */
  readonly data: string;
}

export interface PromptParts {
  /** The user's text, followed by where each attached file is saved. */
  readonly text: string;
  readonly images: readonly InlineImage[];
}

/**
 * Splits a message into what every agent can take: text, and images as data. Every attachment is
 * also named with its path in the text, so the agent can open it with its own tools.
 */
export async function promptParts(text: string, attachments: readonly ChatAttachment[], inlineImages: boolean): Promise<PromptParts> {
  const images = inlineImages ? await Promise.all(attachments.filter(isInlineImage).map(readInlineImage)) : [];
  return {
    text: [text, ...attachments.map(attachmentLine)].filter(Boolean).join("\n"),
    images: images.filter((image): image is InlineImage => image !== null),
  };
}

function isInlineImage(attachment: ChatAttachment): boolean {
  return INLINE_IMAGE_TYPES.has(attachment.mediaType);
}

async function readInlineImage(attachment: ChatAttachment): Promise<InlineImage | null> {
  const bytes = await readFile(attachment.path).catch(() => null);
  if (!bytes || bytes.length > MAX_INLINE_IMAGE_BYTES) return null;
  return { mediaType: attachment.mediaType, data: bytes.toString("base64") };
}

export function attachmentLine(attachment: ChatAttachment): string {
  const what = attachment.mediaType.startsWith("image/") ? "image" : "file";
  return `[Attached ${what} "${attachment.name}" is saved at: ${attachment.path}]`;
}

const ATTACHMENT_LINE = /^\[Attached (image|file) "(.*)" is saved at: (.*)\]$/;

/** Undoes `promptParts` on a prompt read back from history: the typed text, and what was attached. */
export function splitAttachmentLines(prompt: string): { text: string; attachments: ChatAttachment[] } {
  const attachments: ChatAttachment[] = [];
  const lines = prompt.split("\n");
  while (lines.length > 0) {
    const match = ATTACHMENT_LINE.exec(lines.at(-1)!);
    if (!match) break;
    attachments.unshift({ name: match[2]!, mediaType: match[1] === "image" ? "image/*" : "application/octet-stream", path: match[3]! });
    lines.pop();
  }
  return { text: lines.join("\n"), attachments };
}
