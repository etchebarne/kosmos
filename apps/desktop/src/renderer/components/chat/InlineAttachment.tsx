import { FileText, Image } from "lucide-react";
import type { ReferenceKind } from "../../lib/attachment-reference.ts";
import { formatFileSize } from "./chat-presentation.ts";

interface InlineAttachmentProps {
  readonly kind: ReferenceKind;
  readonly name: string;
  /** Shown in place of the icon while the image is at hand. */
  readonly previewUrl?: string | null;
  readonly size?: number | null;
}

/** An attachment where a prompt points at it, sitting in the line like a word. */
export function InlineAttachment({ kind, name, previewUrl = null, size = null }: InlineAttachmentProps) {
  const Icon = kind === "image" ? Image : FileText;
  return (
    <span className="inline-flex max-w-64 items-center gap-1 rounded-md bg-muted px-1.5 align-bottom text-xs leading-5 text-foreground">
      {previewUrl ? <img src={previewUrl} alt="" className="size-3.5 shrink-0 rounded-xs object-cover" /> : <Icon className="size-3.5 shrink-0 text-muted-foreground" />}
      <span className="truncate">{name}</span>
      {size !== null && <span className="shrink-0 text-muted-foreground">{formatFileSize(size)}</span>}
    </span>
  );
}
