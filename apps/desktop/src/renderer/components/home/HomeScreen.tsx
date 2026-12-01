import type { AgentId } from "@kosmos/contracts";
import { Settings } from "lucide-react";
import { useEffect, useState } from "react";
import { JobDialog } from "../agents/JobDialog.tsx";
import { useJobViewer } from "../agents/job-viewer.ts";
import { SettingsDialog } from "../settings/SettingsDialog.tsx";
import { Button } from "../ui/button.tsx";
import { TitleBar } from "../window/TitleBar.tsx";

export function HomeScreen() {
  const [settingsOpen, setSettingsOpen] = useState(false);
  const job = useJobViewer();
  useEffect(() => onSettingsShortcut(() => setSettingsOpen(true)), []);

  // Dialogs never stack: the job takes the settings' place and hands it back when it closes.
  const openJobFromSettings = (agentId: AgentId) => {
    setSettingsOpen(false);
    job.show(agentId);
  };
  const closeJob = () => {
    job.close();
    setSettingsOpen(true);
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
      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} onOpenJob={openJobFromSettings} />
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
