//! A conversation's picture opened over the whole window, to zoom into and pan around.

use kosmos_app::Kosmos;
use kosmos_design::Design;
use kosmos_design::components::image_preview_scrim;
use rune::{Cx, El, Image, Tx, el};
use rune_kit::image_zoom::KEY;
use rune_kit::{ImageZoom, Preview};

use crate::chat_images::{can_draw, thread_pictures, whole};

struct Opened {
    thread_id: String,
    source: String,
    /// Decoded at its full size, which the conversation's own copy isn't; it stands in until this is ready.
    whole: Option<Image>,
}

#[derive(Default)]
pub struct PictureViewer {
    opened: Option<Opened>,
    zoom: ImageZoom,
}

fn zoom(state: &mut Kosmos) -> &mut ImageZoom {
    &mut state.features.get_mut::<PictureViewer>().zoom
}

/// Opens the thread's picture from `source`, fitted to the window.
pub fn open_picture(thread_id: String, source: String) -> impl Fn(&mut Kosmos, &mut Tx) {
    move |state, tx| {
        let whole = whole(state, &thread_id, &source);
        let viewer = state.features.get_mut::<PictureViewer>();
        viewer.zoom.reset();
        viewer.opened = Some(Opened { thread_id: thread_id.clone(), source: source.clone(), whole });
        tx.focus(KEY, false);
    }
}

fn close(state: &mut Kosmos, _: &mut Tx) {
    state.features.get_mut::<PictureViewer>().opened = None;
}

/// The picture to show: whole once that's decoded, the conversation's smaller copy until then.
fn picture(state: &Kosmos, opened: &Opened) -> Option<Image> {
    let whole = opened.whole.clone().filter(can_draw);
    whole.or_else(|| thread_pictures(state, &opened.thread_id).drawn(&opened.source).cloned())
}

/// The opened picture over everything else, mounted only while one is open.
pub fn picture_viewer(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) {
    let Some(viewer) = state.features.get::<PictureViewer>() else { return };
    let Some(image) = viewer.opened.as_ref().and_then(|opened| picture(state, opened)) else { return };
    let Some([width, height]) = image.size() else { return };
    let shown = el().key("picture-viewer-picture").role("image").label("Picture").pixels(image.pixels());
    let (window_width, window_height) = cx.window_size();
    let preview = Preview::new(zoom, [width as f32, height as f32], shown).on_close(close);
    layer.push(image_preview_scrim("picture-viewer", &design.theme));
    layer.push(preview.build(&viewer.zoom, &design.kit, [window_width, window_height], cx.is_reduced_motion()));
}

/// `poll`: steps the opened picture's zoom while it glides. True when the view must run again.
pub fn poll(state: &mut Kosmos, now: f64, tx: &mut Tx) -> bool {
    let gliding = state.features.get::<PictureViewer>().is_some_and(|viewer| viewer.zoom.gliding());
    gliding && zoom(state).poll(now, tx)
}
