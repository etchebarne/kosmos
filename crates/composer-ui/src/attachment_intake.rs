//! Turns picked, dropped or pasted files into attachments. A file on a disk the server shares is
//! used where it is; one without a path (a pasted screenshot), or on a machine the server can't
//! see, is handed to the server to keep.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use kosmos_app::Kosmos;
use kosmos_app::attachment_reference::{Reference, is_image, reference_to, unique_names};
use kosmos_app::stores::drafts::{self, DraftAttachment};
use kosmos_contracts::{AttachmentsSaveMethod, AttachmentsSaveParams, ChatAttachment};
use rune::{ClipboardContent, Tx};

use crate::previews;
use crate::prompt_editor::{insert_references, remove_references};
use crate::view_state::{commit, synced};

/// Text pasted at this size or more is attached as a file rather than poured into the prompt.
pub const LARGE_PASTE_CHARS: usize = 32 * 1024;

const PASTED_TEXT_NAME: &str = "pasted-text.txt";
const PASTED_IMAGE_NAME: &str = "image.png";
const UNKNOWN_MEDIA_TYPE: &str = "application/octet-stream";

/// Something to attach, as it arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Incoming {
    /// A file on this machine: picked, dropped, or copied in a file manager.
    File(PathBuf),
    /// Bytes with no file of their own: a pasted screenshot, a long pasted text.
    Bytes { name: String, media_type: String, bytes: Arc<[u8]> },
}

impl Incoming {
    pub fn name(&self) -> String {
        match self {
            Incoming::File(path) => path.file_name().map_or_else(|| "pasted".to_owned(), |name| name.to_string_lossy().into_owned()),
            Incoming::Bytes { name, .. } => name.clone(),
        }
    }

    pub fn media_type(&self) -> String {
        match self {
            Incoming::File(path) => media_type_of(path).to_owned(),
            Incoming::Bytes { media_type, .. } => media_type.clone(),
        }
    }
}

/// What a file is, by its extension, the way a browser's file picker names it.
pub fn media_type_of(path: &Path) -> &'static str {
    let extension = path.extension().map(|extension| extension.to_string_lossy().to_lowercase());
    match extension.as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("bmp") => "image/bmp",
        Some("svg") => "image/svg+xml",
        Some("txt" | "log") => "text/plain",
        Some("md" | "markdown") => "text/markdown",
        Some("html" | "htm") => "text/html",
        Some("css") => "text/css",
        Some("csv") => "text/csv",
        Some("json") => "application/json",
        Some("pdf") => "application/pdf",
        Some("zip") => "application/zip",
        _ => UNKNOWN_MEDIA_TYPE,
    }
}

/// What a paste holds that should be attached rather than typed: its files, its image, or a text
/// too long for the prompt. Empty when the paste is ordinary text.
pub fn clipboard_attachments(content: &ClipboardContent) -> Vec<Incoming> {
    if !content.files().is_empty() {
        return content.files().iter().cloned().map(Incoming::File).collect();
    }
    if let Some(image) = content.image() {
        return vec![Incoming::Bytes { name: PASTED_IMAGE_NAME.into(), media_type: "image/png".into(), bytes: image.png().into() }];
    }
    pasted_text_file(content.text()).into_iter().collect()
}

/// A long text as the file it becomes; lengths are counted as the old client did, in UTF-16 units.
pub fn pasted_text_file(text: &str) -> Option<Incoming> {
    (text.encode_utf16().count() >= LARGE_PASTE_CHARS).then(|| Incoming::Bytes { name: PASTED_TEXT_NAME.into(), media_type: "text/plain".into(), bytes: text.as_bytes().into() })
}

/// Attaches the files to the draft. A file goes in where it's pasted or dropped, as part of the
/// sentence. An image goes on the shelf, and into the sentence too once there is one.
pub(crate) fn attach(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, files: Vec<Incoming>) {
    if files.is_empty() {
        return;
    }
    drafts::prune(state, tx, draft_key);
    let draft = state.drafts.get(draft_key);
    let taken: Vec<String> = draft.map(|draft| draft.attachments.iter().map(|attached| attached.attachment.name.clone()).collect()).unwrap_or_default();
    let writing = draft.is_some_and(|draft| !draft.text.trim().is_empty());
    let names = unique_names(&files.iter().map(Incoming::name).collect::<Vec<_>>(), &taken);
    let references: Vec<Reference> = files.iter().zip(&names).map(|(file, name)| reference_of(file, name)).filter(|reference| writing || !is_image_reference(reference)).collect();
    insert_references(&mut synced(state, draft_key).edit, &references);
    commit(state, tx, draft_key);
    intake(state, draft_key.to_owned(), files, names);
}

