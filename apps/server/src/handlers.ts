import type { Methods } from "@kosmos/contracts";
import type { Kosmos } from "@kosmos/core";
import type { Handlers } from "@kosmos/rpc";

/** Thin translation from wire methods to core calls; no logic belongs here. */
export function createHandlers(kosmos: Kosmos): Handlers<Methods> {
  const { agents, onboarding, settings, threads, usage } = kosmos;
  return {
    "server.info": () => kosmos.serverInfo(),
    "agents.list": () => agents.list(),
    "agents.refresh": () => (agents.refresh(), {}),
    "agents.install": ({ agentId }) => agents.install(agentId),
    "agents.update": ({ agentId }) => agents.update(agentId),
    "agents.signIn": ({ agentId }) => agents.signIn(agentId),
    "agents.cancelJob": ({ agentId }) => (agents.cancelJob(agentId), {}),
    "agents.writeJobInput": ({ agentId, data }) => (agents.writeJobInput(agentId, data), {}),
    "agents.resizeJob": ({ agentId, cols, rows }) => (agents.resizeJob(agentId, cols, rows), {}),
    "onboarding.state": () => onboarding.state(),
    "onboarding.complete": () => onboarding.complete(),
    "settings.get": () => settings.read(),
    "settings.update": (patch) => settings.update(patch),
    "usage.get": () => usage.snapshot(),
    "usage.refresh": ({ force }) => (usage.refresh(force), {}),
    "usage.watch": ({ watching }) => (usage.watch(watching), {}),
    "threads.get": () => threads.snapshot(),
    "threads.refresh": () => (threads.refresh(), {}),
    "threads.settle": ({ id, settled }) => (threads.settle(id, settled), {}),
  };
}
