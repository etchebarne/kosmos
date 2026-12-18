//! Conversations made up for the gallery: each is what a server would have said.

use kosmos_contracts::{
    AgentId, ApprovalIntent, ApprovalOption, ApprovalRequest, AssistantItem, ChatAttachment, ChatItem, ChatRequest, ChatSnapshot, ChatState, ChatStatus,
    ChatUsage, CompactionItem, CompactionStatus, CompactionTrigger, FileDiff, IDLE_CHAT_STATE, NoticeEnds, NoticeItem, NoticeLevel, PlanEntry,
    PlanEntryStatus, PlanItem, Question, QuestionOption, QuestionRequest, QueuedMessage, ReasoningItem, ToolItem, ToolKind, ToolStatus, UserItem,
};

pub const THREAD: &str = "claude:gallery";
pub const CWD: &str = "/home/sam/code/kosmos";

const MINUTE: f64 = 60_000.0;

const ANSWER: &str = "The fold label was computed from the **last item** of the turn, so a steer that landed mid-run made it read too long.

## What changed

- `turnFold` now ends at the steer when one follows
- the label falls back to `Worked` when the history has no times

```rust
fn elapsed_between(from: Option<f64>, to: Option<f64>) -> Option<f64> {
    let (from, to) = (from?, to?);
    (from != 0.0 && to >= from).then_some(to - from)
}
```

| Case | Before | After |
| --- | --- | --- |
| Steered turn | `Worked for 1m 2s` | `Worked for 8.0s` |
| No timestamps | `Worked for 0.1s` | `Worked` |

Run `pnpm check` to see it pass:

```
pnpm check
```";

fn user(id: &str, at: f64, text: &str) -> ChatItem {
    ChatItem::User(UserItem { id: id.into(), created_at: at, text: text.into(), attachments: Vec::new(), steer: false })
}

fn said(id: &str, at: f64, text: &str, streaming: bool) -> ChatItem {
    ChatItem::Assistant(AssistantItem { id: id.into(), created_at: at, text: text.into(), streaming })
}

fn thought(id: &str, text: &str, streaming: bool) -> ChatItem {
    ChatItem::Reasoning(ReasoningItem { id: id.into(), created_at: 0.0, text: text.into(), streaming, duration_ms: None })
}

fn tool(id: &str, kind: ToolKind, name: &str, title: &str) -> ToolItem {
    ToolItem { id: id.into(), created_at: 0.0, tool: kind, name: name.into(), title: title.into(), status: ToolStatus::Completed, input: None, output: None, images: Vec::new(), diffs: Vec::new(), exit_code: None, parent_id: None }
}

fn notice(id: &str, at: f64, level: NoticeLevel, ends: Option<NoticeEnds>, text: &str) -> ChatItem {
    ChatItem::Notice(NoticeItem { id: id.into(), created_at: at, level, ends, text: text.into() })
}

fn edit(id: &str) -> ChatItem {
    let old = "function foldLabel(elapsed: number): string {\n  return `Worked for ${formatDuration(elapsed)}`;\n}\n";
    let new = "function foldLabel(elapsed: number | null): string {\n  if (elapsed === null) return \"Worked\";\n  return `Worked for ${formatDuration(elapsed)}`;\n}\n";
    let diff = FileDiff { path: format!("{CWD}/src/timeline.ts"), old_text: Some(old.into()), new_text: Some(new.into()), patch: None };
    ChatItem::Tool(ToolItem { diffs: vec![diff], ..tool(id, ToolKind::Edit, "Edit", &format!("{CWD}/src/timeline.ts")) })
}

fn command(id: &str, title: &str, output: &str, exit_code: f64) -> ChatItem {
    let status = if exit_code == 0.0 { ToolStatus::Completed } else { ToolStatus::Failed };
    ChatItem::Tool(ToolItem { input: Some(title.into()), output: Some(output.into()), exit_code: Some(exit_code), status, ..tool(id, ToolKind::Command, "Bash", title) })
}

fn read(id: &str, path: &str) -> ChatItem {
    ChatItem::Tool(tool(id, ToolKind::Read, "Read", &format!("{CWD}/{path}")))
}

fn first_turn(now: f64) -> Vec<ChatItem> {
    vec![
        user("u1", now - 50.0 * MINUTE, "Why does the fold say a steered turn worked for a minute?"),
        thought("r1", "**Reading the timeline**\n\nThe label comes from `turnFold`. Look at what it takes as the end.", false),
        read("t1", "src/timeline.ts"),
        read("t2", "tests/chat-presentation.test.ts"),
        ChatItem::Tool(tool("t3", ToolKind::Search, "Grep", "elapsedBetween")),
        said("a1", now - 49.0 * MINUTE, "It measures to the turn's last item. I'll end it at the steer instead.", false),
    ]
}

