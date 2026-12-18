use kosmos_contracts::*;

fn assistant(id: &str, text: &str) -> ChatItem {
    ChatItem::Assistant(AssistantItem { id: id.to_owned(), created_at: 1.0, text: text.to_owned(), streaming: true })
}

fn tool(id: &str, output: Option<&str>) -> ChatItem {
    ChatItem::Tool(ToolItem {
        id: id.to_owned(),
        created_at: 2.0,
        tool: ToolKind::Command,
        name: "Bash".to_owned(),
        title: "ls".to_owned(),
        status: ToolStatus::Running,
        input: None,
        output: output.map(str::to_owned),
        images: vec![],
        diffs: vec![],
        exit_code: None,
        parent_id: None,
    })
}

fn snapshot(revision: u64, items: Vec<ChatItem>) -> ChatSnapshot {
    ChatSnapshot { thread_id: "claude:abc".to_owned(), agent: AgentId::Claude, cwd: "/w".to_owned(), revision, items, state: IDLE_CHAT_STATE }
}

fn changed(revision: u64, change: ChatChange) -> ChatChanged {
    ChatChanged { thread_id: "claude:abc".to_owned(), revision, change }
}

fn text(item_id: &str, text: &str) -> ChatChange {
    ChatChange::Text { item_id: item_id.to_owned(), text: text.to_owned() }
}

fn output(item_id: &str, text: &str) -> ChatChange {
    ChatChange::Output { item_id: item_id.to_owned(), text: text.to_owned() }
}

#[test]
fn a_change_the_snapshot_already_holds_changes_nothing() {
    let held = snapshot(5, vec![assistant("a", "He")]);
    assert_eq!(apply_chat_change(&held, &changed(5, text("a", "llo"))), held);
    assert_eq!(apply_chat_change(&held, &changed(4, ChatChange::Items { items: vec![] })), held);
}

#[test]
fn a_change_applied_twice_is_the_change_once() {
    let once = apply_chat_change(&snapshot(5, vec![assistant("a", "He")]), &changed(6, text("a", "llo")));
    assert_eq!(once, snapshot(6, vec![assistant("a", "Hello")]));
    assert_eq!(apply_chat_change(&once, &changed(6, text("a", "llo"))), once);
}

#[test]
fn an_item_is_added_or_takes_the_place_of_the_one_with_its_id() {
    let added = apply_chat_change(&snapshot(0, vec![assistant("a", "one")]), &changed(1, ChatChange::Item { item: tool("t", None) }));
    assert_eq!(added.items, [assistant("a", "one"), tool("t", None)]);
    let replaced = apply_chat_change(&added, &changed(2, ChatChange::Item { item: assistant("a", "two") }));
    assert_eq!(replaced.items, [assistant("a", "two"), tool("t", None)]);
}

#[test]
fn text_goes_to_what_is_said_and_output_to_tools() {
    let held = snapshot(0, vec![assistant("a", "He"), tool("t", None)]);
    let streamed = [changed(1, output("t", "file")), changed(2, output("t", "s")), changed(3, text("t", "x")), changed(4, output("a", "x"))];
    let next = streamed.iter().fold(held, |snapshot, change| apply_chat_change(&snapshot, change));
    assert_eq!(next, snapshot(4, vec![assistant("a", "He"), tool("t", Some("files"))]));
}

#[test]
fn a_change_to_an_item_that_isnt_there_still_counts() {
    let next = apply_chat_change(&snapshot(0, vec![]), &changed(7, text("gone", "x")));
    assert_eq!(next, snapshot(7, vec![]));
}

#[test]
fn a_slash_command_is_a_slash_and_a_name_alone_or_before_whitespace() {
    let none: [ChatAttachment; 0] = [];
    assert!(is_slash_command("  /review src", &none));
    assert!(is_slash_command("/a:b-c_d", &none));
    assert!(!is_slash_command("/", &none));
    assert!(!is_slash_command("/x.y", &none));
    assert!(!is_slash_command("say /x", &none));
    assert!(!is_slash_command("/review", &["a file"]));
}

#[test]
fn the_compact_command_is_bare_and_in_any_case() {
    let none: [ChatAttachment; 0] = [];
    assert!(is_compact_command(" /Compact\n", &none));
    assert!(!is_compact_command("/compact now", &none));
    assert!(!is_compact_command("/compact", &["a file"]));
}

// JavaScript's whitespace and Rust's differ by these two characters; the server's is the one that counts.
#[test]
fn whitespace_is_what_javascript_takes_for_it() {
    let none: [ChatAttachment; 0] = [];
    assert!(is_compact_command("\u{feff}/compact", &none));
    assert!(!is_compact_command("/compact\u{85}", &none));
    assert!(is_slash_command("/x\u{feff}y", &none));
    assert!(!is_slash_command("/x\u{85}y", &none));
}
