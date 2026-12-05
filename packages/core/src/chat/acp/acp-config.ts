import type { EffortOption, ModelOption } from "@kosmos/contracts";
import { type Json, list, optional, record, text } from "./acp-message.ts";

export interface AcpChoice {
  readonly id: string;
  readonly name: string;
  readonly description: string | null;
}

/** One thing a session lets you pick: what it is set to, and what it could be. */
export interface AcpSetting {
  /** The config option that sets it; null when the agent only has the older method made for it. */
  readonly optionId: string | null;
  readonly current: string | null;
  readonly choices: readonly AcpChoice[];
}

export type AcpSettingKind = "model" | "effort" | "mode";

/** What a session can be set to. A setting the agent doesn't offer is null. */
export type AcpConfig = Readonly<Record<AcpSettingKind, AcpSetting | null>>;

export interface AcpCall {
  readonly method: string;
  readonly params: Json;
}

const CATEGORIES: Readonly<Record<AcpSettingKind, string>> = { model: "model", effort: "thought_level", mode: "mode" };

/**
 * A session's settings, from what `session/new` or `session/load` answered. Config options are the
 * current way to say them; `models` and `modes` are the older one, which some agents still only use.
 */
export function readConfig(result: Json): AcpConfig {
  const options = list(result["configOptions"]);
  return {
    model: optionSetting(options, "model") ?? modelsSetting(record(result["models"])),
    effort: optionSetting(options, "effort"),
    mode: optionSetting(options, "mode") ?? modesSetting(record(result["modes"])),
  };
}

/** The config after the agent sent its options again. They come whole, so one that's missing is gone. */
export function withConfigOptions(config: AcpConfig, configOptions: unknown): AcpConfig {
  if (!Array.isArray(configOptions)) return config;
  const options = list(configOptions);
  const next = (kind: AcpSettingKind) => optionSetting(options, kind) ?? (config[kind]?.optionId === null ? config[kind] : null);
  return { model: next("model"), effort: next("effort"), mode: next("mode") };
}

export function withCurrent(config: AcpConfig, kind: AcpSettingKind, current: string): AcpConfig {
  const setting = config[kind];
  return setting ? { ...config, [kind]: { ...setting, current } } : config;
}

/** The request that moves a setting to a value; null when it's there already or can't be set. */
export function settingCall(sessionId: string, kind: AcpSettingKind, setting: AcpSetting | null, value: string | null): AcpCall | null {
  if (!setting || value === null || setting.current === value) return null;
  if (setting.optionId !== null) return { method: "session/set_config_option", params: { sessionId, configId: setting.optionId, value } };
  if (kind === "model") return { method: "session/set_model", params: { sessionId, modelId: value } };
  if (kind === "mode") return { method: "session/set_mode", params: { sessionId, modeId: value } };
  return null;
}

export function offers(setting: AcpSetting | null, value: string | null): boolean {
  return value !== null && (setting?.choices.some((choice) => choice.id === value) ?? false);
}

/**
 * The models a session offers, each with its reasoning levels. An agent either lists every model's
 * levels up front (Grok), or only offers the current model's as a setting.
 */
export function modelOptions(result: Json): ModelOption[] {
  const config = readConfig(result);
  const listed = new Map(list(record(result["models"])["availableModels"]).map((model) => [text(model["modelId"]), model]));
  return (config.model?.choices ?? []).map((choice) => ({
    id: choice.id,
    name: choice.name,
    description: choice.description,
    ...(listedEfforts(listed.get(choice.id)) ?? (choice.id === config.model?.current ? settingEfforts(config.effort) : NO_EFFORTS)),
  }));
}

type Efforts = Pick<ModelOption, "efforts" | "defaultEffort">;

const NO_EFFORTS: Efforts = { efforts: [], defaultEffort: null };

export function settingEfforts(setting: AcpSetting | null): Efforts {
  if (!setting) return NO_EFFORTS;
  return { efforts: setting.choices.map((choice) => ({ id: choice.id, name: choice.name })), defaultEffort: setting.current };
}

/** Grok's own list on a model: `_meta.reasoningEfforts`, one marked as the default. */
function listedEfforts(model: Json | undefined): Efforts | null {
  const levels = record(model?.["_meta"])["reasoningEfforts"];
  if (!Array.isArray(levels)) return null;
  const efforts: EffortOption[] = [];
  let defaultEffort: string | null = null;
  for (const level of list(levels)) {
    const id = text(level["id"]) || text(level["value"]);
    if (!id) continue;
    efforts.push({ id, name: text(level["label"]) || id });
    if (level["default"] === true) defaultEffort = id;
  }
  return { efforts, defaultEffort };
}

function optionSetting(options: readonly Json[], kind: AcpSettingKind): AcpSetting | null {
  const option = options.find((entry) => entry["category"] === CATEGORIES[kind] && typeof entry["id"] === "string");
  if (!option) return null;
  return { optionId: text(option["id"]), current: optional(option["currentValue"]), choices: flatChoices(option["options"]) };
}

/** A select's values, which may come sorted into groups. */
function flatChoices(options: unknown): AcpChoice[] {
  return list(options).flatMap((entry) => (Array.isArray(entry["options"]) ? flatChoices(entry["options"]) : asChoice(entry["value"], entry)));
}

function modelsSetting(models: Json): AcpSetting | null {
  const choices = list(models["availableModels"]).flatMap((model) => asChoice(model["modelId"], model));
  return choices.length === 0 ? null : { optionId: null, current: optional(models["currentModelId"]), choices };
}

function modesSetting(modes: Json): AcpSetting | null {
  const choices = list(modes["availableModes"]).flatMap((mode) => asChoice(mode["id"], mode));
  return choices.length === 0 ? null : { optionId: null, current: optional(modes["currentModeId"]), choices };
}

function asChoice(id: unknown, entry: Json): AcpChoice[] {
  if (typeof id !== "string" || !id) return [];
  return [{ id, name: text(entry["name"]) || id, description: optional(entry["description"]) || null }];
}
