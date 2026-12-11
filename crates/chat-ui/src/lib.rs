//! A thread's conversation and the views that start or continue one.

pub mod chat_layout;
pub mod chat_presentation;
pub mod composer_actions;
pub mod conversation;
pub mod conversation_scope;
pub mod diff_lines;
pub mod diff_view;
pub mod greeting;
pub mod idle_compaction;
pub mod inline_attachment;
pub mod markdown;
pub mod message_items;
pub mod new_thread_view;
pub mod queued_messages;
pub mod question_flow;
pub mod quiet_action;
pub mod requests;
pub mod thread_view;
pub mod timeline;
pub mod timeline_cache;
pub mod view_state;
pub mod wall_clock;
pub mod work;
pub mod work_presentation;
pub mod working_clock;

pub use new_thread_view::new_thread_view;
pub use thread_view::thread_view;
