//! A picture in a conversation, and the asking for the ones a row shows and doesn't have yet.

use kosmos_app::Kosmos;
use kosmos_design::Theme;
use rune::{Cursor, El, Image, Tx, el};

use crate::chat_images::{ThreadPictures, want};
use crate::picture_viewer::open_picture;

/// A picture is drawn at its own size, up to the width it's given and this height.
const PICTURE_HEIGHT: f32 = 420.0;

/// How wide a picture may be drawn for its height to stay within bounds.
pub fn fitted_width(image: &Image) -> Option<f32> {
    let [width, height] = image.intrinsic_size()?;
    (height > 0.0).then(|| width.min(width * PICTURE_HEIGHT / height))
}

/// `shown` drawing a picture, held to the size the picture fits in.
pub fn fitted(shown: El, image: &Image) -> El {
    match fitted_width(image) {
        Some(width) => shown.max_w(width),
        None => shown,
    }
}

/// The thread's picture from `source`, which a press opens over the whole window.
pub fn picture(image: &Image, label: &str, thread_id: &str, source: &str, theme: &Theme) -> El {
    let shown = el().role("image").label(label).w_full().pixels(image.pixels()).radius(theme.radius.md).cursor(Cursor::ZoomIn);
    fitted(shown, image).on_press(open_picture(thread_id.to_owned(), source.to_owned()))
}

/// The sources among `shown` nobody has asked the server for yet.
pub fn unasked<'a>(pictures: &ThreadPictures, shown: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    shown.into_iter().filter(|source| pictures.get(source).is_none()).cloned().collect()
}

/// Asks for the pictures a row is missing once it comes up; nothing when it has them all. It
/// takes no room, and is keyed by what it asks for so that a row gaining a picture asks again.
pub fn asking(key: &str, thread_id: &str, missing: Vec<String>) -> Option<El> {
    if missing.is_empty() {
        return None;
    }
    let thread_id = thread_id.to_owned();
    let asker = el().key(format!("{key}/asks/{}", missing.join("\n"))).pin(Some(0.0), None, None, Some(0.0)).a11y_hidden();
    Some(asker.on_mount(move |state: &mut Kosmos, _: &mut Tx| missing.iter().for_each(|source| want(state, &thread_id, source))))
}
