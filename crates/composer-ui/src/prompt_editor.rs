//! The message as the editor holds it: attachments sit in the text as pills, written out as their
//! references, so the draft and the message stay plain text that names each attachment where it was put.

use std::ops::Range;

use kosmos_app::attachment_reference::{PromptPart, Reference, ReferenceKind, middle_truncate, parse_references, reference_text};
use rune::{Mark, MarkRange, TextEdit};

/// How a pill counts in the text around the caret: one character.
pub const TOKEN_CHARACTER: char = '\u{FFFC}';
/// A name longer than this is cut in the middle where it's shown.
const SHOWN_NAME_LENGTH: usize = 36;

const IMAGE_PILL: &str = "image:";
const FILE_PILL: &str = "file:";

/// What a pill carries: the kind of attachment and its whole name, whatever its label shows.
pub fn pill_id(reference: &Reference) -> String {
    let prefix = if reference.kind == ReferenceKind::Image { IMAGE_PILL } else { FILE_PILL };
    format!("{prefix}{}", reference.name)
}

pub fn pill_reference(id: &str) -> Option<Reference> {
    let named = |kind, name: &str| Reference { kind, name: name.to_owned() };
    id.strip_prefix(IMAGE_PILL).map(|name| named(ReferenceKind::Image, name)).or_else(|| id.strip_prefix(FILE_PILL).map(|name| named(ReferenceKind::File, name)))
}

fn pill_label(reference: &Reference) -> String {
    middle_truncate(&reference.name, SHOWN_NAME_LENGTH)
}

/// A draft's text as the editor shows it, each reference a pill.
pub fn prompt_edit(text: &str) -> TextEdit {
    let mut shown = String::new();
    let mut marks = Vec::new();
    for part in parse_references(text) {
        match part {
            PromptPart::Text(text) => shown.push_str(&text),
            PromptPart::Reference(reference) => {
                let start = shown.len();
                shown.push_str(&pill_label(&reference));
                marks.push(MarkRange::new(start..shown.len(), Mark::Pill(pill_id(&reference))));
            }
        }
    }
    let mut edit = TextEdit::new(shown);
    edit.set_marks(marks);
    edit
}

/// The editor's content as the draft keeps it, each pill written out as its reference.
pub fn prompt_text(edit: &TextEdit) -> String {
    let mut text = String::with_capacity(edit.text.len());
    let mut from = 0;
    for (range, reference) in references(edit) {
        text.push_str(&edit.text[from..range.start]);
        text.push_str(&reference_text(&reference));
        from = range.end;
    }
    text.push_str(&edit.text[from..]);
    text
}

