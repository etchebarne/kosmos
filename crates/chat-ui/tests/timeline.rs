//! The rules of how a conversation reads, case for case with the old renderer's tests.

use kosmos_chat::chat_presentation::compaction_label;
use kosmos_chat::timeline::{TimelineRow, WorkEntry, build_timeline, is_thinking, prompt_history};
use kosmos_chat::work_presentation::{reasoning_headline, reasoning_preview, tool_failed, tool_label, work_summary};
use kosmos_contracts::{
    AssistantItem, ChatItem, CompactionItem, CompactionStatus, CompactionTrigger, NoticeEnds, NoticeItem, NoticeLevel, ReasoningItem, ToolItem, ToolKind,
    ToolStatus, UserItem,
};

fn tool_item(id: &str, parent: Option<&str>) -> ToolItem {
    ToolItem {
        id: id.into(),
        created_at: 0.0,
        tool: ToolKind::Command,
        name: "Bash".into(),
        title: id.into(),
        status: ToolStatus::Completed,
        input: None,
        output: None,
        images: Vec::new(),
        diffs: Vec::new(),
        exit_code: None,
        parent_id: parent.map(str::to_owned),
    }
}

fn tool(id: &str, parent: Option<&str>) -> ChatItem {
    ChatItem::Tool(tool_item(id, parent))
}

fn user(id: &str, at: f64) -> ChatItem {
    ChatItem::User(UserItem { id: id.into(), created_at: at, text: id.into(), attachments: Vec::new(), steer: false })
}

fn steer(id: &str, at: f64) -> ChatItem {
    ChatItem::User(UserItem { id: id.into(), created_at: at, text: id.into(), attachments: Vec::new(), steer: true })
}

fn said(id: &str, at: f64) -> ChatItem {
    ChatItem::Assistant(AssistantItem { id: id.into(), created_at: at, text: id.into(), streaming: false })
}

fn saying(id: &str, at: f64) -> ChatItem {
    ChatItem::Assistant(AssistantItem { id: id.into(), created_at: at, text: id.into(), streaming: true })
}

fn reasoning(id: &str, text: &str) -> ReasoningItem {
    ReasoningItem { id: id.into(), created_at: 0.0, text: text.into(), streaming: false, duration_ms: None }
}

fn thought(id: &str, text: &str) -> ChatItem {
    ChatItem::Reasoning(reasoning(id, text))
}

fn notice(id: &str, at: f64, ends: Option<NoticeEnds>) -> ChatItem {
    ChatItem::Notice(NoticeItem { id: id.into(), created_at: at, level: NoticeLevel::Info, ends, text: id.into() })
}

fn compaction_item(id: &str, trigger: CompactionTrigger, status: CompactionStatus) -> CompactionItem {
    CompactionItem { id: id.into(), created_at: 0.0, trigger, status, before: None, after: None, detail: None }
}

fn compaction(id: &str, trigger: CompactionTrigger, status: CompactionStatus) -> ChatItem {
    ChatItem::Compaction(compaction_item(id, trigger, status))
}

/// A row as its id, and a work group as the ids of what's in it.
fn shape(rows: &[TimelineRow]) -> Vec<String> {
    rows.iter().map(|row| match row {
        TimelineRow::Work { entries, .. } => format!("[{}]", entries.iter().map(WorkEntry::id).collect::<Vec<_>>().join(",")),
        _ => row.id().into_owned(),
    }).collect()
}

#[test]
fn a_subagents_calls_sit_under_it_and_a_call_whose_parent_is_not_here_stands_alone() {
    let items = [tool("agent", None), tool("child", Some("agent")), tool("orphan", Some("missing"))];
    let timeline = build_timeline(&items, false);
    assert_eq!(shape(&timeline.turns[0].rows), ["[agent,orphan]"]);
    assert_eq!(timeline.children["agent"].iter().map(|child| child.id.as_str()).collect::<Vec<_>>(), ["child"]);
}

