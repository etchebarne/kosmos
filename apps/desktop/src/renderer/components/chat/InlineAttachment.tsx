import { FileText, Image } from "lucide-react";
import { cn } from "@/lib/class-names";
import type { ReferenceKind } from "../../lib/attachment-reference.ts";
import { formatFileSize, middleTruncate } from "./chat-presentation.ts";

interface InlineAttachmentProps {
  readonly kind: ReferenceKind;
  readonly name: string;
  /** Shown in place of the icon while the image is at hand. */
  readonly previewUrl?: string | null;
  readonly size?: number | null;
}

/** An attachment where a prompt points at it: a colored word in the line, sized to the text around it. */
export function InlineAttachment({ kind, name, previewUrl = null, size = null }: InlineAttachmentProps) {
  const Icon = kind === "image" ? Image : FileText;
  return (
    <span className={cn("inline-flex max-w-full items-baseline gap-1 font-medium", kind === "image" ? "text-chip-image" : "text-chip-file")}>
      {previewUrl ? <img src={previewUrl} alt="" className="size-[1em] shrink-0 self-center rounded-xs object-cover" /> : <Icon className="size-[1em] shrink-0 self-center" />}
      <span className="min-w-0 truncate">{middleTruncate(name)}</span>
      {size !== null && <span className="shrink-0 text-caption">{formatFileSize(size)}</span>}
    </span>
  );
}
