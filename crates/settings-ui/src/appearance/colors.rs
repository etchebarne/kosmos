//! One appearance's colors at a time: a background and an accent, which derive the whole palette,
//! and the surface, text and border the user may set over what was derived.

use kosmos_app::Kosmos;
use kosmos_contracts::{Appearance, AppearancePatch, ThemeColors};
use kosmos_design::motion::{CONTROL, eased_hover};
use kosmos_design::palette::neutral_scale;
use kosmos_design::spacing::{ICON, space};
use kosmos_design::{Design, Mode, Theme, depth, icons};
use rune::{El, TextEdit, Tx, col, icon, row, text};
use rune_kit::Hsv;
use rune_kit::headless;

use super::color_field::color_field;
use crate::choice_group::{Choice, segmented_choices};
use crate::field::field_with_aside;

const MODES: [Choice<Mode>; 2] = [Choice::new(Mode::Light, "Light"), Choice::new(Mode::Dark, "Dark")];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorRole {
    Background,
    Accent,
    Surface,
    Text,
    Border,
}

impl ColorRole {
    pub fn label(self) -> &'static str {
        match self {
            ColorRole::Background => "Background",
            ColorRole::Accent => "Accent",
            ColorRole::Surface => "Surface",
            ColorRole::Text => "Text",
            ColorRole::Border => "Border",
        }
    }

    pub fn description(self) -> Option<&'static str> {
        match self {
            ColorRole::Accent => Some("Primary buttons, focus rings and selections."),
            ColorRole::Surface => Some("Cards and panels."),
            ColorRole::Background | ColorRole::Text | ColorRole::Border => None,
        }
    }

    /// The user's own color, or None while it is derived.
    pub fn value(self, colors: &ThemeColors) -> Option<&str> {
        match self {
            ColorRole::Background => Some(&colors.background),
            ColorRole::Accent => Some(&colors.accent),
            ColorRole::Surface => colors.surface.as_deref(),
            ColorRole::Text => colors.text.as_deref(),
            ColorRole::Border => colors.border.as_deref(),
        }
    }

    /// Whether the color can go back to being derived from the background.
    pub fn derivable(self) -> bool {
        matches!(self, ColorRole::Surface | ColorRole::Text | ColorRole::Border)
    }

    /// The color on screen: the user's own, or what the background derives for it.
    pub fn shown(self, colors: &ThemeColors, mode: Mode) -> String {
        self.value(colors).map_or_else(|| self.derived(&colors.background, mode), str::to_owned)
    }

    fn derived(self, background: &str, mode: Mode) -> String {
        let step = match self {
            ColorRole::Surface if mode.is_dark() => 1,
            ColorRole::Text => 11,
            ColorRole::Border => 5,
            ColorRole::Surface | ColorRole::Background | ColorRole::Accent => 0,
        };
        neutral_scale(background, mode).into_iter().nth(step).unwrap_or_default()
    }

    /// `colors` with this role set to `value`; None hands a derivable role back to the palette.
    pub fn set(self, colors: &ThemeColors, value: Option<String>) -> ThemeColors {
        let mut next = colors.clone();
        match (self, value) {
            (ColorRole::Background, Some(value)) => next.background = value,
            (ColorRole::Accent, Some(value)) => next.accent = value,
            (ColorRole::Surface, value) => next.surface = value,
            (ColorRole::Text, value) => next.text = value,
            (ColorRole::Border, value) => next.border = value,
            (ColorRole::Background | ColorRole::Accent, None) => {}
        }
        next
    }
}

/// The color whose picker is open. Kept as hue, saturation and brightness so the hue survives a
/// drag through gray or black, where the hex code alone would lose it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenPicker {
    pub role: ColorRole,
    pub hsv: Hsv,
}

#[derive(Default)]
pub struct ColorsEditor {
    /// The appearance being edited; None is the one on screen.
    mode: Option<Mode>,
    more: bool,
    picker: Option<OpenPicker>,
    pub(super) hex: TextEdit,
}

pub fn colors_of(appearance: &Appearance, mode: Mode) -> &ThemeColors {
    if mode.is_dark() { &appearance.dark } else { &appearance.light }
}

