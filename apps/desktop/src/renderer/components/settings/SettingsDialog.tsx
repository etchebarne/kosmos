import type { AgentId } from "@kosmos/contracts";
import { Bot, type LucideIcon, MessagesSquare, Palette, Server } from "lucide-react";
import type { ComponentType } from "react";
import { AgentShelf } from "../agents/AgentShelf.tsx";
import { ServerSettings } from "../server/ServerSettings.tsx";
import { AppearanceSettings } from "./AppearanceSettings.tsx";
import { ChatSettings } from "./ChatSettings.tsx";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "../ui/dialog.tsx";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "../ui/tabs.tsx";

export type SettingsSectionId = "appearance" | "chat" | "agents" | "server";

interface SettingsSection {
  readonly id: SettingsSectionId;
  readonly label: string;
  readonly icon: LucideIcon;
  readonly description: string;
  readonly content: ComponentType<SectionProps>;
}

/** What a section can ask of whoever hosts the dialog. */
interface SectionProps {
  onOpenJob(agentId: AgentId): void;
}

/** Each feature adds its section here; the dialog lists them in this order. */
const SECTIONS: readonly SettingsSection[] = [
  {
    id: "appearance",
    label: "Appearance",
    icon: Palette,
    description: "How Kosmos looks. Changes apply as you pick them.",
    content: AppearanceSettings,
  },
  {
    id: "chat",
    label: "Chat",
    icon: MessagesSquare,
    description: "How conversations with agents behave.",
    content: ChatSettings,
  },
  {
    id: "agents",
    label: "Agents",
    icon: Bot,
    description: "Install, sign in to and update the coding agents Kosmos runs.",
    // Five across: the dialog's pane fits them, where the shelf's default minimum would wrap the last one.
    content: ({ onOpenJob }) => <AgentShelf className="grid-cols-[repeat(auto-fit,minmax(8rem,1fr))]" onOpenJob={onOpenJob} />,
  },
  {
    id: "server",
    label: "Server",
    icon: Server,
    description: "Where Kosmos keeps your threads and runs your agents.",
    content: ServerSettings,
  },
];

interface SettingsDialogProps extends SectionProps {
  readonly open: boolean;
  onOpenChange(open: boolean): void;
  /** Held by the host, so reopening returns to the same section and others can open it on one. */
  readonly section: SettingsSectionId;
  onSectionChange(section: SettingsSectionId): void;
}

export function SettingsDialog({ open, onOpenChange, onOpenJob, section, onSectionChange }: SettingsDialogProps) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="gap-0 p-0 sm:max-w-5xl">
        <Tabs orientation="vertical" value={section} onValueChange={(next: SettingsSectionId) => onSectionChange(next)} className="h-[min(44rem,calc(100vh-6rem))] gap-0">
          {/* Sunk into the slab, clear of its edge, so the overlay's rim and highlight run unbroken around it. */}
          <nav className="m-2 flex w-56 shrink-0 flex-col gap-4 rounded-xl border depth-well p-2">
            <DialogTitle className="px-3 pt-3 text-sm font-medium text-muted-foreground">Settings</DialogTitle>
            <TabsList variant="line" className="w-full items-stretch gap-1 p-0">
              {SECTIONS.map(({ id, label, icon: Icon }) => (
                <TabsTrigger key={id} value={id} className="h-10 gap-2.5 px-3 text-title after:hidden data-active:depth-control">
                  <Icon />
                  {label}
                </TabsTrigger>
              ))}
            </TabsList>
          </nav>
          {SECTIONS.map(({ id, label, description, content: Content }) => (
            <TabsContent key={id} value={id} className="min-w-0 overflow-y-auto p-10">
              <h2 className="text-2xl font-semibold tracking-tight">{label}</h2>
              <DialogDescription className="mt-1.5 text-title">{description}</DialogDescription>
              <div className="mt-8">
                <Content onOpenJob={onOpenJob} />
              </div>
            </TabsContent>
          ))}
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}
