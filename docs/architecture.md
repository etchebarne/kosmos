# Architecture

Kosmos is an ADE: it runs coding agents, their terminals and worktrees, and gives you an editor around them. This document records the decisions behind the layout, not a feature list.

## Processes

```
┌──────────────── Electron ────────────────┐
│ main      spawns server, native features │
│ preload   window.kosmos (connection only)│
│ renderer  React UI ──────────┐           │
└──────────────────────────────┼───────────┘
                               │ WebSocket RPC (127.0.0.1, token)
┌──────────────── server (Node) ───────────┐
│ transport → handlers → core              │
└──────────────────────────────────────────┘
```

- **The server owns all state** and outlives nothing: it exits when the desktop app's stdin pipe closes, so a crashed shell never leaves an orphan. Running it as its own process keeps the UI responsive, lets the same server serve a CLI or a remote client later, and keeps Electron out of core.
- **The renderer talks to the server directly** over WebSocket, not through Electron IPC. Electron IPC is reserved for native shell features. The preload exposes one call: where the server is.
- **Auth:** the desktop app generates a random token per launch and passes it in the environment; the server rejects any upgrade without it, compared in constant time. The server only binds to loopback.
- **Handshake:** the server prints one JSON line (`ServerReadySchema`) on stdout once it listens on an OS-assigned port.

## Packages

Dependencies only point downward:

```
contracts ← rpc ← server
contracts ← core ← server
contracts ← rpc ← desktop
```

- **contracts** defines each method once with `defineMethod({ name, params, result })` (zod). Both sides validate against the same schema: the router validates params, the client validates results.
- **rpc** knows nothing about Kosmos. A `Transport` is any text channel, so a Unix-socket transport for a CLI can be added without touching the router or client.
- **core** is where every decision lives. The server's handlers are one-line translations into core calls.

## Storage

What Kosmos has to remember lives in one SQLite database, `<dataDir>/kosmos.db`, opened by core through Node's built-in `node:sqlite` (no native module to rebuild for Electron). `dataDir` is Electron's `userData`, so dev builds ("Kosmos Dev") never share a database with an installed Kosmos.

- **Migrations** are an append-only list of SQL in `storage/migrations.ts`; a migration's position is its version, tracked in `PRAGMA user_version`. Each one commits with its version bump or not at all, and a database from a newer Kosmos is refused rather than guessed at.
- **Only what Kosmos has to remember goes in it.** Agents are read from the machine on every check, never stored. `app_state` holds facts Kosmos records about itself, such as onboarding being done; `settings` holds what the user chose, one row per setting (`appearance.theme`) with a JSON value.
- **Settings are typed by their contract** (`SettingsSchema` in contracts, with `DEFAULT_SETTINGS`). Loading starts from the defaults and keeps each stored value that still fits, so a removed setting or a renamed option falls back alone instead of breaking the rest. An update is a patch, written in one transaction and broadcast as `settings.changed`; the renderer applies it optimistically.

## Settings

Settings are a dialog (the gear at the start of the status bar, or Ctrl+,) with one section per area, listed in `SECTIONS` in `components/settings/SettingsDialog.tsx`:

- **Appearance**: mode (system, light or dark), then colors for each of light and dark: a background and an accent, from which the whole palette is derived, plus optional surface, text and border overrides. Themes are presets that set both halves at once; changing any color makes it your own. Then interface font, corners and surfaces (textured or flat). Stored as settings.
- **Agents**: the same cards as onboarding (`components/agents/AgentShelf.tsx`), so installs, sign-ins and updates are managed there once onboarding is done. Nothing here is stored.

## Sidebar

The main view is a full-height sidebar beside the content, each column drawing its own strip of the title bar. Its toggle stays pinned to the window's top-left corner (Ctrl+B). Drag the edge to resize it: 256px by default, at least 208, and never so wide that the content gets less than 640. Dragging it nearly shut hides it, and a grip at the left edge brings it back (click, or drag it out). Double-clicking the edge resets the width. Width and open state are per-device conveniences, so they live in `localStorage`, not settings. It holds the search, the new-thread button and the thread list.

**Threads are every agent's own history**, read where each agent keeps it, so a conversation shows up whether it was started in the agent's own app, another tool or Kosmos. Nothing is copied or imported: `packages/core/src/threads/` has one reader per agent.

- **Claude Code**: `~/.claude/projects/<folder>/<session>.jsonl`. Only each file's start (directory, branch, first prompt) and end (the latest title, the user's own name winning over the generated one) are read, and what a file held is cached in Kosmos' database by size and mtime, so a rescan reads only files that changed.
- **Codex**: its own index, the `threads` table in `state_<n>.sqlite`, without subagents or archived threads.
- **OpenCode**: `session_v2` in `opencode.db`, top-level sessions that hold more than model switches.
- **Grok Build**: `sessions/<folder>/<session>/summary.json`, titled from its search index or its first typed prompt.