#[test]
fn a_finished_turn_folds_its_work_behind_one_line_leaving_the_answer_and_what_happened_to_the_thread() {
    let items = [user("u", 1_000.0), thought("r", "hm"), tool("a", None), said("mid", 2_000.0), tool("b", None), notice("compacted", 3_000.0, None), said("end", 63_000.0)];
    let timeline = build_timeline(&items, false);
    let turn = &timeline.turns[0];
    assert_eq!(shape(&turn.rows), ["[r,a]", "mid", "[b]", "compacted", "end"]);
    let fold = turn.fold.as_ref().expect("the turn's work folds");
    assert_eq!((fold.label.as_str(), fold.default_open), ("Worked for 1m 2s", false));
    assert_eq!(shape(&fold.visible), ["compacted", "end"]);
    assert!(matches!(turn.rows.last(), Some(TimelineRow::Assistant { last_word: true, .. })));
    assert!(matches!(turn.rows[1], TimelineRow::Assistant { last_word: false, .. }));
}

#[test]
fn a_compaction_that_was_asked_for_is_a_turn_of_its_own_and_the_agents_own_stays_in_the_turn_it_interrupted() {
    let items = [user("u", 1.0), said("end", 2.0), compaction("c", CompactionTrigger::User, CompactionStatus::Running)];
    let asked = build_timeline(&items, true);
    assert_eq!(asked.turns.iter().map(|turn| (turn.id, turn.active, turn.compaction)).collect::<Vec<_>>(), [("u", false, false), ("c", true, true)]);
    assert!(!is_thinking(&asked.turns[1], false));
    let items = [user("u", 1.0), tool("a", None), compaction("c", CompactionTrigger::Agent, CompactionStatus::Completed), tool("b", None), said("end", 2.0)];
    let own = build_timeline(&items, false);
    assert_eq!(own.turns.len(), 1);
    assert_eq!(shape(&own.turns[0].fold.as_ref().expect("the turn folds").visible), ["c", "end"]);
}

#[test]
fn an_idle_compaction_is_a_turn_of_its_own_too_and_history_before_the_first_prompt_is_a_turn_without_one() {
    let items = [said("old", 1.0), user("u", 2.0), said("end", 3.0), compaction("c", CompactionTrigger::Idle, CompactionStatus::Completed)];
    let timeline = build_timeline(&items, false);
    assert_eq!(timeline.turns.iter().map(|turn| (turn.id, turn.prompt.is_some(), turn.compaction)).collect::<Vec<_>>(), [("old", false, false), ("u", true, false), ("c", false, true)]);
}

#[test]
fn a_compactions_line_says_where_it_stands_and_what_it_saved() {
    let of = |trigger, status| compaction_item("c", trigger, status);
    assert_eq!(compaction_label(&of(CompactionTrigger::User, CompactionStatus::Running)), "Compacting context");
    let sized = CompactionItem { before: Some(250_000.0), after: Some(40_000.0), ..of(CompactionTrigger::User, CompactionStatus::Completed) };
    assert_eq!(compaction_label(&sized), "Context compacted 250k → 40k tokens");
    let idle = CompactionItem { before: Some(250_000.0), ..of(CompactionTrigger::Idle, CompactionStatus::Completed) };
    assert_eq!(compaction_label(&idle), "Context compacted while idle from 250k tokens");
    let failed = CompactionItem { detail: Some("Not enough messages to compact.".into()), ..of(CompactionTrigger::User, CompactionStatus::Failed) };
    assert_eq!(compaction_label(&failed), "Context compaction failed · Not enough messages to compact.");
    assert_eq!(compaction_label(&of(CompactionTrigger::User, CompactionStatus::Stopped)), "Context compaction stopped");
}

#[test]
fn work_a_steer_landed_in_folds_for_as_long_as_it_ran_before_the_steer_was_read_and_the_run_goes_on_under_the_steer() {
    let items = [user("u", 1_000.0), tool("a", None), steer("s", 9_000.0), saying("end", 10_000.0)];
    let timeline = build_timeline(&items, true);
    let turns: Vec<_> = timeline.turns.iter().map(|turn| (turn.id, turn.active, turn.fold.as_ref().map(|fold| fold.label.as_str()))).collect();
    assert_eq!(turns, [("u", false, Some("Worked for 8.0s")), ("s", true, None)]);
}