fn colors_patch(mode: Mode, colors: ThemeColors) -> AppearancePatch {
    if mode.is_dark() {
        AppearancePatch { dark: Some(colors), ..AppearancePatch::default() }
    } else {
        AppearancePatch { light: Some(colors), ..AppearancePatch::default() }
    }
}

/// Back to the appearance on screen with everything closed, as when the mode changes under the editor.
pub(super) fn reset(state: &mut Kosmos) {
    *state.features.get_mut::<ColorsEditor>() = ColorsEditor::default();
}

fn edit_mode(state: &mut Kosmos, mode: Mode) {
    let editor = state.features.get_mut::<ColorsEditor>();
    editor.mode = Some(mode);
    editor.picker = None;
}

fn toggle_more(state: &mut Kosmos) {
    let editor = state.features.get_mut::<ColorsEditor>();
    editor.more = !editor.more;
}

pub(super) fn close_picker(state: &mut Kosmos) {
    state.features.get_mut::<ColorsEditor>().picker = None;
}

pub(super) fn toggle_picker(state: &mut Kosmos, role: ColorRole, mode: Mode) {
    let shown = role.shown(colors_of(state.appearance(), mode), mode);
    let editor = state.features.get_mut::<ColorsEditor>();
    if editor.picker.is_some_and(|open| open.role == role) {
        editor.picker = None;
        return;
    }
    editor.picker = Some(OpenPicker { role, hsv: Hsv::from_hex(&shown).unwrap_or_default() });
    editor.hex = TextEdit::new(shown);
}

/// Every color of `mode` listed, with `picking`'s picker open.
pub fn show_colors(state: &mut Kosmos, mode: Mode, picking: Option<ColorRole>) {
    *state.features.get_mut::<ColorsEditor>() = ColorsEditor { mode: Some(mode), more: true, ..ColorsEditor::default() };
    if let Some(role) = picking {
        toggle_picker(state, role, mode);
    }
}

/// The picker moved: the color changes on screen now, and the settings store saves the drag as one change.
pub(super) fn pick(state: &mut Kosmos, tx: &mut Tx, hsv: Hsv, mode: Mode) {
    let Some(open) = state.features.get_mut::<ColorsEditor>().picker.as_mut() else { return };
    open.hsv = hsv;
    let role = open.role;
    set_color(state, tx, role, mode, Some(hsv.hex()));
}

pub(super) fn derive_again(state: &mut Kosmos, tx: &mut Tx, role: ColorRole, mode: Mode) {
    let editor = state.features.get_mut::<ColorsEditor>();
    if editor.picker.is_some_and(|open| open.role == role) {
        editor.picker = None;
    }
    set_color(state, tx, role, mode, None);
}

fn set_color(state: &mut Kosmos, tx: &mut Tx, role: ColorRole, mode: Mode, value: Option<String>) {
    let colors = role.set(colors_of(state.appearance(), mode), value);
    super::change(state, tx, colors_patch(mode, colors));
}

pub fn colors_editor(state: &Kosmos, appearance: &Appearance, system_dark: bool, design: &Design, layer: &mut Vec<El>) -> El {
    let theme = &design.theme;
    let fallback = ColorsEditor::default();
    let editor = state.features.get::<ColorsEditor>().unwrap_or(&fallback);
    let mode = editor.mode.unwrap_or_else(|| Mode::resolve(appearance.scheme, system_dark));
    let colors = colors_of(appearance, mode);
    let roles: &[ColorRole] = if editor.more {
        &[ColorRole::Background, ColorRole::Accent, ColorRole::Surface, ColorRole::Text, ColorRole::Border]
    } else {
        &[ColorRole::Background, ColorRole::Accent]
    };
    let rows = roles.iter().enumerate().map(|(index, role)| {
        let open = editor.picker.filter(|open| open.role == *role).map(|open| (open.hsv, &editor.hex));
        divided(color_field(*role, colors, mode, open, design, layer), index > 0, theme)
    });
    let rows: Vec<El> = rows.collect();
    let card = depth::surface(col().w_full().px(space(4.0)).radius(theme.radius.xl), theme).children(rows).child(divided(more_button(editor.more, theme), true, theme));
    let modes = segmented_choices("settings-colors-mode", "Appearance to edit", &MODES, mode, design, |state, mode, _| edit_mode(state, mode));
    field_with_aside("Colors", Some(modes), [card], theme)
}