fn second_turn(now: f64) -> Vec<ChatItem> {
    let plan = PlanItem {
        id: "p1".into(),
        created_at: 0.0,
        entries: vec![
            PlanEntry { text: "End the fold at the steer".into(), status: PlanEntryStatus::Completed },
            PlanEntry { text: "Cover it with a test".into(), status: PlanEntryStatus::InProgress },
            PlanEntry { text: "Run the checks".into(), status: PlanEntryStatus::Pending },
        ],
    };
    vec![
        user("u2", now - 12.0 * MINUTE, "Go ahead, and keep the label honest when there are no timestamps."),
        thought("r2", "Two cases: a steer follows, or the history has no times at all.", false),
        edit("t4"),
        command("t5", "pnpm vitest run chat-presentation", "✓ tests/chat-presentation.test.ts (31 tests) 48ms\n\nTest Files  1 passed (1)\n     Tests  31 passed (31)", 0.0),
        ChatItem::Plan(plan),
        said("a2", now - 10.0 * MINUTE, ANSWER, false),
    ]
}

fn chat(items: Vec<ChatItem>, state: ChatState) -> ChatSnapshot {
    ChatSnapshot { thread_id: THREAD.into(), agent: AgentId::Claude, cwd: CWD.into(), revision: 1, items, state }
}

fn idle() -> ChatState {
    ChatState { usage: Some(ChatUsage { used: 48_200.0, max: Some(200_000.0) }), ..IDLE_CHAT_STATE }
}

fn running(now: f64, since: f64) -> ChatState {
    ChatState { status: ChatStatus::Running, turn_started_at: Some(now - since), ..idle() }
}

pub fn finished(now: f64) -> ChatSnapshot {
    chat([first_turn(now), second_turn(now)].concat(), idle())
}

pub fn streaming(now: f64) -> ChatSnapshot {
    let live = vec![
        user("u3", now - 12_400.0, "Now port the same rule to the Rust client."),
        said("a3", now - 11_000.0, "I'll mirror `turnFold` in `timeline.rs`, then", false),
        read("t6", "crates/chat-ui/src/timeline.rs"),
        ChatItem::Tool(ToolItem { status: ToolStatus::Running, ..tool("t7", ToolKind::Command, "Bash", "cargo test -p kosmos-chat timeline") }),
    ];
    chat([first_turn(now), live].concat(), running(now, 12_400.0))
}

pub fn writing(now: f64) -> ChatSnapshot {
    let live = vec![
        user("u3", now - 31_000.0, "Now port the same rule to the Rust client."),
        read("t6", "crates/chat-ui/src/timeline.rs"),
        command("t7", "cargo test -p kosmos-chat timeline", "test result: ok. 16 passed", 0.0),
        said("a3", now - 2_000.0, "The rule is ported. Each turn is cut from an index of the conversation, so a long thread is only read where it", true),
    ];
    chat([first_turn(now), live].concat(), running(now, 31_000.0))
}

pub fn thinking(now: f64) -> ChatSnapshot {
    let live = vec![user("u3", now - 3_000.0, "Now port the same rule to the Rust client.")];
    let steer = QueuedMessage { id: "s1".into(), text: "Keep the old tests as they are.".into(), attachments: Vec::new() };
    chat([first_turn(now), live].concat(), ChatState { steering: vec![steer], ..running(now, 3_000.0) })
}

pub fn failed(now: f64) -> ChatSnapshot {
    let turn = vec![
        user("u3", now - 4.0 * MINUTE, "Run the whole suite."),
        command("t8", "pnpm check", "tests/timeline.test.ts > folds\nAssertionError: expected 'Worked for 1m 2s' to be 'Worked for 8.0s'", 1.0),
        notice("n1", now - 3.0 * MINUTE, NoticeLevel::Error, Some(NoticeEnds::Failed), "The agent's process exited unexpectedly (code 1).\nIts last words: rate limit reached, try again in 12 minutes."),
    ];
    chat([first_turn(now), turn].concat(), ChatState { queue_held: true, ..idle() })
}

pub fn stopped(now: f64) -> ChatSnapshot {
    let turn = vec![
        user("u3", now - 4.0 * MINUTE, "Rewrite every test in the folder."),
        read("t9", "tests/chat-presentation.test.ts"),
        said("a4", now - 3.5 * MINUTE, "Starting with the timeline tests.", false),
        notice("n2", now - 3.4 * MINUTE, NoticeLevel::Info, Some(NoticeEnds::Interrupted), "Interrupted"),
        notice("n3", now - 3.3 * MINUTE, NoticeLevel::Info, None, "Model changed to Fable 5.2"),
        ChatItem::Compaction(CompactionItem { id: "c1".into(), created_at: now - 2.0 * MINUTE, trigger: CompactionTrigger::User, status: CompactionStatus::Completed, before: Some(250_000.0), after: Some(40_000.0), detail: None }),
    ];
    chat([first_turn(now), turn].concat(), idle())
}

pub fn approval(now: f64) -> ChatSnapshot {
    let turn = vec![
        user("u3", now - 20_000.0, "Clean the build output."),
        ChatItem::Tool(ToolItem { status: ToolStatus::Running, ..tool("t10", ToolKind::Command, "Bash", "rm -rf target dist") }),
    ];
    let option = |id: &str, label: &str, intent| ApprovalOption { id: id.into(), label: label.into(), intent };
    let request = ApprovalRequest {
        id: "approve".into(),
        item_id: Some("t10".into()),
        title: "Run a command outside the sandbox?".into(),
        detail: Some("rm -rf target dist".into()),
        options: vec![option("yes", "Allow", ApprovalIntent::Allow), option("always", "Always allow rm", ApprovalIntent::AllowAlways), option("no", "Deny", ApprovalIntent::Deny)],
    };
    chat([first_turn(now), turn].concat(), ChatState { requests: vec![ChatRequest::Approval(request)], ..running(now, 20_000.0) })
}