#[test]
fn a_turn_with_nothing_but_its_answer_has_nothing_to_fold_and_empty_thinking_is_not_work() {
    let items = [user("u", 1.0), thought("blank", "  "), said("end", 2.0)];
    let timeline = build_timeline(&items, false);
    assert!(timeline.turns[0].fold.is_none());
    assert_eq!(shape(&timeline.turns[0].rows), ["end"]);
}

#[test]
fn thinking_still_being_written_is_work_even_with_nothing_in_it_yet() {
    let streaming = ChatItem::Reasoning(ReasoningItem { streaming: true, ..reasoning("r", "") });
    let items = [user("u", 1.0), streaming];
    assert_eq!(shape(&build_timeline(&items, true).turns[0].rows), ["[r]"]);
}

#[test]
fn a_stopped_turn_says_so_and_stays_open_until_another_begins_and_a_failed_one_never_folds() {
    let stopped = vec![user("u1", 1_000.0), tool("a", None), notice("stop", 13_000.0, Some(NoticeEnds::Interrupted))];
    let alone = build_timeline(&stopped, false);
    let fold = alone.turns[0].fold.as_ref().expect("a stopped turn folds");
    assert_eq!((fold.label.as_str(), fold.default_open), ("You stopped after 12s", true));
    let followed = [stopped.clone(), vec![user("u2", 20_000.0)]].concat();
    assert!(!build_timeline(&followed, false).turns[0].fold.as_ref().expect("it still folds").default_open);
    let failed = [user("u", 1.0), tool("a", None), notice("boom", 2.0, Some(NoticeEnds::Failed))];
    assert!(build_timeline(&failed, false).turns[0].fold.is_none());
}

#[test]
fn a_fold_with_no_times_to_go_by_only_says_what_happened() {
    let untimed = [user("u", 0.0), tool("a", None), said("end", 5.0)];
    assert_eq!(build_timeline(&untimed, false).turns[0].fold.as_ref().map(|fold| fold.label.as_str()), Some("Worked"));
    let backwards = [user("u", 9.0), tool("a", None), notice("stop", 5.0, Some(NoticeEnds::Interrupted))];
    assert_eq!(build_timeline(&backwards, false).turns[0].fold.as_ref().map(|fold| fold.label.as_str()), Some("You stopped this response"));
}

#[test]
fn a_stopped_turn_with_only_its_stop_notice_has_nothing_to_fold() {
    let items = [user("u", 1.0), said("end", 2.0), notice("stop", 3.0, Some(NoticeEnds::Interrupted))];
    assert!(build_timeline(&items, false).turns[0].fold.is_none());
}

#[test]
fn the_running_turn_is_not_folded_its_newest_work_is_live_and_it_is_thinking_when_nothing_else_shows() {
    let items = [user("u1", 1.0), tool("old", None), said("done", 2.0), user("u2", 3.0), tool("a", None), said("mid", 4.0), tool("b", None)];
    let working = build_timeline(&items, true);
    let (earlier, active) = (&working.turns[0], &working.turns[1]);
    assert!(earlier.fold.is_some());
    assert!(active.active && active.fold.is_none());
    assert_eq!(active.rows.iter().map(|row| matches!(row, TimelineRow::Work { live: true, .. })).collect::<Vec<_>>(), [false, false, true]);
    assert!(matches!(active.rows[1], TimelineRow::Assistant { last_word: false, .. }));
    assert!(!is_thinking(active, false));
    let partial = [user("u", 1.0), said("partial", 2.0)];
    let waiting = build_timeline(&partial, true);
    assert!(is_thinking(&waiting.turns[0], false));
    assert!(!is_thinking(&waiting.turns[0], true));
    let writing = [user("u", 1.0), saying("writing", 2.0)];
    assert!(!is_thinking(&build_timeline(&writing, true).turns[0], false));
    let begun = [user("u", 1.0)];
    assert!(is_thinking(&build_timeline(&begun, true).turns[0], false));
    assert!(!is_thinking(&build_timeline(&begun, false).turns[0], false));
}

