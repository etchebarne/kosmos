//! How a conversation's numbers and names read: paths, durations, clocks, sizes.

use chrono::{DateTime, Local, TimeZone};
use kosmos_contracts::{CompactionItem, CompactionStatus, CompactionTrigger};

/// A path as read from the thread's folder: relative inside it, `~` under home, whole otherwise.
pub fn display_path(path: &str, cwd: &str) -> String {
    if path == cwd {
        return ".".to_owned();
    }
    match path.strip_prefix(cwd).and_then(|rest| rest.strip_prefix('/')) {
        Some(inside) => inside.to_owned(),
        None => under_home(path),
    }
}

fn under_home(path: &str) -> String {
    let user_dir = ["/home/", "/Users/"].iter().find_map(|root| path.strip_prefix(root));
    match user_dir.filter(|rest| !rest.starts_with('/') && !rest.is_empty()) {
        Some(rest) => format!("~{}", rest.find('/').map_or("", |slash| &rest[slash..])),
        None => path.to_owned(),
    }
}

/// How long something took: `3.4s`, `45s`, `2m 5s`, `1h 3m`.
pub fn format_duration(ms: f64) -> String {
    if ms < 9_950.0 {
        return format!("{:.1}s", (ms / 1000.0).max(0.1));
    }
    let seconds = (ms / 1000.0).round() as u64;
    if seconds < 60 {
        return format!("{seconds}s");
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return format!("{minutes}m {}s", seconds % 60);
    }
    format!("{}h {}m", minutes / 60, minutes % 60)
}

/// A running clock: whole seconds until a minute, then as any duration.
pub fn format_elapsed(ms: f64) -> String {
    let seconds = (ms / 1000.0).floor().max(0.0);
    if seconds < 60.0 { format!("{seconds}s") } else { format_duration(seconds * 1000.0) }
}

fn local(at: f64) -> DateTime<Local> {
    Local.timestamp_millis_opt(at as i64).earliest().unwrap_or_default()
}

/// The time of day as the conversation shows it.
pub fn format_time(at: f64) -> String {
    local(at).format("%-H:%M").to_string()
}

/// When something was said: the time today, `yesterday at` the day before, the date before that.
pub fn format_timestamp(at: f64, now: f64) -> String {
    let (said, today) = (local(at), local(now));
    let time = format_time(at);
    match (today.date_naive() - said.date_naive()).num_days() {
        days if days <= 0 => time,
        1 => format!("yesterday at {time}"),
        _ => format!("{}, {time}", said.format("%-d %b %Y")),
    }
}

/// `950`, `12k`, `1.2M`.
pub fn format_tokens(tokens: f64) -> String {
    if tokens < 1_000.0 {
        return format!("{tokens}");
    }
    if tokens < 1_000_000.0 {
        return format!("{}k", (tokens / 1_000.0).round());
    }
    format!("{:.1}M", tokens / 1_000_000.0)
}

/// A long file name cut in the middle, so its start and its extension both stay readable.
pub fn middle_truncate(name: &str, max: usize) -> String {
    let characters: Vec<char> = name.chars().collect();
    if characters.len() <= max {
        return name.to_owned();
    }
    let tail = 14.min((max - 1) / 2);
    let head: String = characters[..max - 1 - tail].iter().collect();
    let end: String = characters[characters.len() - tail..].iter().collect();
    format!("{head}…{end}")
}

/// A file's size the way file managers put it: 940 B, 11 KB, 2.4 MB.
pub fn format_file_size(bytes: u64) -> String {
    if bytes < 1_000 {
        return format!("{bytes} B");
    }
    if bytes < 1_000_000 {
        return format!("{} KB", (bytes as f64 / 1_000.0).round());
    }
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// A compaction in one line: where it stands, and the context it went from and to when the agent said.
pub fn compaction_label(item: &CompactionItem) -> String {
    let ending = match item.status {
        CompactionStatus::Running => return "Compacting context".to_owned(),
        CompactionStatus::Completed => return format!("Context compacted{}{}", while_idle(item), compacted_sizes(item)),
        CompactionStatus::Failed => "Context compaction failed",
        CompactionStatus::Stopped => "Context compaction stopped",
    };
    match item.detail.as_deref().filter(|detail| !detail.is_empty()) {
        Some(detail) => format!("{ending} · {detail}"),
        None => ending.to_owned(),
    }
}

fn while_idle(item: &CompactionItem) -> &'static str {
    if item.trigger == CompactionTrigger::Idle { " while idle" } else { "" }
}

fn compacted_sizes(item: &CompactionItem) -> String {
    match (item.before, item.after) {
        (None, _) => String::new(),
        (Some(before), None) => format!(" from {} tokens", format_tokens(before)),
        (Some(before), Some(after)) => format!(" {} → {} tokens", format_tokens(before), format_tokens(after)),
    }
}
