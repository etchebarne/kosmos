//! How a thread is named and ordered wherever it's listed.

use kosmos_contracts::{ChatState, ChatStatus, ThreadSummary};

const MINUTE: f64 = 60_000.0;
const HOUR: f64 = 60.0 * MINUTE;
const DAY: f64 = 24.0 * HOUR;

/// What a thread is doing now, worth showing wherever it's named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadActivity {
    Working,
    Waiting,
}

/// Waiting when the agent asks the user something, working while a turn runs here or in another app.
/// An open conversation's own state knows first; the index says it for threads never opened here.
pub fn thread_activity(thread: Option<&ThreadSummary>, chat: Option<&ChatState>) -> Option<ThreadActivity> {
    if chat.is_some_and(|chat| !chat.requests.is_empty()) {
        return Some(ThreadActivity::Waiting);
    }
    let running = chat.is_some_and(|chat| chat.status == ChatStatus::Running) || thread.is_some_and(|thread| thread.running.is_some());
    running.then_some(ThreadActivity::Working)
}

/// Whether the thread ran in that folder or anywhere inside it.
pub fn in_folder(thread: &ThreadSummary, folder: &str) -> bool {
    if thread.project.as_ref().is_some_and(|project| project.path == folder) {
        return true;
    }
    let below = thread.cwd.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/') || (folder.ends_with('/') && !rest.is_empty()));
    thread.cwd == folder || below
}

/// The threads to offer for resuming, from threads already newest first: those matching the query,
/// in the folder, active ones ahead of settled ones.
pub fn pickable_threads<'a>(threads: &'a [ThreadSummary], folder: &str, query: &str) -> Vec<&'a ThreadSummary> {
    let matching = || threads.iter().filter(|thread| in_folder(thread, folder) && matches_query(thread, query));
    matching().filter(|thread| !thread.settled).chain(matching().filter(|thread| thread.settled)).collect()
}

/// Matches every word of the query against the title, project and branch, ignoring case.
pub fn matches_query(thread: &ThreadSummary, query: &str) -> bool {
    let project = thread.project.as_ref().map_or("", |project| project.name.as_str());
    let haystack = [thread.title.as_str(), project, thread.branch.as_deref().unwrap_or("")].join(" ").to_lowercase();
    query.to_lowercase().split_whitespace().all(|word| haystack.contains(word))
}

/// Compact age: now, 5m, 3h, 2d, 3w, 4mo, 1y. Both times are unix ms.
pub fn format_age(at: f64, now: f64) -> String {
    let elapsed = (now - at).max(0.0);
    let whole = |unit: f64| (elapsed / unit).floor() as u64;
    match elapsed {
        _ if elapsed < MINUTE => "now".to_owned(),
        _ if elapsed < HOUR => format!("{}m", whole(MINUTE)),
        _ if elapsed < DAY => format!("{}h", whole(HOUR)),
        _ if elapsed < 7.0 * DAY => format!("{}d", whole(DAY)),
        _ if elapsed < 30.0 * DAY => format!("{}w", whole(7.0 * DAY)),
        _ if elapsed < 365.0 * DAY => format!("{}mo", whole(30.0 * DAY)),
        _ => format!("{}y", whole(365.0 * DAY)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kosmos_contracts::{AgentId, ChatRequest, IDLE_CHAT_STATE, QuestionRequest, ThreadProject, ThreadRunning};

    fn thread(id: &str, updated_at: f64) -> ThreadSummary {
        ThreadSummary {
            id: id.into(),
            agent: AgentId::Claude,
            native_id: id.into(),
            title: format!("Thread {id}"),
            cwd: "/r".into(),
            branch: None,
            project: None,
            created_at: updated_at,
            updated_at,
            settled: false,
            running: None,
        }
    }

    fn project(path: &str, name: &str) -> Option<ThreadProject> {
        Some(ThreadProject { path: path.into(), name: name.into() })
    }

    fn ids(threads: Vec<&ThreadSummary>) -> Vec<&str> {
        threads.into_iter().map(|thread| thread.id.as_str()).collect()
    }

    #[test]
    fn search_needs_every_word_somewhere_in_the_title_project_or_branch() {
        let t = ThreadSummary { title: "Fix login bug".into(), project: project("/p/web", "web"), branch: Some("auth-fix".into()), ..thread("x", 0.0) };
        assert!(matches_query(&t, ""));
        assert!(matches_query(&t, "LOGIN web"));
        assert!(matches_query(&t, "auth login"));
        assert!(!matches_query(&t, "login mobile"));
    }

    #[test]
    fn ages_read_compactly() {
        let now = 1_000.0 * DAY;
        let ago = [0.0, 59_000.0, 5.0 * MINUTE, 3.0 * 60.0 * MINUTE, 2.0 * DAY, 15.0 * DAY, 70.0 * DAY, 800.0 * DAY];
        assert_eq!(ago.map(|ago| format_age(now - ago, now)), ["now", "now", "5m", "3h", "2d", "2w", "2mo", "2y"]);
    }

    #[test]
    fn a_folder_holds_the_threads_run_in_it_or_below_it_not_in_a_sibling_sharing_its_prefix() {
        assert!(in_folder(&ThreadSummary { cwd: "/w/app/src".into(), ..thread("a", 0.0) }, "/w/app"));
        assert!(!in_folder(&ThreadSummary { cwd: "/w/application".into(), ..thread("b", 0.0) }, "/w/app"));
        assert!(in_folder(&ThreadSummary { cwd: "/elsewhere".into(), project: project("/w/app", "app"), ..thread("c", 0.0) }, "/w/app"));
        assert!(in_folder(&ThreadSummary { cwd: "/w/app/src".into(), ..thread("d", 0.0) }, "/w/app/"));
    }

    #[test]
    fn offered_threads_keep_their_order_active_ones_ahead_of_settled_ones() {
        let threads =
            [ThreadSummary { settled: true, ..thread("a", 3.0) }, thread("b", 2.0), ThreadSummary { cwd: "/other".into(), ..thread("c", 1.0) }, thread("d", 0.0)];
        assert_eq!(ids(pickable_threads(&threads, "/r", "")), ["b", "d", "a"]);
        assert_eq!(ids(pickable_threads(&threads, "/other", "")), ["c"]);
        assert_eq!(ids(pickable_threads(&threads, "/r", "thread b")), ["b"]);
    }

    #[test]
    fn a_question_for_the_user_outranks_a_running_turn() {
        let question = ChatRequest::Question(QuestionRequest { id: "q".into(), questions: Vec::new() });
        let asking = ChatState { status: ChatStatus::Running, requests: vec![question], ..IDLE_CHAT_STATE };
        assert_eq!(thread_activity(None, Some(&asking)), Some(ThreadActivity::Waiting));
        let elsewhere = ThreadSummary { running: Some(ThreadRunning::Elsewhere), ..thread("a", 0.0) };
        assert_eq!(thread_activity(Some(&elsewhere), None), Some(ThreadActivity::Working));
        assert_eq!(thread_activity(Some(&thread("a", 0.0)), None), None);
    }
}
