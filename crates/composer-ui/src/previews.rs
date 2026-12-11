//! Attached images as the shelf shows them, decoded off the UI thread and kept while their draft is.

use std::collections::HashMap;
use std::sync::Arc;

use kosmos_app::Kosmos;
use rune::{Image, ImageCache, Pixels, Tx};

/// The largest a preview is drawn, in points.
const PREVIEW_SIZE: f32 = 56.0;

#[derive(Default)]
pub(crate) struct Previews {
    cache: Option<ImageCache>,
    /// By the attachment's path, which is what tells attachments apart.
    images: HashMap<String, Image>,
}

fn cache(state: &mut Kosmos) -> &mut ImageCache {
    let waker = state.server.waker().unwrap_or_else(|| Arc::new(|| ()));
    state.features.get_mut::<Previews>().cache.get_or_insert_with(|| ImageCache::new(waker))
}

/// Starts decoding the image file at `local_path` for the attachment at `path`, once.
pub(crate) fn show_file(state: &mut Kosmos, tx: &mut Tx, path: &str, local_path: &str) {
    if pixels(state, path).is_some() {
        return;
    }
    let image = cache(state).file(local_path, PREVIEW_SIZE, tx.scale());
    state.features.get_mut::<Previews>().images.insert(path.to_owned(), image);
}

/// Shows a pasted image from its own bytes, which is all there is of it on this machine.
pub(crate) fn show_bytes(state: &mut Kosmos, _tx: &mut Tx, path: &str, bytes: Arc<[u8]>) {
    let image = cache(state).load(bytes);
    state.features.get_mut::<Previews>().images.insert(path.to_owned(), image);
}

pub(crate) fn pixels<'a>(state: &'a Kosmos, path: &str) -> Option<&'a Pixels> {
    state.features.get::<Previews>()?.images.get(path).map(Image::pixels)
}
