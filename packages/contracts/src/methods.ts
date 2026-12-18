import type { EventPayload } from "./event.ts";
import {
  agentJobOutput,
  agentsCancelJob,
  agentsInstall,
  agentsList,
  agentsRefresh,
  agentsResizeJob,
  agentsSignIn,
  agentsUpdate,
  agentsWriteJobInput,
  agentUpdated,
} from "./agents.ts";
import {
  attachmentsSave,
  chatImage,
  chatChanged,
  chatCommands,
  chatCommandsChanged,
  chatInterrupt,
  chatOpen,
  chatOptions,
  chatRespond,
  chatSend,
  chatStart,
  chatResume,
  chatSendNow,
  chatUnqueue,
} from "./chat.ts";
import { onboardingComplete, onboardingState } from "./onboarding.ts";
import { branchesList, branchesSwitch, foldersList } from "./folders.ts";
import { serverInfo } from "./server.ts";
import { settingsChanged, settingsGet, settingsUpdate } from "./settings.ts";
import { threadsChanged, threadsGet, threadsRefresh, threadsSettle } from "./threads.ts";
import { usageChanged, usageGet, usageRefresh, usageWatch } from "./usage.ts";
import { workspacesChange, workspacesChanged, workspacesGet, workspacesOpen } from "./workspaces.ts";

export const methods = {
  [serverInfo.name]: serverInfo,
  [agentsList.name]: agentsList,
  [agentsRefresh.name]: agentsRefresh,
  [agentsInstall.name]: agentsInstall,
  [agentsUpdate.name]: agentsUpdate,
  [agentsSignIn.name]: agentsSignIn,
  [agentsCancelJob.name]: agentsCancelJob,
  [agentsWriteJobInput.name]: agentsWriteJobInput,
  [agentsResizeJob.name]: agentsResizeJob,
  [onboardingState.name]: onboardingState,
  [onboardingComplete.name]: onboardingComplete,
  [settingsGet.name]: settingsGet,
  [settingsUpdate.name]: settingsUpdate,
  [usageGet.name]: usageGet,
  [usageRefresh.name]: usageRefresh,
  [usageWatch.name]: usageWatch,
  [threadsGet.name]: threadsGet,
  [threadsRefresh.name]: threadsRefresh,
  [threadsSettle.name]: threadsSettle,
  [chatOptions.name]: chatOptions,
  [chatCommands.name]: chatCommands,
  [chatOpen.name]: chatOpen,
  [chatStart.name]: chatStart,
  [chatSend.name]: chatSend,
  [chatInterrupt.name]: chatInterrupt,
  [chatRespond.name]: chatRespond,
  [chatUnqueue.name]: chatUnqueue,
  [chatSendNow.name]: chatSendNow,
  [chatResume.name]: chatResume,
  [attachmentsSave.name]: attachmentsSave,
  [chatImage.name]: chatImage,
  [workspacesGet.name]: workspacesGet,
  [workspacesOpen.name]: workspacesOpen,
  [workspacesChange.name]: workspacesChange,
  [foldersList.name]: foldersList,
  [branchesList.name]: branchesList,
  [branchesSwitch.name]: branchesSwitch,
} as const;

export type Methods = typeof methods;

export const events = {
  [agentUpdated.name]: agentUpdated,
  [agentJobOutput.name]: agentJobOutput,
  [settingsChanged.name]: settingsChanged,
  [usageChanged.name]: usageChanged,
  [threadsChanged.name]: threadsChanged,
  [chatChanged.name]: chatChanged,
  [chatCommandsChanged.name]: chatCommandsChanged,
  [workspacesChanged.name]: workspacesChanged,
} as const;

export type Events = typeof events;

/** One pushed event as core emits it, before it is put on the wire. */
export type ServerEvent = {
  [Name in keyof Events]: { readonly name: Name; readonly payload: EventPayload<Events[Name]> };
}[keyof Events];
