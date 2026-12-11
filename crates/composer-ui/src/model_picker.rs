//! The agent, its model and how hard the model thinks, chosen side by side in one popover.

use std::collections::BTreeMap;

use kosmos_app::Kosmos;
use kosmos_app::stores::settings;
use kosmos_contracts::{AgentChatOptions, AgentId, AgentReadiness, ChatSettingsPatch, ModelOption, SettingsPatch};
use kosmos_design::agent_logos::agent_logo;
use kosmos_design::motion::eased_hover;
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use kosmos_design::{Design, Theme, depth, icons};
use rune::{El, Key, KeyEvent, Orientation, Tx, col, edit_access, el, hairline, icon, row, text};
use rune_kit::headless::{self, TabItem, TabState};
use rune_kit::{Placement, Popover, PopupItem, PopupList, TextInput};

use crate::footer_trigger::FooterTrigger;
use crate::view_state::{OpenMenu, part_key, view, view_mut};

const MODELS_WIDTH: f32 = space(64.0);
const EFFORTS_WIDTH: f32 = space(44.0);
const HEIGHT: f32 = space(80.0);
const HEADER: f32 = space(10.0);
const RAIL_TAB: f32 = space(8.0);
const RAIL_WIDTH: f32 = RAIL_TAB + space(3.0);
/// The room around each list, which its rows' highlight stays inside.
const LIST_INSET: f32 = space(1.5);
const LIST_HEIGHT: f32 = HEIGHT - HEADER - 1.0 - 2.0 * LIST_INSET;
/// The effort a model runs with when none is chosen.
const DEFAULT_EFFORT: &str = "";

pub(crate) struct ModelPicker<'a> {
    pub draft_key: &'a str,
    pub agent_id: AgentId,
    /// Offered while the thread doesn't exist yet; afterwards its agent is set.
    pub can_change_agent: bool,
    pub model: Option<&'a ModelOption>,
    pub effort: Option<&'a str>,
    /// Shown as the agent's logo alone, in a composer too narrow for its name.
    pub compact: bool,
}

