//! A prompt's text with its attachments where it points at them: colored words in the line.

use std::ops::Range;

use kosmos_app::attachment_reference::{PromptPart, is_image, split_references};
use kosmos_contracts::ChatAttachment;
use kosmos_design::{Theme, icons};
use kosmos_design::typography::MEDIUM;
use rune::{Color, PillStyle, Span};

use crate::chat_presentation::middle_truncate;

/// How long an attachment's name gets before it is cut in the middle.
const NAME_LENGTH: usize = 36;

/// Where an attachment is named in a prompt's shown text.
pub struct InlineAttachment {
    pub range: Range<usize>,
    pub image: bool,
}

impl InlineAttachment {
    /// The colored word: no chip behind it, its icon before it.
    pub fn pill(&self, theme: &Theme) -> (Range<usize>, PillStyle) {
        let (ink, glyph) = if self.image { (theme.chip_image, &icons::IMAGE) } else { (theme.chip_file, &icons::FILE_TEXT) };
        (self.range.clone(), PillStyle::new().bg(Color::TRANSPARENT).fg(ink).icon(glyph).pad_x(0.0))
    }

    pub fn span(&self) -> Span {
        Span::new(self.range.start, self.range.end).weight(MEDIUM)
    }
}

/// A prompt as shown: its text with each named attachment's name in place of its reference.
pub struct ShownPrompt<'a> {
    pub text: String,
    pub inline: Vec<InlineAttachment>,
    /// The attachments the text doesn't point at, which sit above the message.
    pub loose: Vec<&'a ChatAttachment>,
}

pub fn shown_prompt<'a>(text: &str, attachments: &'a [ChatAttachment]) -> ShownPrompt<'a> {
    let mut shown = ShownPrompt { text: String::new(), inline: Vec::new(), loose: Vec::new() };
    for part in split_references(text, attachments) {
        match part {
            PromptPart::Text(text) => shown.text.push_str(&text),
            PromptPart::Reference(attachment) => {
                let start = shown.text.len();
                shown.text.push_str(&middle_truncate(&attachment.name, NAME_LENGTH));
                shown.inline.push(InlineAttachment { range: start..shown.text.len(), image: is_image(&attachment.media_type) });
            }
        }
    }
    let named: Vec<&str> = split_references(text, attachments).into_iter().filter_map(|part| match part {
        PromptPart::Reference(attachment) => Some(attachment.name.as_str()),
        PromptPart::Text(_) => None,
    }).collect();
    shown.loose = attachments.iter().filter(|attachment| !named.contains(&attachment.name.as_str())).collect();
    shown
}