Other programs' databases are opened read-only with a short busy timeout. A thread is `<agent>:<session id>`, so the same session is one thread however it's reached. Each thread is placed in the git checkout holding its directory (worktrees count under their main checkout, read from `.git` without running git); home, temp, downloads and tools' hidden scratch folders are no project. The index scans at start and again when the window regains focus, at most every 10 seconds. Active threads are listed first and settled ones fold onto a shelf below. Anyone can settle a thread when its work is done, or un-settle it; the choice lives in Kosmos' `thread_settlement` table, keyed by thread id, never in the agent's store. Everything from before Kosmos first listed threads starts settled, as past work, and threads begun since start active. A settled thread comes back when its agent works on it again, from anywhere; an un-settled one stays active until settled again.

## Agents

Kosmos installs, signs in and updates the agent CLIs itself. All of it lives in `packages/core/src/agents/`, one definition file per agent: Claude Code, Codex, Gemini CLI, OpenCode and Grok Build. Grok Build absorbed the Cursor CLI when Cursor became Grok Build, so it is one agent here, not two.

- **Detect.** Resolve the CLI on the user's *login-shell* PATH: apps started from a desktop launcher get a bare session PATH without `~/.local/bin` or version managers. Each agent also names its installer's own directory (`~/.opencode/bin`, `~/.grok/bin`), so a fresh install is found before the shell profile knows about it. Then run `--version` and the agent's own auth check (`claude auth status`, `codex login status`, `grok models`, …). Gemini has none, so Kosmos reads the auth method it saved, which is what Gemini itself checks before asking to sign in.
- **Install with the vendor's native installer** (`curl … | sh`). It needs no Node and lands where the agent's own updater works. Gemini has no native installer, so it goes to npm under `~/.local`, which needs no sudo. Installers can prompt; Codex's is told `CODEX_NON_INTERACTIVE=1` so it never waits to launch itself.
- **Quirks worth knowing.** Grok Build is looked up as `grok`, not `agent`: the Cursor CLI installs an `agent` too. OpenCode 2's commands start a background server unless given `--standalone`. OpenCode 1 and 2 are separate npm packages and `opencode upgrade` stays within the installed major line.
- **Update through whoever owns the binary.** Its real path tells us: native installer, pnpm, bun, npm or Homebrew get an exact command (`claude update`, `npm install --global --prefix … --allow-scripts=…`). npm proof outranks a Homebrew keg holding it. Nix, mise and unknown installs stay manual; Kosmos won't fight the user's package manager.
- **Latest versions come from whoever will install them**, cached for an hour: the vendor's channel for native installs (Claude follows `autoUpdatesChannel`, managed settings included; Codex reads its own channel, which can lag npm), `npm outdated` / `pnpm outdated` for those globals because they honour the user's release-age rules where the registry tag doesn't, and `brew info` for Homebrew. pnpm gets the exact version it reported, since `@latest` under `minimumReleaseAge` exits 0 without moving.
- **Installs and updates run one at a time and are never cancelled.** They share npm prefixes and shell profiles, and a killed updater leaves a half-replaced agent. Sign-ins can be cancelled.
- **Jobs run in a real PTY** (`node-pty`) and stream to an xterm.js view, so progress bars, prompts and pasted sign-in codes work. Output chunks carry stream offsets so a client joining mid-job never duplicates or reorders output.
- **Readiness** (`checking → install → attention → signIn → ready`) is derived in core, so every client shows the same next step.

## Usage

The status bar shows how much of each agent's plan is spent ("Used | ✳ 12% ◎ 0% …"), and opens a roster with every window, its reset and a details card per agent. The readers live in `packages/core/src/usage/`, one per agent, each using the sign-in the agent's own CLI saved:

- **Claude Code**: `GET api.anthropic.com/api/oauth/usage` with the OAuth token from `~/.claude/.credentials.json` (the Keychain on macOS). Five-hour and weekly windows; the plan comes from the credentials (`max` plus the `max_20x` tier is shown as Ultra).
- **Codex**: `account/rateLimits/read` over `codex app-server`'s JSON-RPC, so Codex renews its own token; `chatgpt.com/backend-api/wham/usage` fills in when the CLI can't answer.
- **Grok Build**: `GET cli-chat-proxy.grok.com/v1/billing` with the key in `~/.grok/auth.json`. Its tokens live about an hour and only the CLI renews them, so an expired one waits for Grok's next run.
- **OpenCode**: only OpenCode Go has limits (`opencode.ai/zen/go/v1/usage`); without a Go key the agent has no row. Gemini CLI publishes no usage.

