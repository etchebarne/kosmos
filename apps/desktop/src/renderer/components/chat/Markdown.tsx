import { code } from "@streamdown/code";
import { memo } from "react";
import { Streamdown } from "streamdown";
import { cn } from "@/lib/class-names";

const PLUGINS = { code };
/* A table in a reply is something to read, not a document to export. */
const CONTROLS = { table: false };

interface MarkdownProps {
  readonly text: string;
  /** Still being written: unfinished markdown is closed off instead of shown raw. */
  readonly streaming?: boolean;
  readonly className?: string;
}

/** An agent's markdown, rendered as it streams. */
export const Markdown = memo(function Markdown({ text, streaming = false, className }: MarkdownProps) {
  return (
    <Streamdown plugins={PLUGINS} controls={CONTROLS} isAnimating={streaming} className={cn("text-sm leading-relaxed [&>*:first-child]:mt-0 [&>*:last-child]:mb-0", className)}>
      {text}
    </Streamdown>
  );
});