impl ModelPicker<'_> {
    pub fn build(self, state: &Kosmos, design: &Design, layer: &mut Vec<El>) -> El {
        let open = view(state, self.draft_key).is_some_and(|view| view.open_menu == Some(OpenMenu::Model));
        let key = part_key("model", self.draft_key);
        let closed = self.draft_key.to_owned();
        let popover = Popover::new(key).trigger(self.trigger(state, design, open)).label("Model").placement(Placement::TopStart).gutter(space(1.5)).padding(0.0).open(open);
        let sized = popover.width(self.width()).on_close(move |state: &mut Kosmos| view_mut(state, &closed).open_menu = None);
        let filled = if open { sized.child(self.columns(state, design)) } else { sized };
        // In a narrow composer the picker gives way first, its label truncating.
        filled.build(&design.kit, layer).shrink()
    }

    fn efforts(&self) -> &[kosmos_contracts::EffortOption] {
        self.model.map_or(&[], |model| model.efforts.as_slice())
    }

    fn width(&self) -> f32 {
        let rail = if self.can_change_agent { RAIL_WIDTH + 1.0 } else { 0.0 };
        let efforts = if self.efforts().is_empty() { 0.0 } else { EFFORTS_WIDTH + 1.0 };
        rail + MODELS_WIDTH + efforts
    }

    fn trigger(&self, state: &Kosmos, design: &Design, open: bool) -> El {
        let theme = &design.theme;
        let name = self.model.map_or_else(|| state.agents.name(self.agent_id), |model| model.name.clone());
        let effort = self.efforts().iter().find(|effort| Some(effort.id.as_str()) == self.effort);
        let effort_name = effort.map(|effort| text(&effort.name).font(medium(theme.text.label)).color(theme.faint_foreground));
        let logo = agent_logo(self.agent_id, space(3.5)).color(theme.muted_foreground);
        let label = text(name).font(medium(theme.text.label)).color(theme.muted_foreground).truncate();
        let content: Vec<El> = [Some(logo), Some(label), effort_name].into_iter().flatten().collect();
        let (toggled, chosen) = (self.draft_key.to_owned(), self.model.map(|model| model.id.clone()));
        let agent_id = self.agent_id;
        FooterTrigger { key: format!("{}-button", part_key("model", self.draft_key)), name: "Model", content, open, disabled: false, compact: self.compact }
            .build(design, move |state: &mut Kosmos, _: &mut Tx| toggle(state, &toggled, agent_id, chosen.as_deref()))
    }

    fn columns(&self, state: &Kosmos, design: &Design) -> El {
        let theme = &design.theme;
        let divider = || el().w(1.0).fill(theme.border);
        let rail = self.can_change_agent.then(|| [agent_rail(state, design, self.draft_key, self.agent_id), divider()]);
        let efforts = (!self.efforts().is_empty()).then(|| [divider(), self.effort_column(design)]);
        row().h(HEIGHT).children(rail.into_iter().flatten()).child(self.model_column(state, design)).children(efforts.into_iter().flatten())
    }

    fn model_column(&self, state: &Kosmos, design: &Design) -> El {
        let theme = &design.theme;
        let options = state.chat_options.options.get(&self.agent_id);
        let found = found_models(options, &search_text(state, self.draft_key));
        let active = view(state, self.draft_key).map_or(0, |view| view.model_active).min(found.len().saturating_sub(1));
        let items = found.iter().map(|model| {
            let chosen = Some(model.id.as_str()) == self.model.map(|model| model.id.as_str());
            let check = chosen.then(|| icon(&icons::CHECK, space(4.0)).color(theme.foreground));
            let item = PopupItem::new(&model.id, &model.name).leading(agent_logo(self.agent_id, space(3.5)).color(theme.foreground));
            check.into_iter().fold(item, PopupItem::trailing)
        });
        let (hovered, picked) = (self.draft_key.to_owned(), self.draft_key.to_owned());
        let agent_id = self.agent_id;
        let list = PopupList::<Kosmos>::new(part_key("models", self.draft_key), "")
            .label("Models")
            .width(MODELS_WIDTH - 2.0 * LIST_INSET)
            .max_height(LIST_HEIGHT)
            .padding(0.0)
            .empty_message(empty_message(options))
            .items(items)
            .active((!found.is_empty()).then_some(active))
            .on_active(move |state: &mut Kosmos, index| view_mut(state, &hovered).model_active = index)
            .on_choose(move |state: &mut Kosmos, id, tx| pick_model(state, tx, &picked, agent_id, id))
            .build_list(&design.kit);
        col().w(MODELS_WIDTH).child(self.search(state, design)).child(hairline(theme.border)).child(inset(list))
    }

    /// Opening the picker goes straight to the search, so typing narrows the models.
    fn search(&self, state: &Kosmos, design: &Design) -> El {
        let edit = view(state, self.draft_key).map(|view| view.model_search.clone()).unwrap_or_default();
        let (edited, changed, keyed) = (self.draft_key.to_owned(), self.draft_key.to_owned(), self.draft_key.to_owned());
        let agent_id = self.agent_id;
        TextInput::new(&edit)
            .plain()
            .placeholder("Search models")
            .label("Search models")
            .leading_icon(&icons::SEARCH)
            .height(HEADER)
            .width(None)
            .text_style(design.theme.text.sm)
            .on_edit(edit_access(move |state: &mut Kosmos| &mut view_mut(state, &edited).model_search))
            .on_change(move |state: &mut Kosmos, _: &mut Tx| view_mut(state, &changed).model_active = 0)
            .on_key(move |state: &mut Kosmos, event: &KeyEvent, tx: &mut Tx| search_key(state, tx, &keyed, agent_id, event))
            .build(&design.kit)
            .key(part_key("model-search", self.draft_key))
    }

    fn effort_column(&self, design: &Design) -> El {
        let theme = &design.theme;
        let heading = row().h(HEADER).px(space(3.0)).center_y().child(text("Reasoning").font(theme.text.sm).color(theme.muted_foreground));
        let chosen = self.effort.unwrap_or(DEFAULT_EFFORT);
        let offered = std::iter::once((DEFAULT_EFFORT, "Default")).chain(self.efforts().iter().map(|effort| (effort.id.as_str(), effort.name.as_str())));
        let items: Vec<PopupItem> = offered
            .map(|(id, name)| {
                let check = (id == chosen).then(|| icon(&icons::CHECK, space(4.0)).color(theme.foreground));
                check.into_iter().fold(PopupItem::new(id, name), PopupItem::trailing)
            })
            .collect();
        let active = std::iter::once(DEFAULT_EFFORT).chain(self.efforts().iter().map(|effort| effort.id.as_str())).position(|id| id == chosen);
        let picked = self.draft_key.to_owned();
        let agent_id = self.agent_id;
        let list = PopupList::<Kosmos>::new(part_key("efforts", self.draft_key), "")
            .label("Reasoning")
            .width(EFFORTS_WIDTH - 2.0 * LIST_INSET)
            .max_height(LIST_HEIGHT)
            .padding(0.0)
            .items(items)
            .active(active)
            .on_choose(move |state: &mut Kosmos, id, tx| pick_effort(state, tx, &picked, agent_id, id))
            .build_list(&design.kit);
        col().w(EFFORTS_WIDTH).child(heading).child(hairline(theme.border)).child(inset(list))
    }
}