/// A hairline above every row but the first.
fn divided(e: El, below_another: bool, theme: &Theme) -> El {
    if below_another { e.border_sides([1.0, 0.0, 0.0, 0.0], theme.border) } else { e }
}

fn more_button(more: bool, theme: &Theme) -> El {
    let chevron = icon(&icons::CHEVRON_DOWN, ICON)
        .color(theme.muted_foreground)
        .group_color(theme.foreground)
        .icon_rotation(if more { std::f32::consts::PI } else { 0.0 })
        .motion(CONTROL);
    let label = text(if more { "Fewer colors" } else { "More colors" }).font(theme.text.sm).color(theme.muted_foreground).group_color(theme.foreground);
    let line = row().key("settings-more-colors").w_full().center_y().gap(space(1.5)).py(space(3.0)).hover_group().child(chevron).child(label);
    headless::Button::new(eased_hover(line).focus_ring(2.0, 0.0, theme.ring)).expanded(more).on_press(toggle_more).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kosmos_contracts::default_settings;
    use kosmos_design::color_space::is_hex_color;

    fn dark() -> ThemeColors {
        default_settings().appearance.dark
    }

    #[test]
    fn a_derived_color_shows_the_step_the_palette_gives_it() {
        let scale = neutral_scale(&dark().background, Mode::Dark);
        assert_eq!(ColorRole::Surface.shown(&dark(), Mode::Dark), scale[1]);
        assert_eq!(ColorRole::Text.shown(&dark(), Mode::Dark), scale[11]);
        assert_eq!(ColorRole::Border.shown(&dark(), Mode::Dark), scale[5]);
        let light = default_settings().appearance.light;
        assert_eq!(ColorRole::Surface.shown(&light, Mode::Light), neutral_scale(&light.background, Mode::Light)[0]);
    }

    #[test]
    fn the_users_own_color_shows_over_the_derived_one() {
        let colors = ColorRole::Surface.set(&dark(), Some("#222222".into()));
        assert_eq!(ColorRole::Surface.shown(&colors, Mode::Dark), "#222222");
        assert_eq!(ColorRole::Surface.value(&ColorRole::Surface.set(&colors, None)), None);
    }

    #[test]
    fn background_and_accent_cannot_be_handed_back() {
        assert_eq!(ColorRole::Background.set(&dark(), None), dark());
        assert_eq!(ColorRole::Accent.set(&dark(), None), dark());
        assert!(!ColorRole::Background.derivable() && !ColorRole::Accent.derivable() && ColorRole::Border.derivable());
    }

    #[test]
    fn setting_a_role_changes_only_that_role() {
        let colors = ColorRole::Accent.set(&dark(), Some("#3b9eff".into()));
        assert_eq!(colors, ThemeColors { accent: "#3b9eff".into(), ..dark() });
    }

    #[test]
    fn the_picker_speaks_the_hex_codes_the_server_accepts() {
        let hsv = Hsv::from_hex("#3B9EFF").expect("a hex code");
        assert_eq!(hsv.hex(), "#3b9eff");
        assert!(is_hex_color(&Hsv { h: 200.0, s: 0.5, v: 0.5 }.hex()));
    }

    #[test]
    fn opening_a_picker_starts_from_the_color_on_screen_and_dragging_sets_it() {
        let mut state = Kosmos::default();
        state.settings.settings = Some(default_settings());
        toggle_picker(&mut state, ColorRole::Surface, Mode::Dark);
        let editor = state.features.get::<ColorsEditor>().expect("the editor was written");
        assert_eq!(editor.hex.text, neutral_scale(&dark().background, Mode::Dark)[1]);
        assert_eq!(editor.picker.map(|open| open.role), Some(ColorRole::Surface));
        toggle_picker(&mut state, ColorRole::Surface, Mode::Dark);
        assert!(state.features.get::<ColorsEditor>().is_some_and(|editor| editor.picker.is_none()));
    }
}