/// The pills that are references, in order, with where each sits.
fn references(edit: &TextEdit) -> Vec<(Range<usize>, Reference)> {
    let mut found: Vec<(Range<usize>, Reference)> = edit.pills().filter_map(|(range, id)| Some((range, pill_reference(id)?))).collect();
    found.sort_by_key(|(range, _)| range.start);
    found
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaretContext {
    pub before: String,
    pub after: String,
    pub collapsed: bool,
}

/// The text either side of the selection, a pill counting as one character; None while the editor is unfocused.
pub fn caret_context(edit: &TextEdit) -> Option<CaretContext> {
    if !edit.focused {
        return None;
    }
    let (start, end) = edit.range();
    Some(CaretContext { before: offset_text(edit, 0..start), after: offset_text(edit, end..edit.text.len()), collapsed: start == end })
}

fn offset_text(edit: &TextEdit, within: Range<usize>) -> String {
    let mut text = String::new();
    let mut from = within.start;
    for (range, _) in references(edit).into_iter().filter(|(range, _)| range.start >= within.start && range.end <= within.end) {
        text.push_str(&edit.text[from..range.start]);
        text.push(TOKEN_CHARACTER);
        from = range.end;
    }
    text.push_str(&edit.text[from..within.end]);
    text
}

/// References put at the caret, or the end while the editor is unfocused, spaced off the words around them.
pub fn insert_references(edit: &mut TextEdit, references: &[Reference]) {
    if references.is_empty() {
        return;
    }
    let before = match caret_context(edit) {
        Some(caret) => caret.before,
        None => {
            edit.set_caret(edit.text.len());
            offset_text(edit, 0..edit.text.len())
        }
    };
    let spaced = before.is_empty() || before.ends_with(char::is_whitespace);
    edit.undo_group(|edit| {
        if !spaced {
            edit.insert(" ");
        }
        for reference in references {
            edit.insert_pill(pill_id(reference), &pill_label(reference));
            edit.insert(" ");
        }
    });
}

/// Takes the pills for these attachments out of the prompt, leaving the caret where it was in what remains.
pub fn remove_references(edit: &mut TextEdit, names: &[String]) {
    let removed: Vec<Range<usize>> = references(edit).into_iter().filter(|(_, reference)| names.contains(&reference.name)).map(|(range, _)| range).collect();
    if removed.is_empty() {
        return;
    }
    let (anchor, focus) = (shifted(edit.anchor, &removed), shifted(edit.focus, &removed));
    edit.undo_group(|edit| {
        for range in removed.iter().rev() {
            edit.set_selection(range.start, range.end);
            edit.insert("");
        }
    });
    edit.set_selection(anchor, focus);
}

/// Where an offset lands once the ranges are gone.
fn shifted(offset: usize, removed: &[Range<usize>]) -> usize {
    let gone: usize = removed.iter().map(|range| offset.clamp(range.start, range.end) - range.start).sum();
    offset - gone
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(name: &str) -> Reference {
        Reference { kind: ReferenceKind::Image, name: name.into() }
    }

    fn file(name: &str) -> Reference {
        Reference { kind: ReferenceKind::File, name: name.into() }
    }

    fn focused(text: &str) -> TextEdit {
        let mut edit = prompt_edit(text);
        edit.focused = true;
        edit
    }

    fn pills(edit: &TextEdit) -> Vec<(String, String)> {
        edit.pills().map(|(range, id)| (id.to_owned(), edit.text[range].to_owned())).collect()
    }

    #[test]
    fn a_drafts_references_become_chips_and_write_back_as_the_same_text() {
        let text = "check [Image: shot (2).png] and [File: notes.txt]\nthen [Link: not a chip]";
        let edit = prompt_edit(text);
        assert_eq!(pills(&edit), [("image:shot (2).png".to_owned(), "shot (2).png".to_owned()), ("file:notes.txt".to_owned(), "notes.txt".to_owned())]);
        assert_eq!(edit.text, "check shot (2).png and notes.txt\nthen [Link: not a chip]");
        assert_eq!(prompt_text(&edit), text);
    }

    #[test]
    fn plain_text_and_an_empty_draft_pass_through() {
        assert_eq!(prompt_text(&prompt_edit("")), "");
        assert_eq!(prompt_text(&prompt_edit("fix the [bug] in a.rs")), "fix the [bug] in a.rs");
        assert!(pills(&prompt_edit("fix the [bug]")).is_empty());
    }

    #[test]
    fn a_long_name_is_shown_cut_and_written_back_whole() {
        let name = "a-very-long-screenshot-name-from-the-desktop-2026.png";
        let text = format!("see [Image: {name}]");
        let edit = prompt_edit(&text);
        assert_eq!(edit.text, "see a-very-long-screensho…sktop-2026.png");
        assert_eq!(prompt_text(&edit), text);
    }

    #[test]
    fn neighbouring_references_stay_apart() {
        let text = "[File: a.md][File: b.md] [Image: c.png]";
        let edit = prompt_edit(text);
        assert_eq!(pills(&edit).len(), 3);
        assert_eq!(prompt_text(&edit), text);
    }

    #[test]
    fn a_pill_id_says_the_kind_and_the_whole_name() {
        assert_eq!(pill_reference(&pill_id(&image("a:b.png"))), Some(image("a:b.png")));
        assert_eq!(pill_reference(&pill_id(&file("notes.md"))), Some(file("notes.md")));
        assert_eq!(pill_reference("agent:review"), None);
    }

    #[test]
    fn typing_after_a_chip_stays_text() {
        let mut edit = focused("see [File: a.md]");
        edit.insert(" now");
        assert_eq!(prompt_text(&edit), "see [File: a.md] now");
    }

    #[test]
    fn the_caret_counts_a_chip_as_one_character() {
        let mut edit = focused("a [File: notes.txt] b");
        edit.set_caret(edit.text.len());
        assert_eq!(caret_context(&edit), Some(CaretContext { before: "a \u{FFFC} b".into(), after: String::new(), collapsed: true }));
        edit.set_caret(0);
        assert_eq!(caret_context(&edit), Some(CaretContext { before: String::new(), after: "a \u{FFFC} b".into(), collapsed: true }));
        edit.set_selection(0, 1);
        assert_eq!(caret_context(&edit).map(|caret| (caret.after, caret.collapsed)), Some((" \u{FFFC} b".into(), false)));
    }

    #[test]
    fn an_unfocused_editor_has_no_caret() {
        assert_eq!(caret_context(&prompt_edit("hello")), None);
    }

    #[test]
    fn a_reference_goes_in_at_the_caret_spaced_off_the_word_before() {
        let mut edit = focused("look at this");
        edit.set_caret("look at".len());
        insert_references(&mut edit, &[file("a.md")]);
        assert_eq!(prompt_text(&edit), "look at [File: a.md]  this");
    }

    #[test]
    fn no_space_is_added_at_the_start_or_after_whitespace() {
        let mut empty = focused("");
        insert_references(&mut empty, &[image("shot.png")]);
        assert_eq!(prompt_text(&empty), "[Image: shot.png] ");
        let mut spaced = focused("see\n");
        insert_references(&mut spaced, &[file("a.md"), file("b.md")]);
        assert_eq!(prompt_text(&spaced), "see\n[File: a.md] [File: b.md] ");
    }

    #[test]
    fn a_reference_after_a_chip_is_spaced_off_it() {
        let mut edit = focused("[File: a.md]");
        insert_references(&mut edit, &[file("b.md")]);
        assert_eq!(prompt_text(&edit), "[File: a.md] [File: b.md] ");
    }

    #[test]
    fn an_unfocused_editor_takes_references_at_its_end() {
        let mut edit = prompt_edit("read");
        edit.set_caret(0);
        edit.focused = false;
        insert_references(&mut edit, &[file("a.md")]);
        assert_eq!(prompt_text(&edit), "read [File: a.md] ");
    }

    #[test]
    fn inserting_nothing_changes_nothing() {
        let mut edit = focused("read");
        insert_references(&mut edit, &[]);
        assert_eq!(prompt_text(&edit), "read");
    }

    #[test]
    fn removing_an_attachment_takes_its_chips_out_and_leaves_the_rest() {
        let mut edit = focused("a [File: gone.md] b [Image: kept.png] c [File: gone.md]");
        remove_references(&mut edit, &["gone.md".to_owned()]);
        assert_eq!(prompt_text(&edit), "a  b [Image: kept.png] c ");
    }

    #[test]
    fn the_caret_stays_with_the_text_it_was_in() {
        let mut edit = focused("[File: gone.md] hello");
        edit.set_caret(edit.text.len() - 2);
        remove_references(&mut edit, &["gone.md".to_owned()]);
        assert_eq!((edit.text.as_str(), edit.range()), (" hello", (4, 4)));
    }

    #[test]
    fn removing_a_name_that_is_not_there_changes_nothing() {
        let mut edit = focused("a [File: kept.md]");
        remove_references(&mut edit, &["other.md".to_owned()]);
        assert_eq!(prompt_text(&edit), "a [File: kept.md]");
    }
}
