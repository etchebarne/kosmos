import type { Methods } from "@kosmos/contracts";
import type { Kosmos } from "@kosmos/core";
import type { Handlers } from "@kosmos/rpc";

/** Thin translation from wire methods to core calls; no logic belongs here. */
export function createHandlers(kosmos: Kosmos): Handlers<Methods> {
  const { agents, branches, chat, onboarding, settings, threads, usage, workspaces } = kosmos;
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
    "chat.options": ({ agentId }) => chat.options(agentId),
    "chat.commands": async ({ agentId, cwd }) => ({ commands: await chat.commands(agentId, cwd) }),
    "chat.open": ({ threadId }) => chat.open(threadId),
    "chat.start": (thread) => chat.start(thread),
    "chat.send": async ({ threadId, followUp, compactFirst, ...message }) => (await chat.send(threadId, message, followUp, compactFirst), {}),
    "chat.interrupt": async ({ threadId }) => (await chat.interrupt(threadId), {}),
    "chat.respond": ({ threadId, requestId, response }) => (chat.respond(threadId, requestId, response), {}),
    "chat.unqueue": ({ threadId, messageId }) => (chat.unqueue(threadId, messageId), {}),
    "chat.sendNow": async ({ threadId, messageId }) => (await chat.sendNow(threadId, messageId), {}),
    "chat.resume": ({ threadId }) => (chat.resume(threadId), {}),
    "chat.image": ({ threadId, source }) => chat.image(threadId, source),
    "attachments.save": ({ name, mediaType, data }) => kosmos.saveAttachment(name, mediaType, data),
    "workspaces.get": () => workspaces.snapshot(),
    "workspaces.open": ({ path }) => workspaces.open(path),
    "workspaces.change": ({ change }) => (workspaces.change(change), {}),
    "folders.list": ({ path }) => kosmos.folders(path),
    "branches.list": ({ cwd }) => branches.list(cwd),
    "branches.switch": ({ cwd, branch }) => branches.switch(cwd, branch),
  };
}
