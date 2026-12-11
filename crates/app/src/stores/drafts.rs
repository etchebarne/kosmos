use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use kosmos_contracts::ChatAttachment;
use rune::Tx;
use serde::{Deserialize, Serialize};

use crate::attachment_reference::{is_image, referenced_names};
use crate::{Kosmos, Timer, local_copy};

/// Drafts are written this long after the last keystroke, not on every one.
const SAVE_DELAY: Duration = Duration::from_millis(300);
const LOCAL_COPY: &str = "drafts";

/// The draft of a thread not started yet, in the tab that will start it.
pub fn new_thread_draft(tab_id: &str) -> String {
    format!("new:{tab_id}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftAttachment {
    #[serde(flatten)]
    pub attachment: ChatAttachment,
    /// Where the file is on this machine, to show an image before sending; the attachment's own
    /// path is the server's, which may be another machine.
    #[serde(default)]
    pub preview_path: Option<String>,
    /// Bytes, when the file came from this window.
    #[serde(default)]
    pub size: Option<u64>,
    /// Put in the text as a reference. A file then goes with the message only while that reference is
    /// still there; an image stays on the shelf above the text either way, until it's removed there.
    pub inline: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    pub text: String,
    pub attachments: Vec<DraftAttachment>,
}

impl Draft {
    fn is_empty(&self) -> bool {
        self.text.is_empty() && self.attachments.is_empty()
    }

    fn keeps(&self, attachment: &DraftAttachment, named: &[String]) -> bool {
        is_image(&attachment.attachment.media_type) || !attachment.inline || named.contains(&attachment.attachment.name)
    }

    /// What the draft would send: everything attached, less the files put in the text and taken out of it again.
    pub fn sent_attachments(&self) -> Vec<DraftAttachment> {
        let named = referenced_names(&self.text);
        self.attachments.iter().filter(|attachment| self.keeps(attachment, &named)).cloned().collect()
    }

    /// What sits on the shelf above the text: every image, and files that aren't in it.
    pub fn shelved_attachments(&self) -> Vec<&DraftAttachment> {
        self.attachments.iter().filter(|attachment| self.keeps(attachment, &[])).collect()
    }
}

/// A sent message back as a draft, its attachments in the text where it named them.
pub fn draft_of(text: &str, attachments: &[ChatAttachment]) -> Draft {
    let named = referenced_names(text);
    let attachments = attachments
        .iter()
        .map(|attachment| DraftAttachment { attachment: attachment.clone(), preview_path: None, size: None, inline: named.contains(&attachment.name) })
        .collect();
    Draft { text: text.to_owned(), attachments }
}

/// What's typed but not sent, per thread, so switching threads or restarting loses nothing.
/// Empty drafts aren't kept, so the store holds only threads with something waiting.
#[derive(Debug, Default)]
pub struct DraftsStore {
    drafts: BTreeMap<String, Draft>,
}

impl DraftsStore {
    pub fn get(&self, key: &str) -> Option<&Draft> {
        self.drafts.get(key)
    }

    fn update(&mut self, key: &str, change: impl FnOnce(&mut Draft)) {
        let mut draft = self.drafts.remove(key).unwrap_or_default();
        change(&mut draft);
        if !draft.is_empty() {
            self.drafts.insert(key.to_owned(), draft);
        }
    }
}

pub(crate) fn remembered(data_dir: &Path) -> DraftsStore {
    DraftsStore { drafts: local_copy::read(data_dir, LOCAL_COPY).unwrap_or_default() }
}

fn change(state: &mut Kosmos, tx: &mut Tx, key: &str, change: impl FnOnce(&mut Draft)) {
    state.drafts.update(key, change);
    state.timers.arm(Timer::SaveDrafts, SAVE_DELAY, |state, _| save(state), tx);
}

/// Writes the drafts now; also run as the window closes, so a keystroke's wait is never lost.
pub fn save(state: &mut Kosmos) {
    if let Some(data_dir) = &state.data_dir {
        local_copy::keep(data_dir, LOCAL_COPY, &state.drafts.drafts);
    }
}

pub fn set_text(state: &mut Kosmos, tx: &mut Tx, key: &str, text: String) {
    change(state, tx, key, |draft| draft.text = text);
}

pub fn attach(state: &mut Kosmos, tx: &mut Tx, key: &str, attachments: Vec<DraftAttachment>) {
    change(state, tx, key, |draft| draft.attachments.extend(attachments));
}

pub fn detach(state: &mut Kosmos, tx: &mut Tx, key: &str, path: &str) {
    change(state, tx, key, |draft| draft.attachments.retain(|attachment| attachment.attachment.path != path));
}

/// Drops what was taken out of the text, kept until then so an undo brings it back.
pub fn prune(state: &mut Kosmos, tx: &mut Tx, key: &str) {
    change(state, tx, key, |draft| draft.attachments = draft.sent_attachments());
}

pub fn clear(state: &mut Kosmos, tx: &mut Tx, key: &str) {
    change(state, tx, key, |draft| *draft = Draft::default());
}

pub fn restore(state: &mut Kosmos, tx: &mut Tx, key: &str, restored: Draft) {
    change(state, tx, key, |draft| *draft = restored);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attached(name: &str, media_type: &str, inline: bool) -> DraftAttachment {
        let attachment = ChatAttachment { name: name.into(), media_type: media_type.into(), path: format!("/tmp/{name}") };
        DraftAttachment { attachment, preview_path: None, size: None, inline }
    }

    fn names(attachments: &[DraftAttachment]) -> Vec<&str> {
        attachments.iter().map(|attachment| attachment.attachment.name.as_str()).collect()
    }

    #[test]
    fn a_file_taken_out_of_the_text_is_not_sent_but_an_image_always_is() {
        let draft = Draft {
            text: "read [File: kept.md]".into(),
            attachments: vec![attached("kept.md", "text/markdown", true), attached("gone.md", "text/markdown", true), attached("shot.png", "image/png", true), attached("side.md", "text/markdown", false)],
        };
        assert_eq!(names(&draft.sent_attachments()), ["kept.md", "shot.png", "side.md"]);
    }

    #[test]
    fn the_shelf_holds_images_and_files_that_are_not_in_the_text() {
        let draft = Draft { text: "[File: in.md]".into(), attachments: vec![attached("in.md", "text/markdown", true), attached("shot.png", "image/png", true), attached("side.md", "text/markdown", false)] };
        let shelved: Vec<&str> = draft.shelved_attachments().iter().map(|attachment| attachment.attachment.name.as_str()).collect();
        assert_eq!(shelved, ["shot.png", "side.md"]);
    }

    #[test]
    fn an_emptied_draft_is_not_kept() {
        let mut store = DraftsStore::default();
        store.update("thread", |draft| draft.text = "hello".into());
        assert!(store.get("thread").is_some());
        store.update("thread", |draft| draft.text.clear());
        assert!(store.get("thread").is_none());
    }

    #[test]
    fn a_sent_message_comes_back_with_its_named_attachments_inline() {
        let attachments = [attached("a.md", "text/markdown", false).attachment, attached("b.md", "text/markdown", false).attachment];
        let draft = draft_of("see [File: a.md]", &attachments);
        assert_eq!(draft.attachments.iter().map(|attachment| attachment.inline).collect::<Vec<_>>(), [true, false]);
    }
}
