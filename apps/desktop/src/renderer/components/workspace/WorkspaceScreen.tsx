import { activeWorkspace, type AgentId } from "@kosmos/contracts";
import { Settings } from "lucide-react";
import { useEffect, useState } from "react";
import { onShortcut } from "../../lib/keyboard-shortcut.ts";
import { closeActiveTab, openNewThread, splitPane } from "../../lib/workspace-commands.ts";
import { useThreadPicker } from "../../stores/thread-picker-store.ts";
import { useThreads } from "../../stores/threads-store.ts";
import { useWorkspaces } from "../../stores/workspaces-store.ts";
import { JobDialog } from "../agents/JobDialog.tsx";
import { useJobViewer } from "../agents/job-viewer.ts";
import { RunningJobItem } from "../agents/RunningJobItem.tsx";
import { FolderBrowserDialog } from "./FolderBrowserDialog.tsx";
import { ConnectionItem } from "../server/ConnectionItem.tsx";
import { SettingsDialog, type SettingsSectionId } from "../settings/SettingsDialog.tsx";
import { UsageStatusArea } from "../usage/UsageStatusArea.tsx";
import { StatusBar, StatusBarItem } from "../window/StatusBar.tsx";
import { NoWorkspace } from "./NoWorkspace.tsx";
import { ThreadPicker } from "./ThreadPicker.tsx";
import { WorkspaceBar } from "./WorkspaceBar.tsx";
import { WorkspaceView } from "./WorkspaceView.tsx";

/** The app once set up: workspace tabs in the title bar, the one in view below, the status bar under it. */
export function WorkspaceScreen() {
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [section, setSection] = useState<SettingsSectionId>("appearance");
  const job = useJobViewer();
  // Whether the open job replaced the settings dialog, which then comes back when it closes.
  const [jobFromSettings, setJobFromSettings] = useState(false);
  const workspace = useWorkspaces((state) => activeWorkspace(state.snapshot));
  const loaded = useWorkspaces((state) => state.loaded);
  useEffect(() => {
    void useWorkspaces.getState().load();
    void useThreads.getState().load();
  }, []);
  useEffect(() => onShortcut(",", () => setSettingsOpen(true)), []);
  useWorkspaceShortcuts();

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
  const closeJob = () => {
    job.close();
    if (jobFromSettings) setSettingsOpen(true);
  };

  return (
    <div className="flex h-screen flex-col">
      <WorkspaceBar />
      <main className="flex min-h-0 flex-1 flex-col overflow-hidden border-t">
        {workspace ? <WorkspaceView key={workspace.path} workspace={workspace} /> : loaded && <NoWorkspace />}
      </main>
      <StatusBar
        start={
          <>
            <StatusBarItem aria-label="Settings" title="Settings (Ctrl+,)" onClick={() => setSettingsOpen(true)}>
              <Settings />
            </StatusBarItem>
            <UsageStatusArea onManageAgents={() => openSettings("agents")} />
          </>
        }
        end={
          <>
            <RunningJobItem onOpen={(agentId) => openJob(agentId, false)} />
            <ConnectionItem onOpen={() => openSettings("server")} />
          </>
        }
      />
      <SettingsDialog
        open={settingsOpen}
        onOpenChange={setSettingsOpen}
        section={section}
        onSectionChange={setSection}
        onOpenJob={(agentId) => openJob(agentId, true)}
      />
      <ThreadPicker />
      <FolderBrowserDialog />
      <JobDialog agent={job.agent} open={job.open} close={closeJob} />
    </div>
  );
}

/** Ctrl+T or N for a new thread, P to resume one, W to close the tab, \ to split, O to open a folder. */
function useWorkspaceShortcuts() {
  useEffect(() => {
    const unsubscribe = [
      onShortcut("t", () => openNewThread()),
      onShortcut("n", () => openNewThread()),
      onShortcut("p", () => useThreadPicker.getState().show()),
      onShortcut("w", closeActiveTab),
      onShortcut("o", () => void useWorkspaces.getState().pick()),
      onShortcut("\\", () => {
        const current = activeWorkspace(useWorkspaces.getState().snapshot);
        if (current) splitPane(current.layout.activePaneId, "right");
      }),
    ];
    return () => unsubscribe.forEach((stop) => stop());
  }, []);
}
