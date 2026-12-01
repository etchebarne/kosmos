import { LoaderCircle } from "lucide-react";
import { cn } from "@/lib/class-names";

export function Spinner({ label, className }: { readonly label: string; readonly className?: string }) {
  return <LoaderCircle role="status" aria-label={label} className={cn("size-4 shrink-0 animate-spin text-muted-foreground", className)} />;
}
