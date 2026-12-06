import { Button as UnstyledButton } from "@ui-sdk/react/button";
import { FileText, Image, X } from "lucide-react";
import { isImage } from "../../lib/attachment-reference.ts";
import type { DraftAttachment } from "../../stores/drafts-store.ts";

interface AttachmentTrayProps {
  readonly attachments: readonly DraftAttachment[];
  onRemove(attachment: DraftAttachment): void;
}

/**
 * The shelf above the text: every image as a thumbnail, and any file that isn't in the text (one from
 * a message written before references) as a card with its name and type.
 */
export function AttachmentTray({ attachments, onRemove }: AttachmentTrayProps) {
  if (attachments.length === 0) return null;
  return (
    <ul className="flex flex-wrap gap-2 px-3 pt-3">
      {attachments.map((attachment) => (
        <li key={attachment.path} className="group/attachment relative">
          {attachment.previewUrl ? <Thumbnail url={attachment.previewUrl} name={attachment.name} /> : <FileCard attachment={attachment} />}
          <UnstyledButton
            aria-label={`Remove ${attachment.name}`}
            onClick={() => onRemove(attachment)}
            className="absolute -top-1.5 -right-1.5 flex size-5 cursor-pointer items-center justify-center rounded-full border bg-popover text-muted-foreground opacity-0 outline-none transition-opacity group-hover/attachment:opacity-100 hover:text-foreground focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring"
          >
            <X className="size-3" />
          </UnstyledButton>
        </li>
      ))}
    </ul>
  );
}

function Thumbnail({ url, name }: { readonly url: string; readonly name: string }) {
  return <img src={url} alt={name} className="size-14 rounded-lg object-cover inset-ring inset-ring-border" />;
}

function FileCard({ attachment }: { readonly attachment: DraftAttachment }) {
  const Icon = isImage(attachment) ? Image : FileText;
  return (
    <div className="flex h-14 max-w-60 items-center gap-2.5 rounded-lg border depth-well pr-3.5 pl-2">
      <span className="flex size-10 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground">
        <Icon className="size-4.5" />
      </span>
      <span className="flex min-w-0 flex-col">
        <span className="truncate text-sm text-foreground">{attachment.name}</span>
        <span className="text-xs text-muted-foreground">{fileKind(attachment.name)}</span>
      </span>
    </div>
  );
}

/** The extension, as people name file types (`PDF`, `PNG`); just `File` without one. */
function fileKind(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot > 0 && dot < name.length - 1 ? name.slice(dot + 1).toUpperCase() : "File";
}