fn reference_of(file: &Incoming, name: &str) -> Reference {
    reference_to(&ChatAttachment { name: name.to_owned(), media_type: file.media_type(), path: String::new() })
}

fn is_image_reference(reference: &Reference) -> bool {
    reference.kind == kosmos_app::attachment_reference::ReferenceKind::Image
}

/// One file on its way in: attached as it is, or still to be handed to the server.
enum Prepared {
    Ready(DraftAttachment),
    Upload { params: AttachmentsSaveParams, shown: Shown },
}

/// What this window knows of a file beyond what the server is told.
struct Shown {
    preview_path: Option<String>,
    size: u64,
    /// A pasted image's own bytes, to show it before it has a file here.
    pixels: Option<Arc<[u8]>>,
}

/// Reads the files off the UI thread, then attaches all of them or, if any failed, none.
fn intake(state: &mut Kosmos, draft_key: String, files: Vec<Incoming>, names: Vec<String>) {
    let remote = state.connection.connection.as_ref().is_some_and(|connection| connection.remote);
    let work_names = names.clone();
    state.server.off_thread(
        move || files.into_iter().zip(work_names).map(|(file, name)| prepare(file, name, remote)).collect::<std::io::Result<Vec<Prepared>>>(),
        move |state, tx, prepared| match prepared {
            Ok(prepared) => upload_next(state, tx, Intake { draft_key, names, waiting: prepared.into_iter().rev().collect(), ready: Vec::new() }),
            Err(_) => drop_references(state, tx, &draft_key, &names),
        },
    );
}

fn prepare(file: Incoming, name: String, remote: bool) -> std::io::Result<Prepared> {
    let media_type = file.media_type();
    match file {
        Incoming::File(path) if !remote => {
            let size = std::fs::metadata(&path)?.len();
            let path = path.to_string_lossy().into_owned();
            let preview_path = is_image(&media_type).then(|| path.clone());
            Ok(Prepared::Ready(DraftAttachment { attachment: ChatAttachment { name, media_type, path }, preview_path, size: Some(size), inline: true }))
        }
        Incoming::File(path) => {
            let bytes = std::fs::read(&path)?;
            let preview_path = is_image(&media_type).then(|| path.to_string_lossy().into_owned());
            Ok(upload(name, media_type, &bytes, Shown { preview_path, size: bytes.len() as u64, pixels: None }))
        }
        Incoming::Bytes { bytes, .. } => {
            let pixels = is_image(&media_type).then(|| Arc::clone(&bytes));
            Ok(upload(name, media_type, &bytes, Shown { preview_path: None, size: bytes.len() as u64, pixels }))
        }
    }
}

fn upload(name: String, media_type: String, bytes: &[u8], shown: Shown) -> Prepared {
    Prepared::Upload { params: AttachmentsSaveParams { name, media_type, data: STANDARD.encode(bytes) }, shown }
}

struct Intake {
    draft_key: String,
    names: Vec<String>,
    /// Still to do, last first.
    waiting: Vec<Prepared>,
    ready: Vec<DraftAttachment>,
}

/// Hands the next file to the server, or attaches them all once none is left.
fn upload_next(state: &mut Kosmos, tx: &mut Tx, mut intake: Intake) {
    match intake.waiting.pop() {
        None => drafts::attach(state, tx, &intake.draft_key, intake.ready),
        Some(Prepared::Ready(attached)) => {
            intake.ready.push(attached);
            upload_next(state, tx, intake);
        }
        Some(Prepared::Upload { params, shown }) => state.server.call::<AttachmentsSaveMethod>(params, move |state, tx, saved| match saved {
            Ok(saved) => {
                intake.ready.push(saved_attachment(state, tx, saved, shown));
                upload_next(state, tx, intake);
            }
            Err(_) => drop_references(state, tx, &intake.draft_key, &intake.names),
        }),
    }
}

