import {
  Dialog,
  DialogBackdrop,
  DialogClose,
  DialogContent as DialogContentPart,
  DialogDescription as DialogDescriptionPart,
  DialogTitle as DialogTitlePart,
  DialogTrigger,
} from "@ui-sdk/react/dialog";
import { XIcon } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "@/lib/class-names";
import { buttonVariants } from "./button.tsx";
import type { StyledPartProps } from "./part-props.ts";

function DialogContent({ className, children, showCloseButton = true, ...props }: StyledPartProps<typeof DialogContentPart> & { readonly showCloseButton?: boolean }) {
  return (
    <>
      <DialogBackdrop className="fixed inset-0 isolate bg-backdrop transition-opacity duration-250 ease-out-strong supports-backdrop-filter:backdrop-blur-xs data-ending-style:opacity-0 data-ending-style:duration-150 data-starting-style:opacity-0" />
      <DialogContentPart
        className={cn(
          "fixed inset-auto top-1/2 left-1/2 m-0 grid w-full max-w-[calc(100%-2rem)] -translate-1/2 gap-4 rounded-xl p-4 text-sm text-popover-foreground depth-overlay outline-none transition-[opacity,scale] duration-250 ease-out-strong sm:max-w-sm data-ending-style:scale-96 data-ending-style:opacity-0 data-ending-style:duration-150 data-starting-style:scale-96 data-starting-style:opacity-0 motion-reduce:data-ending-style:scale-100 motion-reduce:data-starting-style:scale-100",
          className,
        )}
        {...props}
      >
        {children}
        {showCloseButton && (
          <DialogClose aria-label="Close" className={cn(buttonVariants({ variant: "ghost", size: "icon-sm" }), "absolute top-2 right-2")}>
            <XIcon />
          </DialogClose>
        )}
      </DialogContentPart>
    </>
  );
}

function DialogHeader({ className, ...props }: ComponentProps<"div">) {
  return <div className={cn("flex flex-col gap-2", className)} {...props} />;
}

function DialogFooter({ className, ...props }: ComponentProps<"div">) {
  return <div className={cn("-mx-4 -mb-4 flex flex-col-reverse gap-2 rounded-b-xl border-t bg-muted/50 p-4 sm:flex-row sm:justify-end", className)} {...props} />;
}

function DialogTitle({ className, ...props }: StyledPartProps<typeof DialogTitlePart>) {
  return <DialogTitlePart className={cn("text-base leading-none font-medium", className)} {...props} />;
}

function DialogDescription({ className, ...props }: StyledPartProps<typeof DialogDescriptionPart>) {
  return <DialogDescriptionPart className={cn("text-sm text-muted-foreground *:[a]:underline *:[a]:underline-offset-3 *:[a]:hover:text-foreground", className)} {...props} />;
}

export { Dialog, DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger };
