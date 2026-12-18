//! Replays `fixtures/wire.json`, written by `packages/contracts/tests/rust-mirror.test.ts` from values
//! the zod schemas take and give unchanged. Each must read into its Rust type and write back as the
//! same JSON: reading proves the type takes what the server sends, and writing back the same proves
//! it drops nothing and sends only what the server takes.

use std::collections::BTreeSet;

use kosmos_contracts::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Deserialize)]
#[serde(untagged)]
enum Entry {
    Schema { schema: String, value: Value },
    Params { method: String, params: Value },
    Result { method: String, result: Value },
    Event { event: String, payload: Value },
}

fn entries() -> Vec<Entry> {
    serde_json::from_str(include_str!("fixtures/wire.json")).expect("the fixture is a list of entries")
}

/// JSON equality, except that a number is its value however it is written: `1` is `1.0`.
fn same_json(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => left.as_f64() == right.as_f64(),
        (Value::Array(left), Value::Array(right)) => left.len() == right.len() && left.iter().zip(right).all(|(left, right)| same_json(left, right)),
        (Value::Object(left), Value::Object(right)) => left.len() == right.len() && left.iter().all(|(key, left)| right.get(key).is_some_and(|right| same_json(left, right))),
        _ => left == right,
    }
}

fn round_trip<T: Serialize + DeserializeOwned>(value: &Value) -> Result<(), String> {
    let read: T = serde_json::from_value(value.clone()).map_err(|error| format!("does not read: {error}"))?;
    let written = serde_json::to_value(&read).map_err(|error| format!("does not write: {error}"))?;
    if same_json(&written, value) { Ok(()) } else { Err(format!("writes back as {written}")) }
}

macro_rules! schema_round_trip {
    ($name:expr, $value:expr, [$($type:ident),* $(,)?]) => {
        match $name {
            $(stringify!($type) => round_trip::<$type>($value),)*
            _ => Err("has no Rust type listed here".to_owned()),
        }
    };
}

fn schema(name: &str, value: &Value) -> Result<(), String> {
    schema_round_trip!(name, value, [
        AccessMode, AgentAuth, AgentChatOptions, AgentId, AgentInstallChannel, AgentJob, AgentJobKind, AgentJobOutput, AgentJobPhase,
        AgentReadiness, AgentStatus, AgentUpdate, Appearance, ApprovalOption, ApprovalRequest, AssistantItem, Branches, ChatAttachment,
        ChatChange, ChatChanged, ChatItem, ChatRequest, ChatResponse, ChatSettings, ChatSnapshot, ChatState, ChatUsage, ColorScheme,
        CompactionItem, CompactionTrigger, Corners, EffortOption, FileDiff, FolderListing, FollowUp, ForecastedWindow, HexColor,
        IdleCompaction, InterfaceFont, Layout, LayoutEdit, ModelOption, NoticeItem, OnboardingState, Pane, PaneEdge, PaneNode, PlanEntry,
        PlanItem, ProviderUsage, Question, QuestionRequest, QueuedMessage, ReasoningItem, ServerInfo, ServerRuntime, Settings,
        SettingsPatch, SlashCommand, SplitAxis, Surfaces, Tab, ThemeColors, ThreadProject, ThreadSummary, ThreadsSnapshot, ToolItem,
        ToolKind, ToolStatus, TurnSelection, UsageFailureKind, UsageForecast, UsageReadingStatus, UsageSettings, UsageSnapshot,
        UsageWindow, UserItem, Workspace, WorkspacesChange, WorkspacesSnapshot,
    ])
}

/// The schemas whose `kind` the Rust mirror keeps on the enum they are variants of, not on the struct.
const KIND_ON_THE_ENUM: [&str; 10] = [
    "UserItem", "AssistantItem", "ReasoningItem", "ToolItem", "PlanItem", "NoticeItem", "CompactionItem", "ApprovalRequest", "QuestionRequest", "Pane",
];

fn without_kind(name: &str, value: &Value) -> Value {
    let mut value = value.clone();
    if let (true, Some(fields)) = (KIND_ON_THE_ENUM.contains(&name), value.as_object_mut()) {
        fields.remove("kind");
    }
    value
}

macro_rules! for_each_method {
    ($apply:ident) => {
        $apply!(
            AgentsCancelJobMethod, AgentsInstallMethod, AgentsListMethod, AgentsRefreshMethod, AgentsResizeJobMethod, AgentsSignInMethod,
            AgentsUpdateMethod, AgentsWriteJobInputMethod, AttachmentsSaveMethod, BranchesListMethod, BranchesSwitchMethod,
            ChatCommandsMethod, ChatImageMethod, ChatInterruptMethod, ChatOpenMethod, ChatOptionsMethod, ChatRespondMethod, ChatResumeMethod,
            ChatSendMethod, ChatSendNowMethod, ChatStartMethod, ChatUnqueueMethod, FoldersListMethod, OnboardingCompleteMethod,
            OnboardingStateMethod, ServerInfoMethod, SettingsGetMethod, SettingsUpdateMethod, ThreadsGetMethod, ThreadsRefreshMethod,
            ThreadsSettleMethod, UsageGetMethod, UsageRefreshMethod, UsageWatchMethod, WorkspacesChangeMethod, WorkspacesGetMethod,
            WorkspacesOpenMethod
        )
    };
}

