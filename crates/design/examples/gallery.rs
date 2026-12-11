//! The design system on one window, a page per scene, to check it by eye without the app:
//! `cargo run -p kosmos-design --example design-gallery -- --snap out.png --scene buttons-light-flat`.
//! Scenes are `<page>-<dark|light>` and `<page>-<dark|light>-flat`.

use kosmos_contracts::{AgentId, Appearance, ColorScheme, Surfaces, default_settings};
use kosmos_design::components::{Button, ButtonSize, ButtonVariant, Disclosure, Input, Tabs, dialog, dialog_footer, menu, radio_item, spinner, tooltip, tooltip_style};
use kosmos_design::tone::{Tone, meter};
use kosmos_design::typography::medium;
use kosmos_design::{Design, Theme, agent_logos, brand, conversation, depth, fonts, icons};
use rune::{AppSpec, Color, Cx, El, Icon, TextEdit, TextStyle, col, el, icon, row, text};
use rune_kit::{Checkbox, MenuItem, Placement, Slider, Switch, Tooltip};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Tokens,
    Depth,
    Buttons,
    Inputs,
    Menu,
    Dialog,
    Tabs,
    Icons,
}

struct Gallery {
    page: Page,
    appearance: Appearance,
    tab: usize,
    open: bool,
    sync: bool,
    volume: f32,
    name: TextEdit,
    empty: TextEdit,
    wrong: TextEdit,
}

fn init() -> Gallery {
    Gallery {
        page: Page::Tokens,
        appearance: default_settings().appearance,
        tab: 0,
        open: true,
        sync: true,
        volume: 0.6,
        name: TextEdit::new("kosmos"),
        empty: TextEdit::new(""),
        wrong: TextEdit::new("not a branch"),
    }
}

fn show(gallery: &mut Gallery, page: Page, scheme: ColorScheme, surfaces: Surfaces) {
    gallery.page = page;
    gallery.appearance.scheme = scheme;
    gallery.appearance.surfaces = surfaces;
}

macro_rules! scenes {
    ($($name:literal => $page:ident),* $(,)?) => {
        &[$(
            (concat!($name, "-dark"), |gallery| show(gallery, Page::$page, ColorScheme::Dark, Surfaces::Textured)),
            (concat!($name, "-light"), |gallery| show(gallery, Page::$page, ColorScheme::Light, Surfaces::Textured)),
            (concat!($name, "-dark-flat"), |gallery| show(gallery, Page::$page, ColorScheme::Dark, Surfaces::Flat)),
            (concat!($name, "-light-flat"), |gallery| show(gallery, Page::$page, ColorScheme::Light, Surfaces::Flat)),
        )*]
    };
}

