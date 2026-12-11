//! How the agent's work reads in one line: a group as a sentence, a tool call in the tense of
//! where it stands, thinking as its headline.

use std::collections::HashSet;

use kosmos_contracts::{ToolItem, ToolKind, ToolStatus};

use crate::chat_presentation::display_path;
use crate::timeline::WorkEntry;

struct Clause {
    kinds: &'static [ToolKind],
    /// Lower reads first, and survives when there are too many clauses.
    rank: u8,
    one: &'static str,
    /// `#` stands for the count.
    many: &'static str,
    /// Count the files touched rather than the calls.
    by_title: bool,
}

const CLAUSES: [Clause; 7] = [
    Clause { kinds: &[ToolKind::Command], rank: 0, one: "ran 1 command", many: "ran # commands", by_title: false },
    Clause { kinds: &[ToolKind::Edit], rank: 0, one: "edited 1 file", many: "edited # files", by_title: true },
    Clause { kinds: &[ToolKind::Read], rank: 1, one: "read 1 file", many: "read # files", by_title: true },
    Clause { kinds: &[ToolKind::Search], rank: 1, one: "searched once", many: "searched # times", by_title: false },
    Clause { kinds: &[ToolKind::Fetch], rank: 1, one: "fetched 1 page", many: "fetched # pages", by_title: false },
    Clause { kinds: &[ToolKind::Agent], rank: 1, one: "ran 1 subagent", many: "ran # subagents", by_title: false },
    Clause { kinds: &[ToolKind::Mcp, ToolKind::Other], rank: 2, one: "used 1 tool", many: "used # tools", by_title: false },
];

const SHOWN_CLAUSES: usize = 2;

impl Clause {
    fn count(&self, tools: &[&ToolItem]) -> usize {
        let matching = tools.iter().filter(|tool| self.kinds.contains(&tool.tool));
        if self.by_title { matching.map(|tool| tool.title.as_str()).collect::<HashSet<_>>().len() } else { matching.count() }
    }

    fn said(&self, count: usize) -> String {
        if count == 1 { self.one.to_owned() } else { self.many.replace('#', &count.to_string()) }
    }
}

/// A group of work in one sentence: `Ran 3 commands, read 2 files, and performed 1 other action`.
pub fn work_summary(entries: &[WorkEntry]) -> String {
    let tools: Vec<&ToolItem> = entries.iter().filter_map(WorkEntry::tool).collect();
    if tools.is_empty() {
        return if entries.len() > 1 { format!("Thought (×{})", entries.len()) } else { "Thought".to_owned() };
    }
    let mut counted: Vec<(&Clause, usize)> = CLAUSES.iter().map(|clause| (clause, clause.count(&tools))).filter(|(_, count)| *count > 0).collect();
    counted.sort_by_key(|(clause, _)| clause.rank);
    let mut shown: Vec<String> = counted.iter().take(SHOWN_CLAUSES).map(|(clause, count)| clause.said(*count)).collect();
    let others: usize = counted.iter().skip(SHOWN_CLAUSES).map(|(_, count)| count).sum();
    if others > 0 {
        shown.push(format!("performed {others} other {}", if others == 1 { "action" } else { "actions" }));
    }
    capitalized(&sentence_list(&shown))
}

fn sentence_list(parts: &[String]) -> String {
    match parts {
        [] | [_] | [_, _] => parts.join(" and "),
        [first @ .., last] => format!("{}, and {last}", first.join(", ")),
    }
}

fn capitalized(text: &str) -> String {
    let mut characters = text.chars();
    characters.next().map_or_else(String::new, |first| first.to_uppercase().chain(characters).collect())
}

/// A tool call failed if it says so, was refused, or exited non-zero whatever else it claims.
pub fn tool_failed(tool: &ToolItem) -> bool {
    matches!(tool.status, ToolStatus::Failed | ToolStatus::Declined) || tool.exit_code.is_some_and(|code| code != 0.0)
}

const PREVIEW_LENGTH: usize = 240;

fn first_characters(text: &str, count: usize) -> &str {
    text.char_indices().nth(count).map_or(text, |(end, _)| &text[..end])
}

/// Thinking as one line: its markdown flattened, long enough to fill a row and no longer.
pub fn reasoning_preview(text: &str) -> String {
    first_characters(&plain_line(first_characters(text, PREVIEW_LENGTH * 4)), PREVIEW_LENGTH).to_owned()
}

/// What the agent is thinking about right now: its newest bold heading, else its first sentence.
pub fn reasoning_headline(text: &str) -> String {
    if let Some(heading) = bold_runs(text).last() {
        return heading.trim().to_owned();
    }
    let line = plain_line(text);
    first_sentence(&line).unwrap_or_else(|| first_characters(&line, PREVIEW_LENGTH)).to_owned()
}

/// Every `**bold**` run on one line, in order, as `/\*\*(.+?)\*\*/g` finds them.
fn bold_runs(text: &str) -> Vec<&str> {
    let mut runs = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find("**").map(|found| from + found) {
        match bold_run_at(text, open + 2) {
            Some(run) => {
                runs.push(run);
                from = open + 2 + run.len() + 2;
            }
            None => from = open + 1,
        }
    }
    runs
}

/// The shortest run of at least one character from `start` that `**` closes on the same line.
fn bold_run_at(text: &str, start: usize) -> Option<&str> {
    let rest = &text[start..];
    let first = rest.chars().next().filter(|first| *first != '\n')?;
    let line = rest.split('\n').next().unwrap_or(rest);
    let close = line[first.len_utf8()..].find("**")? + first.len_utf8();
    Some(&rest[..close])
}

/// Up to the first `.`, `!` or `?` that ends a word.
fn first_sentence(line: &str) -> Option<&str> {
    line.char_indices().find_map(|(at, character)| {
        let end = at + character.len_utf8();
        let ends_word = line[end..].chars().next().is_none_or(char::is_whitespace);
        (matches!(character, '.' | '!' | '?') && ends_word).then(|| &line[..end])
    })
}

fn plain_line(markdown: &str) -> String {
    let unmarked: String = markdown.chars().filter(|character| !matches!(character, '*' | '_' | '`' | '#' | '>')).collect();
    unmarked.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The one line that says what a tool call does, in the tense of where it stands.
pub fn tool_label(tool: &ToolItem, cwd: &str) -> String {
    let running = tool.status == ToolStatus::Running;
    let subject = match tool.tool {
        ToolKind::Read | ToolKind::Edit => display_path(&tool.title, cwd),
        _ => tool.title.split('\n').next().unwrap_or_default().to_owned(),
    };
    match tool.tool {
        _ if subject.is_empty() => tool.name.clone(),
        ToolKind::Read => format!("{} {subject}", if running { "Reading" } else { "Read" }),
        ToolKind::Search => format!("{} {subject}", if running { "Searching" } else { "Searched" }),
        _ => subject,
    }
}
