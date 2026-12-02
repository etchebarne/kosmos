import type { AgentId } from "@kosmos/contracts";
import { Settings } from "lucide-react";
import { useEffect, useState } from "react";
import { JobDialog } from "../agents/JobDialog.tsx";
import { useJobViewer } from "../agents/job-viewer.ts";
import { RunningJobItem } from "../agents/RunningJobItem.tsx";
import { SettingsDialog, type SettingsSectionId } from "../settings/SettingsDialog.tsx";
import { StatusBar, StatusBarItem } from "../window/StatusBar.tsx";
import { cn } from "@/lib/class-names";
import { onShortcut } from "../../lib/keyboard-shortcut.ts";
import { useSidebar } from "../../stores/sidebar-store.ts";
import { Sidebar, TITLEBAR_CONTENT_LEFT } from "../sidebar/Sidebar.tsx";
import { SidebarToggle } from "../sidebar/SidebarToggle.tsx";
import { UsageStatusArea } from "../usage/UsageStatusArea.tsx";
import { useAgents } from "../../stores/agents-store.ts";

export function HomeScreen() {
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [section, setSection] = useState<SettingsSectionId>("appearance");
  const job = useJobViewer();
  // Whether the open job replaced the settings dialog, which then comes back when it closes.
  const [jobFromSettings, setJobFromSettings] = useState(false);
  const sidebarOpen = useSidebar((state) => state.open);
  useEffect(() => onShortcut(",", () => setSettingsOpen(true)), []);
  useEffect(() => onShortcut("b", () => useSidebar.getState().toggle()), []);

  const openSettings = (at: SettingsSectionId) => {
    setSection(at);
    setSettingsOpen(true);
  };
  // Dialogs never stack: the job takes the settings' place and hands it back when it closes.
  const openJob = (agentId: AgentId, fromSettings: boolean) => {
    setSettingsOpen(false);
    setJobFromSettings(fromSettings);
    job.show(agentId);
  };
  const signIn = (agentId: AgentId) => {
    openJob(agentId, false);
    void useAgents.getState().runJob(agentId, "signIn");
  };
  const closeJob = () => {
    job.close();
    if (jobFromSettings) setSettingsOpen(true);
  };

  return (
    <div className="flex h-screen flex-col">
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main className="flex min-w-0 flex-1 flex-col">
          {/* With the sidebar hidden, its toggle floats over this strip, so the strip makes room for it. */}
          <header className={cn("h-10 shrink-0 [-webkit-app-region:drag]", !sidebarOpen && TITLEBAR_CONTENT_LEFT)} />
          {/* The line belongs to the content: drawn inside the bar, the window buttons would cut it short. */}
          <div className="flex flex-1 items-center justify-center border-t text-sm text-muted-foreground">No project open</div>
        </main>
      </div>
      <StatusBar
        start={
          <>
            <StatusBarItem aria-label="Settings" title="Settings (Ctrl+,)" onClick={() => setSettingsOpen(true)}>
              <Settings />
            </StatusBarItem>
            <UsageStatusArea onSignIn={signIn} onManageAgents={() => openSettings("agents")} />
          </>
        }
        end={<RunningJobItem onOpen={(agentId) => openJob(agentId, false)} />}
      />
      <SidebarToggle />
      <SettingsDialog
        open={settingsOpen}
        onOpenChange={setSettingsOpen}
        section={section}
        onSectionChange={setSection}
        onOpenJob={(agentId) => openJob(agentId, true)}
      />
      <JobDialog agent={job.agent} open={job.open} close={closeJob} />
    </div>
  );
}