fn saved_attachment(state: &mut Kosmos, tx: &mut Tx, saved: ChatAttachment, shown: Shown) -> DraftAttachment {
    if let Some(pixels) = shown.pixels {
        previews::show_bytes(state, tx, &saved.path, pixels);
    }
    DraftAttachment { attachment: saved, preview_path: shown.preview_path, size: Some(shown.size), inline: true }
}

/// The files never arrived, so the text stops pointing at them.
fn drop_references(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, names: &[String]) {
    remove_references(&mut synced(state, draft_key).edit, names);
    commit(state, tx, draft_key);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_named_and_typed_by_its_path() {
        let shot = Incoming::File("/home/me/Pictures/Shot 1.PNG".into());
        assert_eq!((shot.name().as_str(), shot.media_type().as_str()), ("Shot 1.PNG", "image/png"));
        let unknown = Incoming::File("/tmp/Makefile".into());
        assert_eq!((unknown.name().as_str(), unknown.media_type().as_str()), ("Makefile", UNKNOWN_MEDIA_TYPE));
    }

    #[test]
    fn a_short_paste_is_typed_and_a_long_one_becomes_a_file() {
        assert_eq!(pasted_text_file(&"a".repeat(LARGE_PASTE_CHARS - 1)), None);
        let long = "a".repeat(LARGE_PASTE_CHARS);
        let Some(Incoming::Bytes { name, media_type, bytes }) = pasted_text_file(&long) else { panic!("a long paste is a file") };
        assert_eq!((name.as_str(), media_type.as_str(), bytes.len()), ("pasted-text.txt", "text/plain", LARGE_PASTE_CHARS));
    }

    #[test]
    fn copied_files_come_before_anything_else_on_the_clipboard() {
        let content = ClipboardContent::new("ignored").with_files(["/tmp/a.md".into(), "/tmp/b.png".into()]);
        assert_eq!(clipboard_attachments(&content), [Incoming::File("/tmp/a.md".into()), Incoming::File("/tmp/b.png".into())]);
        assert!(clipboard_attachments(&ClipboardContent::new("just words")).is_empty());
    }

    #[test]
    fn a_file_the_server_can_see_is_attached_by_its_path() {
        let path = std::env::temp_dir().join(format!("kosmos-intake-{}.md", std::process::id()));
        std::fs::write(&path, "notes").expect("the temp dir is writable");
        let prepared = prepare(Incoming::File(path.clone()), "notes.md".into(), false).expect("the file is there");
        let Prepared::Ready(attached) = prepared else { panic!("a local file needs no upload") };
        assert_eq!(attached.attachment, ChatAttachment { name: "notes.md".into(), media_type: "text/markdown".into(), path: path.to_string_lossy().into_owned() });
        assert_eq!((attached.size, attached.preview_path, attached.inline), (Some(5), None, true));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn a_file_the_server_cannot_see_goes_up_as_bytes() {
        let path = std::env::temp_dir().join(format!("kosmos-intake-{}.png", std::process::id()));
        std::fs::write(&path, [1u8, 2, 3]).expect("the temp dir is writable");
        let prepared = prepare(Incoming::File(path.clone()), "shot.png".into(), true).expect("the file is there");
        let Prepared::Upload { params, shown } = prepared else { panic!("a remote server is sent the bytes") };
        assert_eq!(params, AttachmentsSaveParams { name: "shot.png".into(), media_type: "image/png".into(), data: "AQID".into() });
        assert_eq!((shown.size, shown.preview_path), (3, Some(path.to_string_lossy().into_owned())));
        std::fs::remove_file(path).ok();
    }

    #[test]
    fn pasted_bytes_always_go_up_and_a_missing_file_fails() {
        let pasted = Incoming::Bytes { name: "image.png".into(), media_type: "image/png".into(), bytes: Arc::from([9u8, 9]) };
        assert!(matches!(prepare(pasted, "image.png".into(), false), Ok(Prepared::Upload { shown: Shown { pixels: Some(_), .. }, .. })));
        assert!(prepare(Incoming::File("/nowhere/at/all.md".into()), "all.md".into(), false).is_err());
    }
}
