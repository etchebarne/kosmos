use kosmos_contracts::ChatAttachment;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceKind {
    Image,
    File,
}

/// Where a prompt names one of its attachments, as its text holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub kind: ReferenceKind,
    pub name: String,
}

/// A stretch of a prompt: plain text, or a reference to something attached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptPart<Shown> {
    Text(String),
    Reference(Shown),
}

pub fn is_image(media_type: &str) -> bool {
    media_type.starts_with("image/")
}

pub fn reference_to(attachment: &ChatAttachment) -> Reference {
    let kind = if is_image(&attachment.media_type) { ReferenceKind::Image } else { ReferenceKind::File };
    Reference { kind, name: attachment.name.clone() }
}

/// How a prompt's text points at an attachment where it was put: `[Image: shot.png]`. The agent
/// matches it by name to the attachment lines that follow the text, so names in a message are unique.
pub fn reference_text(reference: &Reference) -> String {
    let label = if reference.kind == ReferenceKind::Image { "Image" } else { "File" };
    format!("[{label}: {}]", reference.name)
}

const OPENERS: [(&str, ReferenceKind); 2] = [("[Image: ", ReferenceKind::Image), ("[File: ", ReferenceKind::File)];

/// The reference `text` opens with and how many bytes it takes, if it opens with one.
fn reference_at(text: &str) -> Option<(Reference, usize)> {
    let (opener, kind) = OPENERS.iter().find(|(opener, _)| text.starts_with(opener))?;
    let rest = &text[opener.len()..];
    let end = rest.find([']', '\n']).filter(|&end| end > 0 && rest[end..].starts_with(']'))?;
    Some((Reference { kind: *kind, name: rest[..end].to_owned() }, opener.len() + end + 1))
}

/// The text, cut around every reference in it.
pub fn parse_references(text: &str) -> Vec<PromptPart<Reference>> {
    let mut parts = Vec::new();
    let (mut from, mut at) = (0, 0);
    while let Some(found) = text[at..].find('[') {
        let start = at + found;
        match reference_at(&text[start..]) {
            Some((reference, length)) => {
                push_text(&mut parts, &text[from..start]);
                parts.push(PromptPart::Reference(reference));
                from = start + length;
                at = from;
            }
            None => at = start + 1,
        }
    }
    push_text(&mut parts, &text[from..]);
    parts
}

fn push_text<Shown>(parts: &mut Vec<PromptPart<Shown>>, text: &str) {
    if text.is_empty() {
        return;
    }
    match parts.last_mut() {
        Some(PromptPart::Text(last)) => last.push_str(text),
        _ => parts.push(PromptPart::Text(text.to_owned())),
    }
}

/// The text cut around the references that name one of its attachments, for showing each in place.
/// A reference to nothing attached stays the text it was.
pub fn split_references<'a>(text: &str, attachments: &'a [ChatAttachment]) -> Vec<PromptPart<&'a ChatAttachment>> {
    let mut parts = Vec::new();
    for part in parse_references(text) {
        match part {
            PromptPart::Text(text) => push_text(&mut parts, &text),
            PromptPart::Reference(reference) => match attachments.iter().find(|candidate| candidate.name == reference.name) {
                Some(attachment) => parts.push(PromptPart::Reference(attachment)),
                None => push_text(&mut parts, &reference_text(&reference)),
            },
        }
    }
    parts
}

/// The names of every attachment the text refers to.
pub fn referenced_names(text: &str) -> Vec<String> {
    parse_references(text).into_iter().filter_map(|part| match part {
        PromptPart::Reference(reference) => Some(reference.name),
        PromptPart::Text(_) => None,
    }).collect()
}

/// Names not already taken: a second `image.png` becomes `image (2).png`.
pub fn unique_names(names: &[String], taken: &[String]) -> Vec<String> {
    let mut used: Vec<String> = taken.to_vec();
    names.iter().map(|name| {
        let candidate = first_free(name, &used);
        used.push(candidate.clone());
        candidate
    }).collect()
}

fn first_free(name: &str, used: &[String]) -> String {
    let (stem, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    let mut candidate = name.to_owned();
    let mut copy = 2;
    while used.contains(&candidate) {
        candidate = format!("{stem} ({copy}){extension}");
        copy += 1;
    }
    candidate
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

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(name: &str, media_type: &str) -> ChatAttachment {
        ChatAttachment { name: name.into(), media_type: media_type.into(), path: format!("/tmp/{name}") }
    }

    #[test]
    fn text_is_cut_around_each_reference() {
        let parts = parse_references("see [Image: a.png] and [File: notes.md].");
        assert_eq!(parts, vec![
            PromptPart::Text("see ".into()),
            PromptPart::Reference(Reference { kind: ReferenceKind::Image, name: "a.png".into() }),
            PromptPart::Text(" and ".into()),
            PromptPart::Reference(Reference { kind: ReferenceKind::File, name: "notes.md".into() }),
            PromptPart::Text(".".into()),
        ]);
    }

    #[test]
    fn brackets_that_are_not_references_stay_text() {
        assert_eq!(parse_references("a [b] [Image: ] [File: x\ny]"), vec![PromptPart::Text("a [b] [Image: ] [File: x\ny]".into())]);
    }

    #[test]
    fn a_reference_to_nothing_attached_stays_the_text_it_was() {
        let attached = [attachment("a.png", "image/png")];
        let parts = split_references("x [File: gone.txt] y [Image: a.png]", &attached);
        assert_eq!(parts, vec![PromptPart::Text("x [File: gone.txt] y ".into()), PromptPart::Reference(&attached[0])]);
    }

    #[test]
    fn a_taken_name_gets_a_number_before_its_extension() {
        let names = ["image.png".to_owned(), "image.png".to_owned(), "README".to_owned()];
        let unique = unique_names(&names, &["image.png".to_owned(), "README".to_owned()]);
        assert_eq!(unique, ["image (2).png", "image (3).png", "README (2)"]);
    }

    #[test]
    fn a_long_name_keeps_its_start_and_its_extension() {
        assert_eq!(middle_truncate("notes.md", 36), "notes.md");
        let long = "a-very-long-screenshot-name-from-the-desktop-2026.png";
        let cut = middle_truncate(long, 36);
        assert_eq!(cut.chars().count(), 36);
        assert_eq!(cut, "a-very-long-screensho…sktop-2026.png");
    }
}
