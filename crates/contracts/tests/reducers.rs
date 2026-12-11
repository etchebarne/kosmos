//! Replays `fixtures/reducers.json`: states, the changes applied to them, and what the TypeScript
//! reducers made of each, written by `packages/contracts/tests/rust-mirror.test.ts`. The client lays
//! its own changes over the server's snapshots with these, so they must agree to the letter.

use std::fmt::Debug;

use kosmos_contracts::*;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

#[derive(Deserialize)]
struct Step {
    change: Value,
    expected: Value,
}

#[derive(Deserialize)]
struct Message {
    text: String,
    attachments: Vec<ChatAttachment>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Case {
    Walk {
        reducer: String,
        state: Value,
        #[serde(default)]
        steps: Vec<Step>,
        #[serde(default)]
        branches: Vec<Step>,
    },
    Predicate { predicate: String, message: Message, expected: bool },
}

fn cases() -> Vec<Case> {
    serde_json::from_str(include_str!("fixtures/reducers.json")).expect("the fixture is a list of cases")
}

fn read<T: DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).unwrap_or_else(|error| panic!("{error}: {value}"))
}

/// What the change leaves of the state, which must be what TypeScript left of it.
fn step<State, Change>(state: &State, step: &Step, apply: &impl Fn(&State, &Change) -> State) -> State
where
    State: DeserializeOwned + PartialEq + Debug,
    Change: DeserializeOwned + Debug,
{
    let change: Change = read(&step.change);
    let next = apply(state, &change);
    assert_eq!(next, read::<State>(&step.expected), "after {change:?} on {state:?}");
    next
}

/// Each branch applied to the state itself, then each step to what the one before left.
fn replay<State, Change>(walk: &Walk, apply: impl Fn(&State, &Change) -> State) -> usize
where
    State: DeserializeOwned + PartialEq + Debug,
    Change: DeserializeOwned + Debug,
{
    let start: State = read(walk.state);
    walk.branches.iter().for_each(|branch| drop(step(&start, branch, &apply)));
    walk.steps.iter().fold(start, |state, next| step(&state, next, &apply));
    walk.branches.len() + walk.steps.len()
}

struct Walk<'a> {
    state: &'a Value,
    steps: &'a [Step],
    branches: &'a [Step],
}

fn replay_walk(reducer: &str, walk: &Walk) -> usize {
    match reducer {
        "jobOutput" => replay(walk, apply_job_output),
        "settingsPatch" => replay(walk, apply_settings_patch),
        "chatChange" => replay(walk, apply_chat_change),
        "layoutEdit" => replay(walk, apply_layout_edit),
        "workspacesChange" => replay(walk, apply_workspaces_change),
        other => panic!("no Rust reducer mirrors {other}"),
    }
}

fn replayed(case: &Case) -> usize {
    match case {
        Case::Walk { reducer, state, steps, branches } => replay_walk(reducer, &Walk { state, steps, branches }),
        Case::Predicate { .. } => 0,
    }
}

fn holds(predicate: &str, message: &Message) -> bool {
    match predicate {
        "isSlashCommand" => is_slash_command(&message.text, &message.attachments),
        "isCompactCommand" => is_compact_command(&message.text, &message.attachments),
        other => panic!("no Rust predicate mirrors {other}"),
    }
}

#[test]
fn every_reducer_leaves_what_the_typescript_one_does() {
    let steps: usize = cases().iter().map(replayed).sum();
    assert!(steps > 500, "only {steps} steps were replayed");
}

#[test]
fn every_predicate_answers_as_the_typescript_one_does() {
    for case in cases() {
        if let Case::Predicate { predicate, message, expected } = case {
            assert_eq!(holds(&predicate, &message), expected, "{predicate} of {:?}", message.text);
        }
    }
}