macro_rules! for_each_event {
    ($apply:ident) => {
        $apply!(
            AgentJobOutputEvent, AgentUpdatedEvent, ChatChangedEvent, ChatCommandsChangedEvent, SettingsChangedEvent, ThreadsChangedEvent,
            UsageChangedEvent, WorkspacesChangedEvent
        )
    };
}

fn params_of<M: Method>(value: &Value) -> Result<(), String>
where
    M::Params: DeserializeOwned,
{
    round_trip::<M::Params>(value)
}

fn result_of<M: Method>(value: &Value) -> Result<(), String>
where
    M::Result: Serialize,
{
    round_trip::<M::Result>(value)
}

fn payload_of<E: Event>(value: &Value) -> Result<(), String>
where
    E::Payload: Serialize,
{
    round_trip::<E::Payload>(value)
}

fn params(name: &str, value: &Value) -> Result<(), String> {
    macro_rules! dispatch {
        ($($marker:ident),*) => { $(if name == <$marker as Method>::NAME { return params_of::<$marker>(value); })* };
    }
    for_each_method!(dispatch);
    Err("has no Rust method listed here".to_owned())
}

fn result(name: &str, value: &Value) -> Result<(), String> {
    macro_rules! dispatch {
        ($($marker:ident),*) => { $(if name == <$marker as Method>::NAME { return result_of::<$marker>(value); })* };
    }
    for_each_method!(dispatch);
    Err("has no Rust method listed here".to_owned())
}

fn payload(name: &str, value: &Value) -> Result<(), String> {
    macro_rules! dispatch {
        ($($marker:ident),*) => { $(if name == <$marker as Event>::NAME { return payload_of::<$marker>(value); })* };
    }
    for_each_event!(dispatch);
    Err("has no Rust event listed here".to_owned())
}

fn check(entry: &Entry) -> Result<(), String> {
    let described = |what: &str, name: &str, value: &Value, outcome: Result<(), String>| outcome.map_err(|error| format!("{what} {name} {error}: {value}"));
    match entry {
        Entry::Schema { schema: name, value } => described("schema", name, value, schema(name, &without_kind(name, value))),
        Entry::Params { method, params: value } => described("params of", method, value, params(method, value)),
        Entry::Result { method, result: value } => described("result of", method, value, result(method, value)),
        Entry::Event { event, payload: value } => described("payload of", event, value, payload(event, value)),
    }
}

#[test]
fn every_sample_reads_into_its_type_and_writes_back_the_same() {
    let failures: Vec<String> = entries().iter().filter_map(|entry| check(entry).err()).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_methods_and_events_are_the_servers() {
    macro_rules! method_names {
        ($($marker:ident),*) => { BTreeSet::from([$(<$marker as Method>::NAME),*]) };
    }
    macro_rules! event_names {
        ($($marker:ident),*) => { BTreeSet::from([$(<$marker as Event>::NAME),*]) };
    }
    let entries = entries();
    let methods: BTreeSet<&str> = entries.iter().filter_map(|entry| if let Entry::Params { method, .. } = entry { Some(method.as_str()) } else { None }).collect();
    let events: BTreeSet<&str> = entries.iter().filter_map(|entry| if let Entry::Event { event, .. } = entry { Some(event.as_str()) } else { None }).collect();
    assert_eq!(for_each_method!(method_names), methods);
    assert_eq!(for_each_event!(event_names), events);
}

#[test]
fn a_call_that_takes_nothing_sends_an_empty_object() {
    assert_eq!(serde_json::to_string(&NoParams {}).expect("it writes"), "{}");
    assert_eq!(serde_json::from_str::<NoResult>(r#"{"later":"additions"}"#).expect("it reads"), NoResult {});
}

#[test]
fn fields_the_mirror_does_not_know_are_dropped_as_zod_drops_them() {
    let read: OnboardingState = serde_json::from_str(r#"{"completed":true,"since":"tomorrow"}"#).expect("it reads");
    assert_eq!(read, OnboardingState { completed: true });
}

#[test]
fn a_variant_nobody_declared_is_refused() {
    assert!(serde_json::from_str::<Tab>(r#"{"id":"a","kind":"terminal"}"#).is_err());
    assert!(serde_json::from_str::<ChatItem>(r#"{"id":"a","createdAt":0,"kind":"image"}"#).is_err());
    assert!(serde_json::from_str::<AgentId>(r#""Claude""#).is_err());
}

#[test]
fn a_nullable_field_is_written_as_null_and_an_optional_one_left_out() {
    let auth = AgentAuth { status: AgentAuthStatus::Unknown, account: None };
    assert_eq!(serde_json::to_string(&auth).expect("it writes"), r#"{"status":"unknown","account":null}"#);
    assert_eq!(serde_json::to_string(&SettingsPatch::default()).expect("it writes"), "{}");
}
