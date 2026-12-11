use std::collections::BTreeMap;

use kosmos_contracts::*;
use serde_json::json;

fn patch(value: serde_json::Value) -> SettingsPatch {
    serde_json::from_value(value).expect("the patch reads")
}

#[test]
fn the_defaults_are_the_servers() {
    let defaults = json!({
        "appearance": {
            "scheme": "dark",
            "light": { "background": "#f9f9fb", "accent": "#1c2024", "surface": null, "text": null, "border": null },
            "dark": { "background": "#050506", "accent": "#ededef", "surface": null, "text": null, "border": null },
            "font": "outfit",
            "corners": "soft",
            "surfaces": "textured",
        },
        "usage": { "pickedWindows": {}, "spotlight": null },
        "chat": { "agent": "claude", "access": "full", "models": {}, "efforts": {}, "followUp": "steer", "idleCompaction": "onReturn", "autoCompactAt": null },
    });
    assert_eq!(serde_json::to_value(default_settings()).expect("they write"), defaults);
    assert_eq!(Settings::default(), default_settings());
}

#[test]
fn a_patch_tells_a_key_set_to_null_from_a_key_left_out() {
    let cleared = patch(json!({ "usage": { "spotlight": null }, "chat": { "autoCompactAt": null } }));
    assert_eq!(cleared.usage.as_ref().map(|usage| usage.spotlight), Some(Some(None)));
    assert_eq!(cleared.chat.as_ref().map(|chat| chat.auto_compact_at), Some(Some(None)));
    let untouched = patch(json!({ "usage": {}, "chat": {} }));
    assert_eq!(untouched.usage.as_ref().map(|usage| usage.spotlight), Some(None));
    assert_eq!(untouched.chat.as_ref().map(|chat| chat.auto_compact_at), Some(None));
}

#[test]
fn a_patch_writes_null_for_what_it_clears_and_nothing_for_what_it_leaves() {
    let clearing = SettingsPatch { usage: Some(UsageSettingsPatch { spotlight: Some(None), ..Default::default() }), ..Default::default() };
    assert_eq!(serde_json::to_value(&clearing).expect("it writes"), json!({ "usage": { "spotlight": null } }));
    let setting = SettingsPatch { chat: Some(ChatSettingsPatch { auto_compact_at: Some(Some(AUTO_COMPACT_MIN_TOKENS)), ..Default::default() }), ..Default::default() };
    assert_eq!(serde_json::to_value(&setting).expect("it writes"), json!({ "chat": { "autoCompactAt": 100000 } }));
}

#[test]
fn clearing_a_value_sets_it_to_null_and_leaving_it_out_keeps_it() {
    let mut settings = default_settings();
    settings.usage.spotlight = Some(AgentId::Codex);
    settings.chat.auto_compact_at = Some(150_000);
    let cleared = apply_settings_patch(&settings, &patch(json!({ "usage": { "spotlight": null } })));
    assert_eq!(cleared.usage.spotlight, None);
    assert_eq!(cleared.chat.auto_compact_at, Some(150_000));
    assert_eq!(apply_settings_patch(&settings, &patch(json!({ "usage": {}, "chat": {}, "appearance": {} }))), settings);
}

#[test]
fn a_patched_record_replaces_the_whole_record() {
    let mut settings = default_settings();
    settings.chat.models = BTreeMap::from([(AgentId::Claude, "opus".to_owned()), (AgentId::Codex, "gpt-5".to_owned())]);
    let next = apply_settings_patch(&settings, &patch(json!({ "chat": { "models": { "gemini": "pro" } } })));
    assert_eq!(next.chat.models, BTreeMap::from([(AgentId::Gemini, "pro".to_owned())]));
}

#[test]
fn a_patch_applied_twice_leaves_what_it_left_once() {
    let change = patch(json!({ "appearance": { "scheme": "light" }, "chat": { "followUp": "queue", "autoCompactAt": 200000 } }));
    let once = apply_settings_patch(&default_settings(), &change);
    assert_eq!(once.appearance.scheme, ColorScheme::Light);
    assert_eq!(apply_settings_patch(&once, &change), once);
}
