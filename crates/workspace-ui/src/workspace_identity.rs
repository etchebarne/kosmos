//! What tells one workspace from another at a glance: two letters for its folder, on a hue of its own.

use kosmos_design::identity;

const VOWELS: &str = "aeiouy";

fn is_letter_or_digit(letter: char) -> bool {
    letter.is_alphabetic() || letter.is_ascii_digit()
}

/// A space wherever camelCase turns: after a lowercase letter or digit that an uppercase one follows.
fn with_camel_case_apart(name: &str) -> String {
    let mut apart = String::with_capacity(name.len() + 4);
    let mut before: Option<char> = None;
    for letter in name.chars() {
        if letter.is_uppercase() && before.is_some_and(|before| before.is_lowercase() || before.is_ascii_digit()) {
            apart.push(' ');
        }
        apart.push(letter);
        before = Some(letter);
    }
    apart
}

/// The words of a folder name, each as its letters and digits: split at spaces, dashes, dots and
/// underscores, and where camelCase turns.
fn name_words(name: &str) -> Vec<Vec<char>> {
    with_camel_case_apart(name)
        .split(|letter: char| letter.is_whitespace() || matches!(letter, '-' | '_' | '.'))
        .map(|word| word.chars().filter(|letter| is_letter_or_digit(*letter)).collect::<Vec<char>>())
        .filter(|word| !word.is_empty())
        .collect()
}

fn is_consonant(letter: char) -> bool {
    !letter.to_lowercase().any(|lower| VOWELS.contains(lower))
}

/// Two letters that stand for a folder: the initials of its first two words (`project-cube` → PC),
/// or for one word its first letter and the next consonant (`kosmos` → KS).
pub fn monogram(name: &str) -> String {
    let words = name_words(name);
    let Some(first) = words.first() else { return "?".to_owned() };
    let second = match words.get(1) {
        Some(word) => word.first().copied(),
        None => first[1..].iter().copied().find(|letter| is_consonant(*letter)).or_else(|| first.get(1).copied()),
    };
    first.iter().take(1).copied().chain(second).flat_map(char::to_uppercase).collect()
}

/// Which of the identity hues a folder takes: the same one every time, on every client.
pub fn identity_hue(key: &str) -> usize {
    let hash = key.chars().fold(0i32, |hash, letter| hash.wrapping_mul(31).wrapping_add(letter as i32));
    hash.unsigned_abs() as usize % identity::COUNT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_words_give_their_initials() {
        assert_eq!(monogram("project-cube"), "PC");
        assert_eq!(monogram("my_great.app"), "MG");
        assert_eq!(monogram("serverLink"), "SL");
        assert_eq!(monogram("two words"), "TW");
    }

    #[test]
    fn one_word_gives_its_first_letter_and_the_next_consonant() {
        assert_eq!(monogram("kosmos"), "KS");
        assert_eq!(monogram("aeio"), "AE");
        assert_eq!(monogram("x"), "X");
        assert_eq!(monogram("v2"), "V2");
    }

    #[test]
    fn a_name_without_letters_is_a_question() {
        assert_eq!(monogram(""), "?");
        assert_eq!(monogram("--"), "?");
    }

    #[test]
    fn a_folder_keeps_its_hue_and_matches_the_other_clients() {
        // The values the TypeScript `identityHue` gives the same paths.
        assert_eq!(identity_hue(""), 0);
        assert_eq!(identity_hue("a"), 1);
        assert_eq!(identity_hue("/home/me/kosmos"), identity_hue("/home/me/kosmos"));
        assert!(identity_hue("/a/very/long/path/that/overflows/thirty-two/bits/many/times/over") < identity::COUNT);
    }
}
