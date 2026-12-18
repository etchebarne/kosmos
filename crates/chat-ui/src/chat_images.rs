//! The pictures a conversation shows: the ones replies point at and the ones tool calls hold,
//! asked of the server once each and decoded off the UI thread.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use kosmos_app::Kosmos;
use kosmos_contracts::{ChatImageMethod, ChatImageParams};
use kosmos_rpc::CallError;
use rune::{Image, ImageCache};

/// No picture is decoded larger than this many points on its longer side: the reading column is narrower.
const DECODED_SIZE: f32 = 960.0;

#[derive(Clone)]
pub enum Picture {
    /// Asked for, or being decoded.
    Fetching,
    /// `shown` is what rows draw; `encoded` is the file, kept to decode whole when it's opened.
    Here { shown: Image, encoded: Arc<[u8]> },
    /// The server has none for it: the file is gone, or isn't a picture.
    Missing,
}

/// One thread's pictures, by their source as the conversation has it.
#[derive(Default, Clone)]
pub struct ThreadPictures {
    pictures: HashMap<String, Picture>,
}

impl ThreadPictures {
    pub fn get(&self, source: &str) -> Option<&Picture> {
        self.pictures.get(source)
    }

    /// The picture once it can be drawn.
    pub fn drawn(&self, source: &str) -> Option<&Image> {
        match self.get(source)? {
            Picture::Here { shown, .. } if can_draw(shown) => Some(shown),
            _ => None,
        }
    }
}

pub fn can_draw(image: &Image) -> bool {
    image.is_ready() && image.error().is_none()
}

#[derive(Default)]
pub struct ChatImages {
    cache: Option<ImageCache>,
    /// Shared with the rows that draw them, so each change makes a map of its own.
    threads: HashMap<String, Rc<ThreadPictures>>,
}

fn cache(state: &mut Kosmos) -> &mut ImageCache {
    let waker = state.server.waker().unwrap_or_else(|| Arc::new(|| ()));
    state.features.get_mut::<ChatImages>().cache.get_or_insert_with(|| ImageCache::new(waker))
}

fn pictures_mut<'a>(state: &'a mut Kosmos, thread_id: &str) -> &'a mut HashMap<String, Picture> {
    let threads = &mut state.features.get_mut::<ChatImages>().threads;
    &mut Rc::make_mut(threads.entry(thread_id.to_owned()).or_default()).pictures
}

/// The thread's pictures as they stand; none before any was asked for.
pub fn thread_pictures(state: &Kosmos, thread_id: &str) -> Rc<ThreadPictures> {
    state.features.get::<ChatImages>().and_then(|images| images.threads.get(thread_id)).cloned().unwrap_or_default()
}

/// Asks the server for a picture the thread shows, once.
pub fn want(state: &mut Kosmos, thread_id: &str, source: &str) {
    if thread_pictures(state, thread_id).get(source).is_some() {
        return;
    }
    pictures_mut(state, thread_id).insert(source.to_owned(), Picture::Fetching);
    let (thread, asked) = (thread_id.to_owned(), source.to_owned());
    let params = ChatImageParams { thread_id: thread.clone(), source: asked.clone() };
    state.server.call::<ChatImageMethod>(params, move |state, tx, answer| match answer {
        Ok(image) => decode(state, tx.scale(), thread, asked, image.data),
        // Nothing was learnt about the picture, so whoever shows it next asks again.
        Err(CallError::Closed) => drop(pictures_mut(state, &thread).remove(&asked)),
        Err(_) => drop(pictures_mut(state, &thread).insert(asked, Picture::Missing)),
    });
}

fn decode(state: &mut Kosmos, scale: f32, thread_id: String, source: String, base64: String) {
    state.server.off_thread(
        move || STANDARD.decode(base64).ok(),
        move |state, _, bytes| match bytes {
            Some(bytes) => hold(state, scale, &thread_id, &source, bytes),
            None => drop(pictures_mut(state, &thread_id).insert(source, Picture::Missing)),
        },
    );
}

/// Takes in a picture's bytes for the thread; `scale` is the window's, which says how fine to decode it.
pub fn hold(state: &mut Kosmos, scale: f32, thread_id: &str, source: &str, bytes: Vec<u8>) {
    let encoded: Arc<[u8]> = bytes.into();
    let shown = cache(state).load_scaled(Arc::clone(&encoded), DECODED_SIZE, scale);
    pictures_mut(state, thread_id).insert(source.to_owned(), Picture::Here { shown, encoded });
}

/// The picture decoded at its full size, for looking at closely; None when the thread doesn't have it.
pub fn whole(state: &mut Kosmos, thread_id: &str, source: &str) -> Option<Image> {
    let pictures = thread_pictures(state, thread_id);
    let Picture::Here { encoded, .. } = pictures.get(source)? else { return None };
    Some(cache(state).load(Arc::clone(encoded)))
}
