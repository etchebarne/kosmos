use chrono::{Local, TimeZone};
use kosmos_chat::chat_presentation::{display_path, format_duration, format_elapsed, format_file_size, format_time, format_timestamp, format_tokens, middle_truncate};
use kosmos_chat::diff_lines::{DiffLine, Sign, count_changes, diff_lines};
use kosmos_chat::greeting::greeting;
use kosmos_chat::idle_compaction::idle_compaction_offer;
use kosmos_contracts::{ChatState, ChatStatus, ChatUsage, FileDiff, IDLE_CHAT_STATE, IdleCompaction, QueuedMessage};

#[test]
fn paths_read_from_the_threads_folder() {
    assert_eq!(display_path("/repo/src/a.ts", "/repo"), "src/a.ts");
    assert_eq!(display_path("/repo", "/repo"), ".");
    assert_eq!(display_path("/repository/a.ts", "/repo"), "/repository/a.ts");
    assert_eq!(display_path("/home/sam/notes.md", "/repo"), "~/notes.md");
    assert_eq!(display_path("/Users/sam", "/repo"), "~");
    assert_eq!(display_path("/home/", "/repo"), "/home/");
}

#[test]
fn durations_clocks_and_token_counts_stay_short() {
    assert_eq!([40.0, 3_400.0, 9_960.0, 125_000.0, 3_780_000.0].map(format_duration), ["0.1s", "3.4s", "10s", "2m 5s", "1h 3m"]);
    assert_eq!([900.0, 59_900.0, 61_000.0, -5.0].map(format_elapsed), ["0s", "59s", "1m 1s", "0s"]);
    assert_eq!([950.0, 12_400.0, 1_200_000.0].map(format_tokens), ["950", "12k", "1.2M"]);
    assert_eq!([940, 11_400, 2_400_000].map(format_file_size), ["940 B", "11 KB", "2.4 MB"]);
}

#[test]
fn a_long_name_is_cut_in_the_middle_keeping_its_extension() {
    assert_eq!(middle_truncate("short.png", 36), "short.png");
    let cut = middle_truncate("a-very-long-screenshot-name-from-yesterday-evening.png", 36);
    assert_eq!(cut, "a-very-long-screensho…ay-evening.png");
    assert_eq!(cut.chars().count(), 36);
}

fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> f64 {
    Local.with_ymd_and_hms(year, month, day, hour, minute, 0).earliest().expect("a time that exists here").timestamp_millis() as f64
}

#[test]
fn a_timestamp_is_the_time_today_and_says_so_when_it_is_older() {
    let now = at(2026, 3, 3, 15, 0);
    let (morning, last_night) = (at(2026, 3, 3, 9, 5), at(2026, 3, 2, 23, 50));
    assert_eq!(format_time(morning), "9:05");
    assert_eq!(format_timestamp(morning, now), "9:05");
    assert_eq!(format_timestamp(last_night, now), "yesterday at 23:50");
    assert_eq!(format_timestamp(at(2026, 2, 1, 9, 5), now), "1 Feb 2026, 9:05");
}

fn diff(old_text: Option<&str>, new_text: Option<&str>, patch: Option<&str>) -> FileDiff {
    FileDiff { path: "a".into(), old_text: old_text.map(str::to_owned), new_text: new_text.map(str::to_owned), patch: patch.map(str::to_owned) }
}

fn line(sign: Sign, text: &str) -> DiffLine {
    DiffLine { sign, text: text.into() }
}

#[test]
fn old_and_new_text_compare_line_by_line_keeping_only_nearby_context() {
    let before = (0..12).map(|index| format!("line {index}")).collect::<Vec<_>>().join("\n");
    let lines = diff_lines(&diff(Some(&before), Some(&before.replace("line 6", "line six")), None));
    assert_eq!(count_changes(&lines), (1, 1));
    assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), ["line 3", "line 4", "line 5", "line 6", "line six", "line 7", "line 8", "line 9"]);
}

#[test]
fn a_new_file_is_all_additions_and_a_patch_is_shown_as_the_agent_gave_it() {
    assert_eq!(diff_lines(&diff(None, Some("one\ntwo\n"), None)), [line(Sign::Added, "one"), line(Sign::Added, "two")]);
    assert_eq!(diff_lines(&diff(Some("one\n"), None, None)), [line(Sign::Removed, "one")]);
    let patch = "--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old\n+new\n same";
    let shown = [line(Sign::Context, "@@ -1 +1 @@"), line(Sign::Removed, "old"), line(Sign::Added, "new"), line(Sign::Context, "same")];
    assert_eq!(diff_lines(&diff(None, None, Some(patch))), shown);
}

#[test]
fn text_too_long_to_compare_is_shown_as_replaced_whole() {
    let before = (0..601).map(|index| format!("old {index}")).collect::<Vec<_>>().join("\n");
    assert_eq!(count_changes(&diff_lines(&diff(Some(&before), Some("new"), None))), (1, 601));
}

fn cold() -> ChatState {
    ChatState { usage: Some(ChatUsage { used: 250_000.0, max: Some(1_000_000.0) }), cache_expires_at: Some(1_000.0), ..IDLE_CHAT_STATE }
}

#[test]
fn a_long_thread_whose_cache_has_run_out_is_offered_by_its_size() {
    assert_eq!(idle_compaction_offer(&cold(), IdleCompaction::OnReturn, 1_000.0), Some(250_000));
}

#[test]
fn nothing_is_offered_while_the_cache_holds_for_a_short_thread_with_work_under_way_or_when_it_is_not_wanted() {
    let offer = |state: ChatState, mode| idle_compaction_offer(&state, mode, 5_000.0);
    assert_eq!(idle_compaction_offer(&cold(), IdleCompaction::OnReturn, 999.0), None);
    assert_eq!(offer(ChatState { cache_expires_at: None, ..cold() }, IdleCompaction::OnReturn), None);
    assert_eq!(offer(ChatState { usage: Some(ChatUsage { used: 199_999.0, max: None }), ..cold() }, IdleCompaction::OnReturn), None);
    assert_eq!(offer(ChatState { status: ChatStatus::Running, ..cold() }, IdleCompaction::OnReturn), None);
    let queued = vec![QueuedMessage { id: "q".into(), text: "next".into(), attachments: Vec::new() }];
    assert_eq!(offer(ChatState { queued, ..cold() }, IdleCompaction::OnReturn), None);
    assert_eq!(offer(cold(), IdleCompaction::BeforeCacheExpires), None);
    assert_eq!(offer(cold(), IdleCompaction::Off), None);
}

#[test]
fn a_greeting_fits_its_hour_and_day_and_a_tab_keeps_its_own() {
    use chrono::Weekday;
    assert_eq!(greeting(9, Weekday::Tue, "tab-1"), greeting(9, Weekday::Tue, "tab-1"));
    let asked = |hour, day| (0..200).map(|tab| greeting(hour, day, &format!("tab-{tab}"))).collect::<std::collections::HashSet<_>>();
    assert!(asked(9, Weekday::Tue).contains("Coffee first, then code?") && !asked(9, Weekday::Tue).contains("Still up?"));
    assert!(asked(23, Weekday::Tue).contains("Still up?") && asked(3, Weekday::Tue).contains("Still up?"));
    assert!(asked(14, Weekday::Fri).contains("Deploy on a Friday? Bold.") && !asked(14, Weekday::Thu).contains("Deploy on a Friday? Bold."));
    assert!(asked(20, Weekday::Sun).contains("Weekend project?") && asked(20, Weekday::Sun).contains("Evening session?"));
    assert_eq!(asked(14, Weekday::Wed).len(), 13);
}