type Scene = (&'static str, fn(&mut Gallery));

const SCENES: &[Scene] = scenes! {
    "tokens" => Tokens,
    "depth" => Depth,
    "buttons" => Buttons,
    "inputs" => Inputs,
    "menu" => Menu,
    "dialog" => Dialog,
    "tabs" => Tabs,
    "icons" => Icons,
};

fn view(gallery: &Gallery, cx: &mut Cx<Gallery>) -> El {
    let design = Design::current(&gallery.appearance, cx.system_dark());
    let mut layer = Vec::new();
    let page = match gallery.page {
        Page::Tokens => tokens(&design.theme),
        Page::Depth => surfaces(&design.theme),
        Page::Buttons => buttons(&design),
        Page::Inputs => inputs(gallery, &design),
        Page::Menu => menus(gallery, &design, &mut layer),
        Page::Dialog => dialogs(gallery, &design, &mut layer),
        Page::Tabs => tabs(gallery, &design, &mut layer),
        Page::Icons => glyphs(&design.theme),
    };
    let body = col().fill(design.theme.background).padding(24.0).gap(20.0).child(page);
    rune_kit::root(body, layer)
}

fn caption(label: &str, theme: &Theme) -> El {
    text(label).font(theme.text.caption).color(theme.muted_foreground)
}

fn section(title: &str, content: El, theme: &Theme) -> El {
    col().gap(8.0).child(text(title).font(medium(theme.text.label)).color(theme.foreground)).child(content)
}

fn swatch(name: &str, color: Color, theme: &Theme) -> El {
    let chip = el().size(72.0, 36.0).radius(theme.radius.md).fill(color).border(1.0, theme.border);
    col().gap(4.0).child(chip).child(caption(name, theme))
}

fn tokens(theme: &Theme) -> El {
    let roles = [
        ("background", theme.background),
        ("card", theme.card),
        ("popover", theme.popover),
        ("primary", theme.primary),
        ("secondary", theme.secondary),
        ("muted", theme.muted),
        ("accent", theme.accent),
        ("border", theme.border),
        ("input", theme.input),
        ("ring", theme.ring),
        ("destructive", theme.destructive),
        ("success", theme.success),
        ("warning", theme.warning),
        ("idle", theme.idle),
        ("chip-image", theme.chip_image),
        ("chip-file", theme.chip_file),
        ("diff-added", theme.diff_added),
        ("diff-removed", theme.diff_removed),
    ];
    let swatches = row().flex_wrap().gap(10.0).children(roles.map(|(name, color)| swatch(name, color, theme)));
    let steps = row().children(theme.neutral.map(|step| el().size(48.0, 28.0).fill(step)));
    let identities = row().gap(8.0).children((0..8).map(|index| monogram(index, theme)));
    col()
        .gap(20.0)
        .child(section("Roles", swatches, theme))
        .child(section("Neutral steps", steps, theme))
        .child(section("Identity", identities, theme))
        .child(section("Type", type_scale(theme), theme))
        .child(section("Text", inks(theme), theme))
}

fn monogram(index: usize, theme: &Theme) -> El {
    let identity = theme.identity_for(index);
    let letter = text(["K", "O", "S", "M", "O", "S", "A", "D"][index]).font(medium(theme.text.sm)).color(identity.ink);
    identity.washed(el().size(32.0, 32.0).radius(theme.radius.md).center().child(letter))
}

fn type_scale(theme: &Theme) -> El {
    let scale = &theme.text;
    let samples: [(&str, TextStyle); 7] = [
        ("caption 11", scale.caption),
        ("xs 12", scale.xs),
        ("label 13", scale.label),
        ("sm 14", scale.sm),
        ("title 15", scale.title),
        ("base 16", scale.base),
        ("heading 26", scale.heading),
    ];
    let line = |(name, style): (&str, TextStyle)| text(name).font(style).color(theme.foreground);
    row().gap(16.0).items_end().children(samples.map(line)).child(text("mono 13").font(scale.mono).color(theme.foreground))
}

fn inks(theme: &Theme) -> El {
    let inks = [
        ("foreground", theme.foreground),
        ("muted", theme.muted_foreground),
        ("faint", theme.faint_foreground),
        ("destructive", theme.destructive_foreground),
        ("success", theme.success_foreground),
        ("warning", theme.warning_foreground),
    ];
    row().gap(16.0).children(inks.map(|(name, ink)| text(name).font(theme.text.sm).color(ink)))
}

fn slab(name: &str, face: El, ink: Color, theme: &Theme) -> El {
    let label = text(name).font(theme.text.sm).color(ink);
    col().gap(8.0).child(face.size(180.0, 96.0).center().child(label))
}

fn surfaces(theme: &Theme) -> El {
    let radius = theme.radius.xl;
    let slabs = [
        slab("depth::control", depth::control(el().radius(radius), theme), theme.foreground, theme),
        slab("depth::tinted", depth::tinted(el().radius(radius), theme), theme.primary_foreground, theme),
        slab("depth::surface", depth::surface(el().radius(radius), theme), theme.foreground, theme),
        slab("depth::overlay", depth::overlay(el().radius(radius), theme), theme.foreground, theme),
        slab("depth::well", depth::well(el().radius(radius), theme), theme.foreground, theme),
        slab("depth::ghost", depth::ghost(el().radius(radius), theme), theme.foreground, theme),
    ];
    let card = depth::surface(col().radius(radius).padding(16.0).gap(12.0).w(420.0), theme)
        .child(text("Usage").font(medium(theme.text.title)).color(theme.card_foreground))
        .child(text("A card resting on the canvas, with a well cut into it.").font(theme.text.sm).color(theme.muted_foreground))
        .child(meters(theme));
    col().gap(24.0).child(row().flex_wrap().gap(20.0).children(slabs)).child(card)
}

fn meters(theme: &Theme) -> El {
    let bar = |tone: Tone, share: f32| {
        let colors = tone.colors(theme);
        colors.glow(meter(depth::well(el().w_full().h(10.0), theme), colors, share))
    };
    let forecast = Tone::Warning.colors(theme).stripes(388.0, 10.0, 3.0);
    col().gap(10.0).child(bar(Tone::Healthy, 0.35)).child(bar(Tone::Warning, 0.7)).child(bar(Tone::Urgent, 0.92)).child(forecast)
}

const VARIANTS: [(&str, ButtonVariant); 6] = [
    ("Default", ButtonVariant::Default),
    ("Secondary", ButtonVariant::Secondary),
    ("Outline", ButtonVariant::Outline),
    ("Ghost", ButtonVariant::Ghost),
    ("Destructive", ButtonVariant::Destructive),
    ("Link", ButtonVariant::Link),
];

fn buttons(design: &Design) -> El {
    let theme = &design.theme;
    let sized = |size: ButtonSize| row().gap(10.0).center_y().children(VARIANTS.map(|(label, variant)| Button::new(label).variant(variant).size(size).build(design)));
    let with_icons = row()
        .gap(10.0)
        .center_y()
        .child(Button::new("New thread").leading(&icons::PLUS).key("new-thread").build(design))
        .child(Button::new("Branch").key("branch").variant(ButtonVariant::Secondary).leading(&icons::GIT_BRANCH).trailing(&icons::CHEVRON_DOWN).build(design))
        .child(Button::new("Open").variant(ButtonVariant::Outline).open(true).build(design))
        .child(Button::new("Disabled").disabled(true).build(design))
        .child(Button::new("Disabled").variant(ButtonVariant::Secondary).disabled(true).build(design));
    let icon_sizes = [ButtonSize::IconXs, ButtonSize::IconSm, ButtonSize::Icon, ButtonSize::IconLg];
    let lone = |variant: ButtonVariant| icon_sizes.map(move |size| Button::icon(&icons::SETTINGS, "Settings").variant(variant).size(size).build(design));
    let icon_only = row()
        .gap(10.0)
        .center_y()
        .children(lone(ButtonVariant::Secondary))
        .children(lone(ButtonVariant::Ghost))
        .children(lone(ButtonVariant::Default));
    col()
        .gap(20.0)
        .child(section("Default (32)", sized(ButtonSize::Default), theme))
        .child(section("Large (36)", sized(ButtonSize::Lg), theme))
        .child(section("Small (28)", sized(ButtonSize::Sm), theme))
        .child(section("Extra small (24)", sized(ButtonSize::Xs), theme))
        .child(section("Icons, open and disabled", with_icons, theme))
        .child(section("Icon only", icon_only, theme))
        .child(section("On a card", depth::surface(row().padding(16.0).radius(theme.radius.xl), theme).child(sized(ButtonSize::Default)), theme))
}

fn inputs(gallery: &Gallery, design: &Design) -> El {
    let theme = &design.theme;
    let field = |label: &str, input: Input| col().gap(6.0).w(280.0).child(caption(label, theme)).child(input.build(design));
    let fields = row()
        .flex_wrap()
        .gap(20.0)
        .child(field("Filled", Input::new(&gallery.name).label("Name").on_edit(|gallery: &mut Gallery| &mut gallery.name)))
        .child(field("Placeholder", Input::new(&gallery.empty).label("Search").placeholder("Search threads").on_edit(|gallery: &mut Gallery| &mut gallery.empty)))
        .child(field("Invalid", Input::new(&gallery.wrong).label("Branch").invalid(true)))
        .child(field("Disabled", Input::new(&gallery.name).label("Locked").disabled(true)));
    let kit = &design.kit;
    let controls = row()
        .gap(24.0)
        .center_y()
        .child(Switch::new(gallery.sync).label("Sync").on_toggle(|gallery: &mut Gallery| gallery.sync = !gallery.sync).build(kit))
        .child(Switch::new(false).label("Off").build(kit))
        .child(Checkbox::new(true).label("Checked").build(kit))
        .child(Checkbox::new(false).label("Unchecked").build(kit))
        .child(Slider::new("volume", gallery.volume).width(200.0).on_change(|gallery: &mut Gallery, value, _| gallery.volume = value).build(kit));
    let on_card = depth::surface(col().padding(16.0).gap(12.0).w(320.0).radius(theme.radius.xl), theme)
        .child(text("In a card").font(medium(theme.text.sm)).color(theme.card_foreground))
        .child(Input::new(&gallery.empty).label("Message").placeholder("Ask anything").build(design));
    col()
        .gap(24.0)
        .child(section("Input", fields, theme))
        .child(section("rune-kit controls on the Kosmos kit", controls, theme))
        .child(on_card)
}

fn menus(gallery: &Gallery, design: &Design, layer: &mut Vec<El>) -> El {
    let trigger = Button::new("Model").variant(ButtonVariant::Secondary).trailing(&icons::CHEVRON_DOWN).open(gallery.open).key("model").build(design);
    let model = menu("model-menu")
        .trigger(trigger)
        .open(gallery.open)
        .group_label("Model")
        .item(radio_item("Opus", true))
        .item(radio_item("Sonnet", false))
        .item(radio_item("Haiku", false))
        .separator()
        .item(MenuItem::new("Copy thread").icon(&icons::COPY).shortcut("Ctrl+C"))
        .item(MenuItem::new("Compact").icon(&icons::MINIMIZE_2))
        .separator()
        .item(MenuItem::new("Delete thread").danger(true))
        .on_close(|gallery: &mut Gallery| gallery.open = false)
        .build(&design.kit, layer);
    let history = Button::icon(&icons::HISTORY, "History").variant(ButtonVariant::Ghost).key("history").build(design);
    let shown = Tooltip::new("hint").trigger(history).label("History").open(true).placement(Placement::Right).render(&tooltip_style(design), layer);
    row().gap(16.0).child(model).child(shown)
}

fn dialogs(gallery: &Gallery, design: &Design, layer: &mut Vec<El>) -> El {
    let theme = &design.theme;
    let actions = dialog_footer([
        Button::new("Cancel").variant(ButtonVariant::Outline).on_press(|gallery: &mut Gallery| gallery.open = false).build(design),
        Button::new("Delete").variant(ButtonVariant::Destructive).build(design),
    ]);
    dialog("delete", "Delete this thread?", design)
        .open(gallery.open)
        .description("Its messages and attachments are removed from this machine. This can't be undone.")
        .child(Input::new(&gallery.empty).label("Confirm").placeholder("Type the thread's name to confirm").build(design))
        .footer(actions)
        .on_close(|gallery: &mut Gallery| gallery.open = false)
        .build(&design.kit, layer);
    let behind = depth::surface(col().padding(16.0).gap(8.0).w(360.0).radius(theme.radius.xl), theme)
        .child(text("Behind the dialog").font(medium(theme.text.sm)).color(theme.card_foreground))
        .child(Button::new("Open dialog").on_press(|gallery: &mut Gallery| gallery.open = true).build(design));
    row().child(behind)
}

fn tabs(gallery: &Gallery, design: &Design, layer: &mut Vec<El>) -> El {
    let theme = &design.theme;
    let panel = |copy: &str| text(copy).font(theme.text.sm).color(theme.muted_foreground);
    let strip = Tabs::new("settings", "Settings")
        .tab("appearance", "Appearance")
        .glyph(&icons::PALETTE)
        .panel(panel("Colors, font, corners and surfaces."))
        .tab("agents", "Agents")
        .glyph(&icons::BOT)
        .panel(panel("Which agents run, and how."))
        .tab("usage", "Usage")
        .panel(panel("How close each agent is to its limits."))
        .tab("server", "Server")
        .disabled(true)
        .selected(gallery.tab)
        .on_select(|gallery: &mut Gallery, index, _| gallery.tab = index)
        .build(design);
    let opened = Disclosure::new("ran", true)
        .label("Ran 3 commands")
        .content(col().pl(8.0).child(text("pnpm check").font(theme.text.mono).color(theme.foreground)))
        .build(design);
    let closed = Disclosure::new("read", false).label("Read 12 files").build(design);
    let busy = row().gap(8.0).center_y().child(spinner("Working", design)).child(conversation::shimmer_text("Thinking about the palette", theme.text.sm, theme));
    let named = tooltip("named", Button::icon(&icons::COPY, "Copy").variant(ButtonVariant::Secondary).build(design), "Copy", design, layer);
    col()
        .gap(24.0)
        .child(section("Tabs", strip, theme))
        .child(section("Disclosure", col().w(320.0).child(opened).child(closed), theme))
        .child(section("Spinner and shimmer", busy, theme))
        .child(section("Tooltip trigger", named, theme))
}

const GLYPHS: [&Icon; 46] = [
    &icons::ARROW_DOWN, &icons::ARROW_LEFT, &icons::ARROW_UP, &icons::BOT, &icons::BRAIN, &icons::CHECK, &icons::CHEVRON_DOWN,
    &icons::CHEVRON_RIGHT, &icons::COPY, &icons::CORNER_DOWN_RIGHT, &icons::CORNER_LEFT_UP, &icons::EYE, &icons::EYE_OFF,
    &icons::FILE_PEN, &icons::FILE_TEXT, &icons::FOLDER, &icons::FOLDER_OPEN, &icons::GIT_BRANCH, &icons::GLOBE, &icons::HAMMER,
    &icons::HISTORY, &icons::IMAGE, &icons::LIST_PLUS, &icons::LOADER_CIRCLE, &icons::MESSAGES_SQUARE, &icons::MINIMIZE_2,
    &icons::MONITOR, &icons::MOON, &icons::PALETTE, &icons::PAPERCLIP, &icons::PLAY, &icons::PLUG, &icons::PLUS, &icons::REFRESH_CW,
    &icons::ROTATE_CCW, &icons::SEARCH, &icons::SERVER, &icons::SETTINGS, &icons::SHIELD_CHECK, &icons::SQUARE, &icons::SQUARE_PEN,
    &icons::SUN, &icons::TERMINAL, &icons::TRIANGLE_ALERT, &icons::WRENCH, &icons::X,
];

const AGENTS: [AgentId; 5] = [AgentId::Claude, AgentId::Codex, AgentId::Gemini, AgentId::Opencode, AgentId::Grok];

fn glyphs(theme: &Theme) -> El {
    let lucide = row().flex_wrap().gap(14.0).w(560.0).children(GLYPHS.map(|glyph| icon(glyph, 20.0).color(theme.foreground)));
    let logos = row().gap(16.0).center_y().children(AGENTS.map(|agent| agent_logos::agent_logo(agent, 28.0).color(theme.foreground)));
    let small = row().gap(12.0).center_y().children(AGENTS.map(|agent| agent_logos::agent_logo(agent, 16.0).color(theme.muted_foreground)));
    let mark = row().gap(16.0).center_y().child(brand::kosmos_mark(48.0).color(theme.primary)).child(brand::kosmos_mark(20.0).color(theme.foreground));
    col()
        .gap(24.0)
        .child(section("Lucide", lucide, theme))
        .child(section("Agent logos", logos, theme))
        .child(section("Agent logos, small and muted", small, theme))
        .child(section("Kosmos mark", mark, theme))
}

fn main() {
    rune::run(AppSpec::<Gallery> {
        scenes: SCENES,
        fonts: fonts::FONTS,
        families: fonts::families(default_settings().appearance.font),
        ..AppSpec::new("Kosmos design", (960.0, 720.0), init, view)
    });
}