Kosmos never refreshes another tool's tokens. Reads are polled every 15 minutes, and only while a window has focus (the renderer reports it with `usage.watch`); focusing reads anything older than 5 minutes. Failures back off from 30 s to 15 min and honor `Retry-After`. The last good windows stay through failures for 30 minutes, or a day for ones that clear themselves (an expired token, rate limiting), minus any window that has since reset. Whether percentages count what is used or what is left is a setting.

## Design system

The renderer's look lives in `apps/desktop/src/renderer/styles/`, in four layers that only ever point downward:

- **Palette** (`palette.css`): Radix Colors scales with their light and dark variants, aliased to roles (`neutral`, `success`, `warning`, `danger`). Not `gray`: Radix has a scale by that name.
- **Theme** (`theme.css`): shadcn's semantic tokens (`--background`, `--primary`, `--muted-foreground`, `--border`, …) mapped to palette aliases, plus `--success`, `--warning` and `--idle`. Only these become Tailwind utilities, so components can't reach for a raw scale step.
- **Appearance**: the user's choices, which only repoint variables of the layers below. Colors are derived in `lib/palette.ts`: from one background and one accent it computes all twelve neutral steps in OKLCH (surface steps as offsets from the background, so they keep its hue; solids and text at fixed lightness, so they stay readable), the alpha steps, and `--hue-*` for the accent, which `--primary` and `--ring` read. They're set inline on the theme root with `.dark` or `.light`, so a preview is just an element given another palette. Font, corners and surfaces are `data-font`, `data-corners` and `data-surfaces` attributes, handled in `appearance.css`.
- **Depth** (`depth.css`): light comes from above. A raised surface is a dark outer edge, a faint inner rim, a top highlight and a drop shadow; a recessed one is shaded on top instead. Exposed as utilities: `depth-control` (neutral buttons, sinks when pressed), `depth-tinted` (colored buttons, hue from `--tint`), `depth-surface` (cards), `depth-overlay` (menus, dialogs) and `depth-well` (inputs, tracks).

Components are shadcn's (Base UI primitives) in `components/ui/`, restyled with those utilities, after Cult UI's textured buttons and cards. Agent logos are each vendor's own mark (from LobeHub's MIT icon set) in `assets/agent-logos/`, with tiles stripped so they all sit on the surface alike. The renderer applies the appearance before its first render, from a copy it keeps in `localStorage`, so a custom theme doesn't flash the default at launch; the server's copy then takes over. It tells the main process the scheme and the window's colors over IPC; the main process repaints the window background and buttons and sets `nativeTheme.themeSource` to the scheme, so under "system" the page's `prefers-color-scheme` follows the OS and the palette switches with it. Interface fonts (Outfit by default, Inter, Geist) and Geist Mono for code are bundled through Fontsource, so the app needs no network to render.

The page draws the title bar (`components/window/TitleBar.tsx`); the OS keeps its window buttons through Electron's Window Controls Overlay, so snapping, double-click to maximize and the user's button layout still work. The main process paints those buttons and the window background in the current theme's colors. Windows and Linux have no menu bar; macOS keeps its menu, which is where copy, paste and quit live.

## Toolchain

- **One runtime: Node.** Electron is Node, the server runs on Node, and native modules we'll need (`node-pty`) target Node's ABI, so nothing else touches the code.
- **pnpm workspaces**. `minimumReleaseAge` in `pnpm-workspace.yaml` skips releases younger than three days.
- **No build step on Node.** Node's type stripping runs `.ts` directly, which is why the base tsconfig sets `erasableSyntaxOnly` and imports carry `.ts` extensions. Packages export their source; only the desktop app bundles.
- **electron-vite** builds main, preload and renderer, and serves the renderer with hot reload in dev. The server is a second main-process entry, so it ships inside the app as `out/main/server.js` and runs on Electron's Node with `ELECTRON_RUN_AS_NODE`.
- **TypeScript 7** in strict mode, plus `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes`. **Vitest** for tests, **oxlint** for linting.

## Next

What we expect to build as the ADE takes shape:

- **Orchestration as commands → events**: a pure decider in core, a single transactional sink on SQLite (`node:sqlite`), and side effects run after commit.
- **Sessions on top of the installed agents**: one interface (`openSession`, `startTurn`, `interruptTurn`, …) with capabilities declared by each adapter, so orchestration never branches on provider names.
- **Terminals in a daemon**: PTYs in a separate long-lived process so they survive restarts.
- **Worktrees as first-class workspaces**, without assuming every workspace is a git repository.
- **Server → client events** in the RPC layer for streaming agent output.
