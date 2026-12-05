import { Tabs as TabsPart, TabsList as TabsListPart, TabsPanel as TabsPanelPart, TabsTab as TabsTabPart } from "@ui-sdk/react/tabs";
import { cn } from "@/lib/class-names";
import type { StyledPartProps } from "./part-props.ts";

function Tabs({ className, ...props }: StyledPartProps<typeof TabsPart>) {
  return <TabsPart className={cn("group/tabs flex gap-2 data-[orientation=horizontal]:flex-col", className)} {...props} />;
}

function TabsList({ className, ...props }: StyledPartProps<typeof TabsListPart>) {
  return <TabsListPart className={cn("flex w-fit gap-1 text-muted-foreground data-[orientation=vertical]:flex-col", className)} {...props} />;
}

function TabsTab({ className, ...props }: StyledPartProps<typeof TabsTabPart>) {
  return (
    <TabsTabPart
      className={cn(
        "inline-flex items-center justify-start gap-1.5 rounded-md border border-transparent px-1.5 py-0.5 text-sm font-medium whitespace-nowrap text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 data-disabled:pointer-events-none data-disabled:opacity-50 data-selected:text-foreground data-selected:depth-control [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4",
        className,
      )}
      {...props}
    />
  );
}

function TabsPanel({ className, ...props }: StyledPartProps<typeof TabsPanelPart>) {
  return <TabsPanelPart className={cn("flex-1 text-sm outline-none", className)} {...props} />;
}

export { Tabs, TabsList, TabsPanel, TabsTab };
