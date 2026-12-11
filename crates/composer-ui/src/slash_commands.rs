//! Which commands a typed query brings up, and when what's typed is a command at all.

use kosmos_contracts::SlashCommand;

/// The commands a query brings up, best first; all of them, as listed, for an empty one.
pub fn match_commands<'a>(commands: impl IntoIterator<Item = &'a SlashCommand>, query: &str) -> Vec<&'a SlashCommand> {
    let wanted = query.to_lowercase();
    if wanted.is_empty() {
        return commands.into_iter().collect();
    }
    let mut scored: Vec<(u8, &SlashCommand)> = commands.into_iter().filter_map(|command| Some((command_score(command, &wanted)?, command))).collect();
    // Stable, so commands that score alike stay in the order they were listed.
    scored.sort_by_key(|(score, _)| *score);
    scored.into_iter().map(|(_, command)| command).collect()
}

const IN_DESCRIPTION: u8 = 20;

/// Lower is closer; None doesn't match. A name beats a description.
fn command_score(command: &SlashCommand, wanted: &str) -> Option<u8> {
    text_score(&command.name.to_lowercase(), wanted).or_else(|| text_score(&command.description.to_lowercase(), wanted).map(|score| IN_DESCRIPTION + score))
}

/// Exact, then a prefix, then the start of a word, then anywhere.
fn text_score(text: &str, wanted: &str) -> Option<u8> {
    if text == wanted {
        return Some(0);
    }
    let at = text.find(wanted)?;
    let before = text[..at].chars().next_back();
    Some(match before {
        None => 2,
        Some(before) if before.is_whitespace() || matches!(before, '-' | '_' | '/' | ':') => 4,
        Some(_) => 6,
    })
}

/// The command being typed, without its slash, when the caret sits in one that opens the message.
/// A path, which has a second slash, isn't one, and neither is anything after a space.
pub fn slash_query(before_caret: &str) -> Option<&str> {
    let query = before_caret.strip_prefix('/')?;
    query.chars().all(is_query_character).then_some(query)
}

fn is_query_character(character: char) -> bool {
    !character.is_whitespace() && !matches!(character, '/' | '\\')
}

/// What choosing a command writes in place of what was typed.
pub fn command_text(command: &SlashCommand) -> String {
    format!("/{} ", command.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(name: &str, description: &str) -> SlashCommand {
        SlashCommand { name: name.into(), description: description.into(), argument_hint: String::new() }
    }

    fn names(commands: &[SlashCommand], query: &str) -> Vec<String> {
        match_commands(commands, query).into_iter().map(|command| command.name.clone()).collect()
    }

    fn offered() -> Vec<SlashCommand> {
        vec![
            command("review", "Review the changes on this branch"),
            command("compact", "Summarize the conversation to free context"),
            command("pr-comments", "Fetch the comments of a pull request"),
            command("init", "Write a CLAUDE.md for this repository"),
            command("security-review", "Look for security problems in the changes"),
        ]
    }

    #[test]
    fn an_empty_query_lists_every_command_as_given() {
        assert_eq!(names(&offered(), ""), ["review", "compact", "pr-comments", "init", "security-review"]);
    }

    #[test]
    fn an_exact_name_comes_before_a_prefix_a_word_start_and_a_middle() {
        let commands = vec![command("preview", ""), command("security-review", ""), command("reviewer", ""), command("review", "")];
        assert_eq!(names(&commands, "review"), ["review", "reviewer", "security-review", "preview"]);
    }

    #[test]
    fn a_name_beats_a_description() {
        let commands = vec![command("docs", "Explain the init flow"), command("init", "Write a CLAUDE.md")];
        assert_eq!(names(&commands, "init"), ["init", "docs"]);
        assert_eq!(names(&offered(), "branch"), ["review"]);
    }

    #[test]
    fn commands_that_score_alike_keep_their_order() {
        assert_eq!(names(&offered(), "re"), ["review", "security-review", "pr-comments", "init", "compact"]);
        assert_eq!(names(&offered(), "com"), ["compact", "pr-comments"]);
    }

    #[test]
    fn matching_ignores_case() {
        assert_eq!(names(&offered(), "INIT"), ["init"]);
        assert_eq!(names(&offered(), "claude"), ["init"]);
    }

    #[test]
    fn nothing_matches_a_query_found_nowhere() {
        assert!(names(&offered(), "zzz").is_empty());
    }

    #[test]
    fn a_word_starts_after_a_separator() {
        for name in ["a b", "a-b", "a_b", "a/b", "a:b"] {
            assert_eq!(text_score(name, "b"), Some(4), "{name}");
        }
        assert_eq!(text_score("ab", "b"), Some(6));
    }

    #[test]
    fn a_command_opens_the_message() {
        assert_eq!(slash_query("/"), Some(""));
        assert_eq!(slash_query("/rev"), Some("rev"));
        assert_eq!(slash_query("/pr-comments"), Some("pr-comments"));
        assert_eq!(slash_query("hello /rev"), None);
        assert_eq!(slash_query(""), None);
        assert_eq!(slash_query("\n/rev"), None);
    }

    #[test]
    fn a_path_or_a_finished_command_is_not_being_typed() {
        assert_eq!(slash_query("/usr/bin"), None);
        assert_eq!(slash_query("/review "), None);
        assert_eq!(slash_query("/a\\b"), None);
        assert_eq!(slash_query("/review\n"), None);
    }

    #[test]
    fn choosing_a_command_writes_it_ready_for_its_argument() {
        assert_eq!(command_text(&command("review", "")), "/review ");
    }
}