pub fn question(now: f64) -> ChatSnapshot {
    let turn = vec![user("u3", now - 9_000.0, "Add a settings page."), said("a5", now - 5_000.0, "Before I start, two things to settle.", false)];
    let option = |label: &str, about: &str| QuestionOption { label: label.into(), description: Some(about.into()) };
    let first = Question {
        id: "where".into(),
        header: None,
        question: "Where should the settings page live?".into(),
        options: vec![option("A dialog", "Opens over the workspace, as it does today"), option("A tab", "Sits beside threads in the pane"), option("A window", "Its own window, remembered between launches")],
        multi_select: false,
    };
    let second = Question { id: "sections".into(), header: None, question: "Which sections first?".into(), options: vec![option("Appearance", "Theme, font, corners"), option("Agents", "Install and sign in")], multi_select: true };
    let request = QuestionRequest { id: "ask".into(), questions: vec![first, second] };
    chat([first_turn(now), turn].concat(), ChatState { requests: vec![ChatRequest::Question(request)], ..running(now, 9_000.0) })
}

pub fn queued(now: f64) -> ChatSnapshot {
    let wait = |id: &str, text: &str| QueuedMessage { id: id.into(), text: text.into(), attachments: Vec::new() };
    let shot = ChatAttachment { name: "after.png".into(), media_type: "image/png".into(), path: "/tmp/after.png".into() };
    let queue = vec![
        wait("q1", "Then update the changelog."),
        wait("q2", "And bump the version to 0.4.0 in every package, the desktop app included, so the release notes and the about box agree."),
        QueuedMessage { id: "q3".into(), text: String::new(), attachments: vec![shot] },
        wait("q4", "Open a pull request when the checks pass."),
        wait("q5", "Ping me when it's merged."),
    ];
    let mut chat = streaming(now);
    chat.state.queued = queue;
    chat
}

pub fn attachments(now: f64) -> ChatSnapshot {
    let file = |name: &str, media_type: &str| ChatAttachment { name: name.into(), media_type: media_type.into(), path: format!("/tmp/{name}") };
    let attachments = vec![file("before.png", "image/png"), file("timeline.ts", "text/typescript"), file("notes-from-the-design-review.md", "text/markdown")];
    let prompt = UserItem { id: "u9".into(), created_at: now - MINUTE, text: "Compare [Image: before.png] with what [File: timeline.ts] does now.".into(), attachments, steer: false };
    let paste = (1..=40).map(|line| format!("line {line} of a long paste that goes on")).collect::<Vec<_>>().join("\n");
    let steer = UserItem { id: "u10".into(), created_at: now - 30_000.0, text: paste, attachments: Vec::new(), steer: true };
    chat(vec![ChatItem::User(prompt), said("a9", now - 50_000.0, "", false), ChatItem::User(steer), said("a10", now - 20_000.0, "They match.", false)], idle())
}

pub const SCREENSHOT: &str = "shots/timeline.png";
pub const TALL_SHOT: &str = "/tmp/kosmos/tall.png";
/// A tool call with a picture, which a scene opens to show it.
pub const PICTURE_CALL: &str = "t-shot";
pub const PICTURE_TURN_FOLD: &str = "u11:fold";

/// Pictures in a reply and in a tool call: one drawn, one too tall for its own size, one that isn't there.
pub fn pictures(now: f64) -> ChatSnapshot {
    let shot = ToolItem { images: vec![TALL_SHOT.into()], ..tool(PICTURE_CALL, ToolKind::Read, "Read", TALL_SHOT) };
    let reply = format!("Here is the timeline after the change:\n\n![The timeline]({SCREENSHOT})\n\nThe one from before is gone: ![The old timeline](shots/before.png)");
    chat(vec![user("u11", now - MINUTE, "Show me how it looks now."), ChatItem::Tool(shot), said("a11", now - 20_000.0, &reply, false)], idle())
}

/// An old thread: `turns` prompts, each with work and an answer.
pub fn long(now: f64, turns: usize) -> ChatSnapshot {
    let turn = |index: usize| {
        let at = now - (turns - index) as f64 * MINUTE;
        vec![
            user(&format!("u{index}"), at, &format!("Question {index}: what does step {index} do?")),
            thought(&format!("r{index}"), "Looking at the step.", false),
            read(&format!("ta{index}"), "src/timeline.ts"),
            command(&format!("tb{index}"), "pnpm check", "ok", 0.0),
            said(&format!("a{index}"), at + 20_000.0, &format!("Step {index} cuts the conversation into turns.\n\nIt keeps the *answer* and folds the rest."), false),
        ]
    };
    chat((0..turns).flat_map(turn).collect(), idle())
}