#[test]
fn a_group_of_work_reads_as_a_sentence_of_its_two_main_kinds() {
    let of = |kind: ToolKind, title: &str| ToolItem { tool: kind, ..tool_item(title, None) };
    let summary = |tools: &[ToolItem]| work_summary(&tools.iter().map(WorkEntry::Tool).collect::<Vec<_>>());
    let mixed = [of(ToolKind::Command, "ls"), of(ToolKind::Command, "pwd"), of(ToolKind::Read, "a.ts"), of(ToolKind::Read, "a.ts"), of(ToolKind::Search, "x"), of(ToolKind::Mcp, "y")];
    assert_eq!(summary(&mixed), "Ran 2 commands, read 1 file, and performed 2 other actions");
    assert_eq!(summary(&[of(ToolKind::Edit, "a.ts"), of(ToolKind::Edit, "b.ts")]), "Edited 2 files");
    assert_eq!(summary(&[of(ToolKind::Read, "a.ts"), of(ToolKind::Command, "ls")]), "Ran 1 command and read 1 file");
    assert_eq!(summary(&[of(ToolKind::Fetch, "a"), of(ToolKind::Agent, "b"), of(ToolKind::Other, "c")]), "Fetched 1 page, ran 1 subagent, and performed 1 other action");
    let (first, second) = (reasoning("a", "hm"), reasoning("b", "hm"));
    assert_eq!(work_summary(&[WorkEntry::Reasoning(&first), WorkEntry::Reasoning(&second)]), "Thought (×2)");
    assert_eq!(work_summary(&[WorkEntry::Reasoning(&first)]), "Thought");
}

#[test]
fn a_tools_line_is_in_the_tense_of_where_it_stands_and_a_non_zero_exit_is_a_failure() {
    let read = ToolItem { tool: ToolKind::Read, ..tool_item("/repo/src/a.ts", None) };
    assert_eq!(tool_label(&read, "/repo"), "Read src/a.ts");
    assert_eq!(tool_label(&ToolItem { status: ToolStatus::Running, ..read.clone() }, "/repo"), "Reading src/a.ts");
    assert_eq!(tool_label(&tool_item("pnpm test\n--watch", None), "/repo"), "pnpm test");
    assert_eq!(tool_label(&ToolItem { tool: ToolKind::Search, status: ToolStatus::Running, ..tool_item("TODO", None) }, "/repo"), "Searching TODO");
    assert_eq!(tool_label(&tool_item("", None), "/repo"), "Bash");
    assert!(tool_failed(&ToolItem { exit_code: Some(1.0), ..tool_item("x", None) }));
    assert!(tool_failed(&ToolItem { status: ToolStatus::Declined, ..tool_item("x", None) }));
    assert!(!tool_failed(&ToolItem { exit_code: Some(0.0), ..tool_item("x", None) }));
    assert!(!tool_failed(&tool_item("x", None)));
}

#[test]
fn thinking_shows_as_one_plain_line_and_live_as_its_newest_heading() {
    assert_eq!(reasoning_preview("**Plan**\n\nLook at `a.ts`  first."), "Plan Look at a.ts first.");
    assert_eq!(reasoning_headline("**Reading**\n\ntext\n\n**Fixing the bug**\n\nmore"), "Fixing the bug");
    assert_eq!(reasoning_headline("Looking around. Then more."), "Looking around.");
    assert_eq!(reasoning_headline("No end to this v1.2 thought"), "No end to this v1.2 thought");
    assert_eq!(reasoning_headline("**open\nacross lines** and on"), "open across lines and on");
    assert_eq!(reasoning_headline(""), "");
    assert_eq!(reasoning_preview(&"é".repeat(2_000)).chars().count(), 240);
}

#[test]
fn prompt_history_is_the_users_messages_with_repeats_in_a_row_counted_once() {
    let items = [user("a", 1.0), said("x", 2.0), user("a", 3.0), user("b", 4.0), user("a", 5.0)];
    assert_eq!(prompt_history(&items), ["a", "b", "a"]);
}
