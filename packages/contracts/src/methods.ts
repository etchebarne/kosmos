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
import { onboardingComplete, onboardingState } from "./onboarding.ts";
import { serverInfo } from "./server.ts";
import { settingsChanged, settingsGet, settingsUpdate } from "./settings.ts";
import { threadsChanged, threadsGet, threadsRefresh, threadsSettle } from "./threads.ts";
import { usageChanged, usageGet, usageRefresh, usageWatch } from "./usage.ts";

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
} as const;

export type Methods = typeof methods;

export const events = {
  [agentUpdated.name]: agentUpdated,
  [agentJobOutput.name]: agentJobOutput,
  [settingsChanged.name]: settingsChanged,
  [usageChanged.name]: usageChanged,
  [threadsChanged.name]: threadsChanged,
} as const;

export type Events = typeof events;

/** One pushed event as core emits it, before it is put on the wire. */
export type ServerEvent = {
  [Name in keyof Events]: { readonly name: Name; readonly payload: EventPayload<Events[Name]> };
}[keyof Events];
