import type { AgentId } from "@kosmos/contracts";
import { Settings } from "lucide-react";
import { useEffect, useState } from "react";
import { JobDialog } from "../agents/JobDialog.tsx";
import { useJobViewer } from "../agents/job-viewer.ts";
import { RunningJobItem } from "../agents/RunningJobItem.tsx";
import { SettingsDialog, type SettingsSectionId } from "../settings/SettingsDialog.tsx";
import { Button } from "../ui/button.tsx";
import { UsageStatusArea } from "../usage/UsageStatusArea.tsx";
import { StatusBar } from "../window/StatusBar.tsx";
import { TitleBar } from "../window/TitleBar.tsx";
import { useAgents } from "../../stores/agents-store.ts";

export function HomeScreen() {
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [section, setSection] = useState<SettingsSectionId>("appearance");
  const job = useJobViewer();
  // Whether the open job replaced the settings dialog, which then comes back when it closes.
  const [jobFromSettings, setJobFromSettings] = useState(false);
  useEffect(() => onSettingsShortcut(() => setSettingsOpen(true)), []);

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
    <main className="flex h-screen flex-col">
      <TitleBar>
        <Button variant="ghost" size="icon-sm" aria-label="Settings" title="Settings (Ctrl+,)" onClick={() => setSettingsOpen(true)}>
          <Settings />
        </Button>
      </TitleBar>
      {/* The line belongs to the content: drawn inside the bar, the window buttons would cut it short. */}
      <div className="flex flex-1 items-center justify-center border-t text-sm text-muted-foreground">No project open</div>
      <StatusBar
        start={<UsageStatusArea onSignIn={signIn} onManageAgents={() => openSettings("agents")} />}
        end={<RunningJobItem onOpen={(agentId) => openJob(agentId, false)} />}
      />
      <SettingsDialog
        open={settingsOpen}
        onOpenChange={setSettingsOpen}
        section={section}
        onSectionChange={setSection}
        onOpenJob={(agentId) => openJob(agentId, true)}
      />
      <JobDialog agent={job.agent} open={job.open} close={closeJob} />
    </main>
  );
}

/** Ctrl+, (Cmd+, on macOS), the shortcut most desktop apps use for settings. Returns the unsubscribe. */
function onSettingsShortcut(open: () => void): () => void {
  const listener = (event: KeyboardEvent) => {
    if ((event.ctrlKey || event.metaKey) && event.key === ",") {
      event.preventDefault();
      open();
    }
  };
  window.addEventListener("keydown", listener);
  return () => window.removeEventListener("keydown", listener);
}
