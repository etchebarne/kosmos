import type { ChatAttachment } from "@kosmos/contracts";
import { isImage, parseReferences } from "../lib/attachment-reference.ts";
import { create } from "zustand";
import { createJSONStorage, persist, type StateStorage } from "zustand/middleware";

/** The draft of a thread not started yet, in the tab that will start it. */
export function newThreadDraft(tabId: string): string {
  return `new:${tabId}`;
}

/** Drafts are written this long after the last keystroke, not on every one. */
const SAVE_DELAY_MS = 300;

export interface DraftAttachment extends ChatAttachment {
  /** An object URL for images, to show before sending. */
  readonly previewUrl: string | null;
  /** Bytes, when the file came from this window. */
  readonly size: number | null;
  /**
   * Put in the text as a reference. A file then goes with the message only while that reference is
   * still there; an image stays on the shelf above the text either way, until it's removed there.
   */
  readonly inline: boolean;
}

export interface Draft {
  readonly text: string;
  readonly attachments: readonly DraftAttachment[];
}

const EMPTY: Draft = { text: "", attachments: [] };

interface DraftsState {
  /** What's typed but not sent, per thread, so switching threads or restarting loses nothing. */
  readonly drafts: Readonly<Record<string, Draft>>;
  setText(key: string, text: string): void;
  attach(key: string, attachments: readonly DraftAttachment[]): void;
  detach(key: string, path: string): void;
  /** Drops what was taken out of the text, kept until then so an undo brings it back. */
  prune(key: string): void;
  clear(key: string): void;
  restore(key: string, draft: Draft): void;
}

export const useDrafts = create<DraftsState>()(
  persist(
    (set, get) => {
      const update = (key: string, change: (draft: Draft) => Draft) => set({ drafts: withDraft(get().drafts, key, change(get().drafts[key] ?? EMPTY)) });
      return {
        drafts: {},
        setText: (key, text) => update(key, (draft) => ({ ...draft, text })),
        attach: (key, attachments) => update(key, (draft) => ({ ...draft, attachments: [...draft.attachments, ...attachments] })),
        prune: (key) => update(key, (draft) => ({ ...draft, attachments: sentAttachments(draft) })),
        detach: (key, path) => update(key, (draft) => ({ ...draft, attachments: draft.attachments.filter((attachment) => attachment.path !== path) })),
        clear: (key) => update(key, () => EMPTY),
        restore: (key, draft) => update(key, () => draft),
      };
    },
    {
      name: "kosmos:drafts",
      version: 1,
      storage: createJSONStorage(() => delayedStorage(localStorage, SAVE_DELAY_MS)),
      // A preview is an object URL, which dies with the window that made it.
      partialize: (state) => ({ drafts: mapValues(state.drafts, (draft) => ({ ...draft, attachments: draft.attachments.map((attachment) => ({ ...attachment, previewUrl: null })) })) }),
    },
  ),
);

/** A sent message back as a draft, its attachments in the text where it named them. */
export function draftOf(message: Pick<Draft, "text"> & { readonly attachments: readonly ChatAttachment[] }): Draft {
  const named = referencedNames(message.text);
  return { text: message.text, attachments: message.attachments.map((attachment) => ({ ...attachment, previewUrl: null, size: null, inline: named.has(attachment.name) })) };
}

/** What the draft would send: everything attached, less the files put in the text and taken out of it again. */
export function sentAttachments(draft: Draft): DraftAttachment[] {
  const named = referencedNames(draft.text);
  return draft.attachments.filter((attachment) => isImage(attachment) || !attachment.inline || named.has(attachment.name));
}

/** What sits on the shelf above the text: every image, and files that aren't in it. */
export function shelvedAttachments(draft: Draft): DraftAttachment[] {
  return draft.attachments.filter((attachment) => isImage(attachment) || !attachment.inline);
}

function referencedNames(text: string): Set<string> {
  return new Set(parseReferences(text).flatMap((part) => (typeof part === "string" ? [] : [part.name])));
}

/** Empty drafts aren't kept, so the store holds only threads with something waiting. */
function withDraft(drafts: Readonly<Record<string, Draft>>, key: string, draft: Draft): Record<string, Draft> {
  const { [key]: _replaced, ...others } = drafts;
  return draft.text === "" && draft.attachments.length === 0 ? others : { ...others, [key]: draft };
}

function mapValues<Value, Mapped>(record: Readonly<Record<string, Value>>, map: (value: Value) => Mapped): Record<string, Mapped> {
  return Object.fromEntries(Object.entries(record).map(([key, value]) => [key, map(value)]));
}

/** Storage whose writes wait for a pause, and still land if the window closes first. */
function delayedStorage(storage: Storage, delayMs: number): StateStorage {
  const waiting = new Map<string, string>();
  let timer: ReturnType<typeof setTimeout> | null = null;
  const write = () => {
    timer = null;
    for (const [name, value] of waiting) storage.setItem(name, value);
    waiting.clear();
  };
  window.addEventListener("pagehide", write);
  return {
    getItem: (name) => waiting.get(name) ?? storage.getItem(name),
    setItem(name, value) {
      waiting.set(name, value);
      if (timer) clearTimeout(timer);
      timer = setTimeout(write, delayMs);
    },
    removeItem(name) {
      waiting.delete(name);
      storage.removeItem(name);
    },
  };
}

export function useDraft(key: string): Draft {
  return useDrafts((state) => state.drafts[key] ?? EMPTY);
}
