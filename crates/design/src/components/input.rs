//! A sunken text field: rune-kit's `TextInput` without its own box, set in a well.

use rune::{El, TextEdit, Tx};
use rune_kit::TextInput;

use crate::depth;
use crate::design::Design;
use crate::mixing::fade;
use crate::spacing::space;
use crate::theme::Theme;

pub struct Input {
    field: TextInput,
    focused: bool,
    invalid: bool,
    disabled: bool,
}

impl Input {
    pub fn new(edit: &TextEdit) -> Input {
        Input { field: TextInput::new(edit).plain(), focused: edit.focused, invalid: false, disabled: false }
    }

    pub fn placeholder(self, placeholder: impl Into<String>) -> Self {
        self.with(|field| field.placeholder(placeholder))
    }

    /// What screen readers call the field; a visible label goes beside it.
    pub fn label(self, label: impl Into<String>) -> Self {
        self.with(|field| field.label(label))
    }

    pub fn width(self, width: f32) -> Self {
        self.with(|field| field.width(Some(width)))
    }

    /// Only the edge says so: rune-kit's own invalid field would also turn the text red.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.with(|field| field.read_only(disabled))
    }

    /// Where the field's text lives in the app's state.
    pub fn on_edit<S: 'static>(self, edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self {
        self.with(|field| field.on_edit(edit))
    }

    pub fn on_change<S: 'static>(self, changed: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.with(|field| field.on_change(changed))
    }

    pub fn on_submit<S: 'static>(self, submitted: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.with(|field| field.on_submit(submitted))
    }

    /// Anything else rune-kit's field takes: icons, a clear button, a secure field.
    pub fn with(mut self, configure: impl FnOnce(TextInput) -> TextInput) -> Self {
        self.field = configure(self.field);
        self
    }

    /// The field alone, for a row that draws its own box around it, such as a search bar.
    pub fn build_bare(self, design: &Design) -> El {
        self.field.text_style(design.theme.text.sm).build(&design.field_kit)
    }

    pub fn build(self, design: &Design) -> El {
        let theme = &design.theme;
        let field = self.field.height(space(8.0)).text_style(theme.text.sm).build(&design.field_kit);
        let well = depth::well(field.radius(theme.radius.lg), theme);
        let ringed = ringed(well.invalid(self.invalid), self.focused, self.invalid, theme);
        if self.disabled { ringed.layer_opacity(0.5) } else { ringed }
    }
}

/// The edge and halo that say the field has focus, or holds something wrong.
fn ringed(e: El, focused: bool, invalid: bool, theme: &Theme) -> El {
    if invalid {
        let strength = if theme.is_dark() { (0.5, 0.4) } else { (1.0, 0.2) };
        return e.border(1.0, fade(theme.destructive, strength.0)).outline(3.0, 0.0, fade(theme.destructive, strength.1));
    }
    if focused { e.border(1.0, theme.ring).outline(3.0, 0.0, theme.focus_halo()) } else { e }
}
