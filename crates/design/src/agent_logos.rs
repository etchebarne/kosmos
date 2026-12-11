//! The one place an agent gets its logo. Each is the vendor's own mark, from LobeHub's icon set
//! (MIT), with tiles stripped so all of them sit on the surface alike. Monochrome marks take their
//! element's color and follow the theme; the others keep their own.

use kosmos_contracts::AgentId;
use rune::{El, Icon, icon};

pub static CLAUDE: Icon = Icon::svg("claude", include_str!("../assets/agent-logos/claude.svg"));
pub static CODEX: Icon = Icon::svg("codex", include_str!("../assets/agent-logos/codex.svg"));
pub static GEMINI: Icon = Icon::svg("gemini", include_str!("../assets/agent-logos/gemini.svg"));
pub static OPENCODE: Icon = Icon::svg("opencode", include_str!("../assets/agent-logos/opencode.svg"));
pub static GROK: Icon = Icon::svg("grok", include_str!("../assets/agent-logos/grok.svg"));

/// Matched on `AgentId`, so a new agent doesn't compile until it has a logo.
pub fn agent_logo_icon(agent: AgentId) -> &'static Icon {
    match agent {
        AgentId::Claude => &CLAUDE,
        AgentId::Codex => &CODEX,
        AgentId::Gemini => &GEMINI,
        AgentId::Opencode => &OPENCODE,
        AgentId::Grok => &GROK,
    }
}

/// The logo beside the agent's name, where it's decorative.
pub fn agent_logo(agent: AgentId, size: f32) -> El {
    icon(agent_logo_icon(agent), size).a11y_hidden()
}

/// The logo standing alone, named for screen readers.
pub fn labelled_agent_logo(agent: AgentId, size: f32, label: &str) -> El {
    icon(agent_logo_icon(agent), size).role("img").label(label)
}
