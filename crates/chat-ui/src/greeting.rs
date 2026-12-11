//! What a new thread asks over its empty composer, picked for the hour and the day so it rarely repeats.

use chrono::{DateTime, Datelike, Local, Timelike, Weekday};

type Lines = &'static [&'static str];

const LATE_NIGHT: Lines = &["Still up?", "Late one tonight?", "What's keeping you up?", "One more thing?", "Night owl mode?", "3am ideas welcome.", "One. Last. Prompt."];
const MORNING: Lines = &["Good morning. What's first?", "What's first today?", "Where do we start today?", "Morning. What's the plan?", "Coffee first, then code?"];
const AFTERNOON: Lines = &["What's next?", "What are we tackling?", "Afternoon plans?", "What's left for today?"];
const EVENING: Lines = &["What's the plan tonight?", "Evening session?", "One last thing today?", "What are we wrapping up?"];

const MONDAY: Lines = &["New week. What's first?", "Monday plans?", "Monday. Be gentle."];
const FRIDAY: Lines = &["Shipping anything today?", "Friday. What's left?", "Deploy on a Friday? Bold."];
const WEEKEND: Lines = &["Weekend project?", "What are we making?"];

const ANYTIME: Lines = &[
    "What should we work on?",
    "Where do we start?",
    "What's on your mind?",
    "What are we building?",
    "What needs fixing?",
    "Got something for me?",
    "Another side quest?",
    "Who broke the build?",
    "Works on your machine?",
];

/// A line for this moment: the time of day's own lines, the day's if it has some, and the ones that
/// fit any time. `seed` keeps the pick steady, so a tab asks the same question however often it's drawn.
pub fn greeting(hour: u32, day: Weekday, seed: &str) -> &'static str {
    let lines: Vec<&str> = [lines_for_hour(hour), lines_for_day(day), ANYTIME].concat();
    lines[hash(seed) as usize % lines.len()]
}

/// The greeting for this machine's time of day.
pub fn greeting_at(now: DateTime<Local>, seed: &str) -> &'static str {
    greeting(now.hour(), now.weekday(), seed)
}

fn lines_for_hour(hour: u32) -> Lines {
    match hour {
        0..5 => LATE_NIGHT,
        5..12 => MORNING,
        12..18 => AFTERNOON,
        18..22 => EVENING,
        _ => LATE_NIGHT,
    }
}

fn lines_for_day(day: Weekday) -> Lines {
    match day {
        Weekday::Mon => MONDAY,
        Weekday::Fri => FRIDAY,
        Weekday::Sat | Weekday::Sun => WEEKEND,
        _ => &[],
    }
}

/// A small string hash (FNV-1a over UTF-16 units, as the old renderer's), enough to spread tabs across the lines.
fn hash(text: &str) -> u32 {
    text.encode_utf16().fold(0x811c_9dc5, |value, unit| (value ^ u32::from(unit)).wrapping_mul(0x0100_0193))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_fnv_1a() {
        assert_eq!(hash(""), 0x811c_9dc5);
        assert_eq!(hash("a"), 0xe40c_292c);
    }
}