fn inset(list: El) -> El {
    col().padding(LIST_INSET).child(list)
}

fn search_text(state: &Kosmos, draft_key: &str) -> String {
    view(state, draft_key).map(|view| view.model_search.text.clone()).unwrap_or_default()
}

/// The models whose name holds what was typed, in the agent's order.
pub(crate) fn found_models<'a>(options: Option<&'a AgentChatOptions>, search: &str) -> Vec<&'a ModelOption> {
    let wanted = search.trim().to_lowercase();
    options.map(|options| options.models.iter().filter(|model| model.name.to_lowercase().contains(&wanted)).collect()).unwrap_or_default()
}

pub(crate) fn empty_message(options: Option<&AgentChatOptions>) -> &'static str {
    match options {
        None => "Asking for models…",
        Some(options) if options.models.is_empty() => "Runs the agent's own default model",
        Some(_) => "No models found",
    }
}

/// Opens on the chosen model with an empty search, the caret in it.
fn toggle(state: &mut Kosmos, draft_key: &str, agent_id: AgentId, chosen: Option<&str>) {
    let at = state.chat_options.options.get(&agent_id).and_then(|options| options.models.iter().position(|model| Some(model.id.as_str()) == chosen)).unwrap_or(0);
    let view = view_mut(state, draft_key);
    if view.open_menu == Some(OpenMenu::Model) {
        view.open_menu = None;
        return;
    }
    view.open_menu = Some(OpenMenu::Model);
    view.model_search.clear();
    view.model_search.focused = true;
    view.model_active = at;
}

/// Up and Down move through the models while the caret stays in the search; Enter takes the one lit.
fn search_key(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, agent_id: AgentId, event: &KeyEvent) -> bool {
    let found: Vec<String> = found_models(state.chat_options.options.get(&agent_id), &search_text(state, draft_key)).iter().map(|model| model.id.clone()).collect();
    let view = view_mut(state, draft_key);
    let active = view.model_active.min(found.len().saturating_sub(1));
    match event.key {
        Key::Down if !found.is_empty() => view.model_active = (active + 1) % found.len(),
        Key::Up if !found.is_empty() => view.model_active = (active + found.len() - 1) % found.len(),
        Key::Enter => match found.get(active) {
            Some(id) => pick_model(state, tx, draft_key, agent_id, id),
            None => return false,
        },
        _ => return false,
    }
    true
}

fn chat_patch(patch: ChatSettingsPatch) -> SettingsPatch {
    SettingsPatch { chat: Some(patch), ..SettingsPatch::default() }
}

fn chosen<Value: Clone>(state: &Kosmos, map: impl Fn(&kosmos_contracts::ChatSettings) -> &BTreeMap<AgentId, Value>) -> BTreeMap<AgentId, Value> {
    state.settings.settings.as_ref().map(|settings| map(&settings.chat).clone()).unwrap_or_default()
}

/// Picking a model closes the picker unless it leaves an effort to choose.
fn pick_model(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, agent_id: AgentId, id: &str) {
    let mut models = chosen(state, |chat| &chat.models);
    models.insert(agent_id, id.to_owned());
    let has_efforts = state.chat_options.options.get(&agent_id).and_then(|options| options.models.iter().find(|model| model.id == id)).is_some_and(|model| !model.efforts.is_empty());
    if !has_efforts {
        view_mut(state, draft_key).open_menu = None;
    }
    settings::update(state, tx, chat_patch(ChatSettingsPatch { models: Some(models), ..ChatSettingsPatch::default() }));
}

