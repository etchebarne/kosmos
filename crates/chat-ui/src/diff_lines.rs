//! A file's change as the lines a conversation shows: the agent's patch as it is, or the old and
//! new text compared.

use kosmos_contracts::FileDiff;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    Added,
    Removed,
    Context,
}

impl Sign {
    pub fn glyph(self) -> &'static str {
        match self {
            Sign::Added => "+",
            Sign::Removed => "-",
            Sign::Context => " ",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub sign: Sign,
    pub text: String,
}

fn line(sign: Sign, text: &str) -> DiffLine {
    DiffLine { sign, text: text.to_owned() }
}

/// Past this many lines a side, a line-by-line comparison costs more than it tells.
const MAX_COMPARED_LINES: usize = 600;
const CONTEXT_LINES: usize = 3;

pub fn diff_lines(diff: &FileDiff) -> Vec<DiffLine> {
    if let Some(patch) = &diff.patch {
        return patch_lines(patch);
    }
    let before = split_lines(diff.old_text.as_deref());
    let after = split_lines(diff.new_text.as_deref());
    if before.is_empty() {
        return all(Sign::Added, &after);
    }
    if after.is_empty() {
        return all(Sign::Removed, &before);
    }
    if before.len() > MAX_COMPARED_LINES || after.len() > MAX_COMPARED_LINES {
        return [all(Sign::Removed, &before), all(Sign::Added, &after)].concat();
    }
    with_context(compare(&before, &after))
}

/// `(added, removed)`.
pub fn count_changes(lines: &[DiffLine]) -> (usize, usize) {
    let count = |sign| lines.iter().filter(|line| line.sign == sign).count();
    (count(Sign::Added), count(Sign::Removed))
}

fn all(sign: Sign, lines: &[&str]) -> Vec<DiffLine> {
    lines.iter().map(|text| line(sign, text)).collect()
}

fn without_final_newline(text: &str) -> &str {
    text.strip_suffix('\n').unwrap_or(text)
}

fn split_lines(text: Option<&str>) -> Vec<&str> {
    match text {
        Some(text) if !text.is_empty() => without_final_newline(text).split('\n').collect(),
        _ => Vec::new(),
    }
}

const FILE_HEADERS: [&str; 5] = ["diff --git", "index ", "--- ", "+++ ", "*** "];

/// A unified patch's body: file headers dropped, hunk headers kept as breaks.
fn patch_lines(patch: &str) -> Vec<DiffLine> {
    let body = without_final_newline(patch).split('\n').filter(|text| !FILE_HEADERS.iter().any(|header| text.starts_with(header)));
    body.map(patch_line).collect()
}

fn patch_line(text: &str) -> DiffLine {
    match text.as_bytes().first() {
        Some(b'+') => line(Sign::Added, &text[1..]),
        Some(b'-') => line(Sign::Removed, &text[1..]),
        Some(b' ') => line(Sign::Context, &text[1..]),
        _ => line(Sign::Context, text),
    }
}

/// The length of the longest common subsequence of `before[i..]` and `after[j..]`, at `i * width + j`.
fn common_lengths(before: &[&str], after: &[&str]) -> Vec<u16> {
    let width = after.len() + 1;
    let mut lengths = vec![0u16; (before.len() + 1) * width];
    for i in (0..before.len()).rev() {
        for j in (0..after.len()).rev() {
            lengths[i * width + j] = if before[i] == after[j] { lengths[(i + 1) * width + j + 1] + 1 } else { lengths[(i + 1) * width + j].max(lengths[i * width + j + 1]) };
        }
    }
    lengths
}

/// The longest common subsequence of lines, walked back into a line diff.
fn compare(before: &[&str], after: &[&str]) -> Vec<DiffLine> {
    let width = after.len() + 1;
    let lengths = common_lengths(before, after);
    let mut lines = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < before.len() && j < after.len() {
        if before[i] == after[j] {
            lines.push(line(Sign::Context, before[i]));
            (i, j) = (i + 1, j + 1);
        } else if lengths[(i + 1) * width + j] >= lengths[i * width + j + 1] {
            lines.push(line(Sign::Removed, before[i]));
            i += 1;
        } else {
            lines.push(line(Sign::Added, after[j]));
            j += 1;
        }
    }
    lines.extend(all(Sign::Removed, &before[i..]));
    lines.extend(all(Sign::Added, &after[j..]));
    lines
}

/// Only the changed lines and a few around each, so an edit in a long file stays readable.
fn with_context(lines: Vec<DiffLine>) -> Vec<DiffLine> {
    let changed: Vec<bool> = lines.iter().map(|line| line.sign != Sign::Context).collect();
    let near = |index: usize| changed[index.saturating_sub(CONTEXT_LINES)..(index + CONTEXT_LINES + 1).min(changed.len())].contains(&true);
    lines.into_iter().enumerate().filter(|(index, _)| near(*index)).map(|(_, line)| line).collect()
}