/// The whole map is replaced, so leaving this agent out is how its effort goes back to default.
fn pick_effort(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, agent_id: AgentId, id: &str) {
    let mut efforts = chosen(state, |chat| &chat.efforts);
    efforts.remove(&agent_id);
    if id != DEFAULT_EFFORT {
        efforts.insert(agent_id, id.to_owned());
    }
    view_mut(state, draft_key).open_menu = None;
    settings::update(state, tx, chat_patch(ChatSettingsPatch { efforts: Some(efforts), ..ChatSettingsPatch::default() }));
}

/// A switch of agent starts on its chosen model with an empty search.
fn pick_agent(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, agent_id: AgentId) {
    let view = view_mut(state, draft_key);
    view.model_search.clear();
    view.model_active = 0;
    settings::update(state, tx, chat_patch(ChatSettingsPatch { agent: Some(agent_id), ..ChatSettingsPatch::default() }));
}

/// Agents as a rail of logos, whose models fill the panel beside it.
fn agent_rail(state: &Kosmos, design: &Design, draft_key: &str, agent_id: AgentId) -> El {
    let agents = &state.agents.agents;
    let ids: Vec<AgentId> = agents.iter().map(|agent| agent.id).collect();
    let tabs = agents.iter().map(|agent| TabItem::new(format!("{:?}", agent.id), &agent.name).disabled(agent.readiness != AgentReadiness::Ready));
    let (shown, theme, picked) = (ids.clone(), design.theme.clone(), draft_key.to_owned());
    headless::Tabs::new(part_key("agents", draft_key))
        .label("Agent")
        .orientation(Orientation::Vertical)
        .tablist(col().w(RAIL_WIDTH).gap(space(1.0)).padding(space(1.5)))
        .tabs(tabs)
        .selected_opt(ids.iter().position(|id| *id == agent_id))
        .render_tab(move |tab| agent_tab(tab, shown[tab.index], &theme))
        .on_select_tx(move |state: &mut Kosmos, index, _: &str, tx: &mut Tx| pick_agent(state, tx, &picked, ids[index]))
        .build_tablist()
}

/// Disabled agents still answer the pointer, so their tooltip can say why.
fn agent_tab(tab: TabState<'_>, agent_id: AgentId, theme: &Theme) -> El {
    let boxed = row().size(RAIL_TAB, RAIL_TAB).center().radius(theme.radius.md).focus_ring(3.0, 0.0, theme.focus_halo());
    let faced = if tab.selected { depth::control(boxed, theme) } else { eased_hover(boxed.hover_group()) };
    let ink = if tab.selected { theme.foreground } else { theme.muted_foreground };
    let logo = agent_logo(agent_id, space(4.0)).color(ink);
    let said = if tab.disabled { format!("{} isn't ready", tab.label) } else { tab.label.to_owned() };
    let helped = faced.child(logo).help(said);
    if tab.disabled { helped.layer_opacity(0.5) } else { helped }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(names: &[&str]) -> AgentChatOptions {
        let models = names.iter().map(|name| ModelOption { id: name.to_lowercase(), name: (*name).into(), description: None, efforts: Vec::new(), default_effort: None }).collect();
        AgentChatOptions { agent: AgentId::Claude, models, default_model: None, access_modes: Vec::new(), images: true }
    }

    #[test]
    fn a_search_narrows_the_models_by_name_whatever_the_case() {
        let offered = options(&["Opus 4.1", "Sonnet 4.5", "Haiku 4.5"]);
        let names = |search| found_models(Some(&offered), search).iter().map(|model| model.name.as_str()).collect::<Vec<_>>();
        assert_eq!(names(""), ["Opus 4.1", "Sonnet 4.5", "Haiku 4.5"]);
        assert_eq!(names(" 4.5 "), ["Sonnet 4.5", "Haiku 4.5"]);
        assert_eq!(names("OPUS"), ["Opus 4.1"]);
        assert!(names("gpt").is_empty());
        assert!(found_models(None, "").is_empty());
    }

    #[test]
    fn an_empty_list_says_why() {
        assert_eq!(empty_message(None), "Asking for models…");
        assert_eq!(empty_message(Some(&options(&[]))), "Runs the agent's own default model");
        assert_eq!(empty_message(Some(&options(&["Opus"]))), "No models found");
    }
}
