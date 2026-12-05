# Architecture

Kosmos is an ADE: it runs coding agents, their terminals and worktrees, and gives you an editor around them. This document records the decisions behind the layout, not a feature list.

## Processes

```
┌──────────────── Electron ────────────────┐
│ main      finds or starts the server     │
│ preload   window.kosmos (connection only)│
│ renderer  React UI ──────────┐           │
└──────────────────────────────┼───────────┘
                               │ WebSocket RPC (token)
┌──────────────── server (Node) ───────────┐
│ transport → handlers → core              │
└──────────────────────────────────────────┘
```

- **The server owns all state** and outlives the window. It runs detached, with no pipes back to the app that started it, so closing the window never stops an agent: a turn runs on, and the next window attaches to the same server and finds it still at work. `core/src/server-lifetime.ts` decides when it goes: 20 seconds after the last window disconnects, unless a turn is running or a compaction is due. Running it as its own process also keeps the UI responsive, lets the same server serve a CLI or a remote client later, and keeps Electron out of core.
- **The renderer talks to the server directly** over WebSocket, not through Electron IPC. Electron IPC is reserved for native shell features. The preload exposes one call: where the server is.
- **Finding it:** once it listens on an OS-assigned port, the server writes `<dataDir>/server.json` (`ServerRuntimeSchema`: pid, port, token, build), private to the user, and removes it on the way out. The desktop app (`main/server-process.ts`) reads it and connects if a server answers there with that token; otherwise it starts one and waits for the record. One server per data directory: a second stands down for the one recorded. A server from another build (the bundle's size and mtime, so an update or a rebuild both count) is stopped and replaced, since it may speak another protocol; whatever it was running is marked as cut.
- **Auth:** the server rejects any upgrade without its token, compared in constant time. The desktop app generates a random one per server it starts and passes it in the environment, and that server only binds to loopback. Its output goes to `<dataDir>/server.log`.
- **A standing server** is the same server run on its own, for a machine that stays on while devices come and go: `KOSMOS_SERVER_STANDING=1 node apps/server/src/main.ts`. It never leaves when unattended, listens on a fixed port (7717, or `KOSMOS_SERVER_PORT`) and on `KOSMOS_SERVER_HOST` (loopback unless set, `0.0.0.0` for the network), and keeps one token across restarts in `<dataDir>/server-token`, private to the user (`server/src/access-token.ts`), unless `KOSMOS_SERVER_TOKEN` gives it one. With `KOSMOS_SERVER_TLS_CERT` and `KOSMOS_SERVER_TLS_KEY` it serves `wss`; without them on a network address it warns, since the token and every conversation would cross in the clear, which is only acceptable inside a VPN or an SSH tunnel. Its data directory is `~/.local/share/kosmos` (or `KOSMOS_DATA_DIR`), not the desktop app's.
- **A window on another machine** names the server in Settings → Server (an address and the token), which the main process checks before keeping it in `<userData>/remote-server.json`, private to the user, and reloading every window onto it (`main/server-choice.ts`). A bare `host` or `host:port` is tried as `wss` and then `ws`, on port 7717 unless one is given (`main/server-address.ts`). `KOSMOS_SERVER_URL` and `KOSMOS_SERVER_TOKEN` name one for a single run instead. For a remote server the app starts, stops and replaces nothing, and the preload reports the connection as `remote`.
- **A remote client can't use its own disk**, so it asks the server: opening a workspace opens a browser of the server's folders (`folders.list`, `components/workspace/FolderBrowserDialog.tsx`) in place of the OS dialog, and every attached file goes up as bytes (`attachments.save`) instead of as a path.
- **The connection is expected to drop.** The renderer's one client sits on `rpc/src/reconnecting-transport.ts`, which opens a new connection whenever the last is lost, retrying from a quarter second up to every five; calls in flight fail at once and calls made meanwhile wait. A remote server is also asked every 20 seconds whether it is still there, since a connection lost to sleep or a change of network doesn't close by itself. Each time the server is reached again, every store reads its state anew (`onServerReturn` in `lib/server.ts`): the events sent meanwhile never arrived, and it may be a server that restarted. The status bar names the remote server and says when it is reconnecting; a remote server that has never answered gets a screen of its own with the way back to this computer.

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

## Workspaces

Everything is a tab. A **workspace** is a folder and how its tabs were left: the title bar holds one square tab per workspace, centered, named in a tooltip (drag to reorder, × or middle-click to close; the folder and its threads stay). By default a workspace's icon is a monogram of its folder's name (`project-cube` → PC, `kosmos` → KS) on one of eight identity hues picked from its path, so it looks the same on every client; custom icons will take its place in `workspace/WorkspaceIcon.tsx`, and switching brings back that workspace's panes exactly as they were. A workspace's area splits into **panes**, a binary tree of splits (`row` side by side, `column` stacked) with a ratio each, and every pane holds a row of **tabs**. A tab is a kind and what it shows: a thread, or a new thread that becomes the thread's tab once its first message starts one. A tab carries its agent's logo; a new thread's shows the agent it will start with. A pane's strip has only its tabs and a + for a new thread: panes are split by dragging tabs, not with buttons. Terminals and other tools join `TabSchema` as they arrive.

- **The server keeps the layout.** Workspaces live in the `workspaces` table (path, name, position, the layout as JSON) and the one in view in `app_state`, so a layout outlives restarts and follows you to any window or client of that server. A stored layout that no longer fits `LayoutSchema` starts fresh rather than failing the rest. Projects from before workspaces became workspaces in a migration.
- **One definition of every change.** `applyLayoutEdit` and `applyWorkspacesChange` in contracts are pure, used by core to commit a change and by the renderer to show it before the server answers. Ids for anything new travel with the edit, so both sides build the same tree, and every change leaves the same result applied once or twice: the renderer keeps its unanswered changes (`stores/workspaces-store.ts`) and lays them over each snapshot the server sends, so nothing flickers back while one is in flight. Only opening a folder waits for the server, which has to check the disk.
- **Panes.** Drag a tab along a strip to reorder it, onto another pane's middle to move it there, or onto any pane's edge to split that pane with it; a pane left without tabs goes, unless it's the last. Drag a divider to resize (each side keeps at least 240px; double-click evens them), committed on release. The pane with focus marks its tab in view, and only its composer takes typing that lands nowhere else (`workspace/pane-focus.ts`).
- **Shortcuts.** Ctrl+T or Ctrl+N opens a new thread, Ctrl+P resumes one, Ctrl+W closes the tab, Ctrl+\ splits the pane to the right with a new thread, Ctrl+O opens a folder.
- **Resuming a thread.** Nothing from the agents' histories opens by itself. The picker (Ctrl+P, or "Resume a thread" at the end of a new thread's folder row, under its composer) lists the threads run in the workspace's folder, or everywhere (Tab flips it), active ones first, and opens the one picked in that pane. A thread already open in the workspace is switched to instead of opened twice, and a blank new-thread tab in view gives its place to the thread. With no workspace open, the window offers the folders the agents worked in lately.

**Threads are every agent's own history**, read where each agent keeps it, so a conversation shows up whether it was started in the agent's own app, another tool or Kosmos. Nothing is copied or imported: `packages/core/src/threads/` has one reader per agent.

- **Claude Code**: `~/.claude/projects/<folder>/<session>.jsonl`. Only each file's start (directory, branch, first prompt) and end (the latest title, the user's own name winning over the generated one) are read, and what a file held is cached in Kosmos' database by size and mtime, so a rescan reads only files that changed.
- **Codex**: its own index, the `threads` table in `state_<n>.sqlite`, without subagents or archived threads.
- **OpenCode**: `session_v2` in `opencode.db`, top-level sessions that hold more than model switches.
- **Grok Build**: `sessions/<folder>/<session>/summary.json`, titled from its search index or its first typed prompt.

Other programs' databases are opened read-only with a short busy timeout. A thread is `<agent>:<session id>`, so the same session is one thread however it's reached. Each thread is placed in the git checkout holding its directory (worktrees count under their main checkout, read from `.git` without running git); home, temp, downloads and tools' hidden scratch folders are no project. The index scans at start and again when the window regains focus, at most every 10 seconds. The picker lists active threads first and settled ones after them. A thread can be settled when its work is done, or un-settled (`threads.settle`; the window has no control for it since the sidebar went); the choice lives in Kosmos' `thread_settlement` table, keyed by thread id, never in the agent's store. Everything from before Kosmos first listed threads starts settled, as past work, and threads begun since start active. A settled thread comes back when its agent works on it again, from anywhere; an un-settled one stays active until settled again.

## Chat

A thread is a conversation with one agent in one folder. `packages/core/src/chat/` runs them, and nothing in it above the adapters knows which agent it is driving.

- **One interface, three transports.** An `AgentAdapter` (`chat/agent-session.ts`) lists what the agent offers, reads a thread's history, and opens sessions. Claude Code runs through Anthropic's Agent SDK on the installed CLI (`chat/claude/`); Codex through `codex app-server`'s JSON-RPC (`chat/codex/`); Gemini CLI, OpenCode and Grok Build over the Agent Client Protocol (`chat/acp/`, one small flavor file each). `chat/adapter-catalog.ts` is the only place that names them.
- **A session writes to a sink.** Items (`user`, `assistant`, `reasoning`, `tool`, `plan`, `notice`, `compaction`), streamed text, how full the context is and until when it stays cached, and questions for the user (`ask` resolves with the answer, or null once withdrawn). Every agent's tools are mapped to the same kinds (command, read, edit, search, fetch, agent, mcp), so the conversation reads the same whoever ran it.
- **The ledger numbers every change** (`chat/chat-ledger.ts`). A client takes a snapshot with `chat.open` and applies `chat.changed` events above its revision; `applyChatChange` in contracts is the one definition of what a change means, used by both sides. Streamed text lands in the item at once but goes out in 40 ms batches.
- **The service owns the turn** (`chat/chat-service.ts`): it adds the user's message, runs the session, settles whatever the turn left mid-flight, and sends the next queued message. A message sent while a turn runs either steers it or queues behind it, as the sender says (`chat.send`'s `followUp`; the user's usual one is the `chat.followUp` setting, steer by default). A steer waits in `state.steering` until the agent reads it, then joins the conversation at that point as a user item marked `steer`: sessions that can take a message mid-turn implement `steer` (Claude Code folds it in between steps and echoes its uuid; Codex takes `turn/steer` and announces it), and for the rest the service stops the turn and starts the next with the steers, the run unbroken. A steer the turn ends without reading starts the next turn; if the user stopped the turn or it failed, it goes to the front of the queue instead. Stopping a turn, or a turn failing, holds the queue until the user resumes it, sends another message, or sends a queued one now (into the running turn as a steer, or as a turn of its own when idle). Sessions close after 15 idle minutes and resume from the agent's own history on the next message.
- **Slash commands** are the agent's own. `chat/command-catalog.ts` keeps what each agent offers in each folder: asked without a session where the agent can be (Claude Code starts and closes one unprompted; Codex has the one command Kosmos runs for it), and replaced by a running session's own list (`sink.commands`, `chat.commandsChanged`), which is the only source for ACP agents. A message that opens with a command is a turn of its own: sent mid-turn it queues, never steers.
- **Compaction is a turn with no prompt.** A bare `/compact` begins a `compaction` item instead of a user message and calls the session's `compact` (Claude Code's own command, Codex's `thread/compact/start`, an ACP agent's `/compact` where it lists one). `chat/compaction-log.ts` keeps one running at a time: the session reports where it stands (`sink.compaction`), the agent's own mid-turn compactions begin one by themselves, and the turn's end closes whatever the agent left unsaid. While it runs nothing steers; a queued message sent now stops it and goes instead. A long thread left idle costs its whole context again once the agent's cache expires, so by the `chat.idleCompaction` setting the composer offers to compact it first on return (`chat.send`'s `compactFirst`), or the service compacts it by itself two minutes before the cache runs out.
- **Threads stay the agent's.** A new thread's id is still `<agent>:<session id>`; it is listed at once and the next scan finds it in the agent's store. Opening an old thread reads its history through the same adapter (Claude's SDK, Codex's `thread/read`, ACP's `session/load` replay), so nothing is copied into Kosmos. Claude's SDK starts after a session's last compaction, so what came before is read from the transcript itself (`chat/claude/claude-compacted-history.ts`).
- **What a stopped server leaves** is in the `turn_journal` table (`chat/turn-journal.ts`): which threads have a turn running and which messages wait behind them. A server that starts and finds a turn still marked running knows it was cut, by a crash, a reboot or a replaced build, and the thread opens with "Interrupted when Kosmos stopped" and its queue held for the user to resume. An agent's history never says this itself. A killed server also leaves its agent processes going with nobody to answer them; the next one stops them (`host/leftover-processes.ts`, by the dead server's process session, Linux only).
- **Threads other apps are running** can be watched, not driven. `threads/thread-watch.ts` asks each agent's store every two seconds which threads have a turn running outside this process: Claude Code keeps a record per live process (`sessions/<pid>.json`, matched to the process by pid and start time), and for Codex it is a rollout whose last turn was begun and never ended and which a Codex process still holds open. Processes Kosmos started are left out by ancestry. Such a thread is listed as running (`ThreadSummary.running`), and once opened its history is read again whenever it grows, the service sending only the items that differ (`state.elsewhere`). Its unfinished end is left running rather than settled, and sending is refused until the other app's turn ends, since two programs resuming one session would write over each other. When it ends, the history is read a last time and the thread is Kosmos's to use again. Updates arrive as the agent writes its history, so a message at a time, not a token at a time.
- **Access is four steps for every agent**: supervised, accept edits, auto, full. Each adapter maps them onto its own permission settings (Claude's permission modes; Codex's approval policy, reviewer and sandbox; ACP modes plus Kosmos answering permission requests by policy) and lists only the ones it can honor.
- **Model, effort and access travel with each message**, so a change applies to the next turn. The last choice per agent is a setting (`chat.*`), which is what a new thread starts with.
- **Attachments are paths.** A picked or dropped file is used where it is (the preload resolves its path); pasted bytes are kept under `<dataDir>/attachments`. Images go to the model as images, and every attachment is also named with its path in the prompt so the agent can open it.

A new thread starts in its workspace's folder. A thread belongs to the innermost workspace folder holding its directory, else to its git checkout as before. **Branches** are read and switched with the git CLI (`core/src/git/`); worktrees aren't managed yet.

The renderer's chat is in `components/chat/` and `components/composer/`, after shadcn's AI Elements (conversation, message, reasoning, tool, prompt input) but built on our Base UI primitives and tokens: markdown streams through Streamdown, the view sticks to the bottom with `use-stick-to-bottom`, and folded rows stay findable with `hidden="until-found"`.

How the conversation behaves follows T3 Code, and the rules are pure functions in `components/chat/timeline.ts`:

- **Turns.** Items are cut into turns at each prompt, and at each compaction that was asked for, which is a turn of one line. A run of thinking and tool calls is one work group: alone it is its own row, together it is one sentence ("Ran 3 commands and read 2 files") that opens to the list.
- **A finished turn folds** behind "Worked for 1m 2s" under its prompt, leaving the final answer and thread notices. A failed turn never folds; a stopped one says so and stays open until the next turn begins.
- **The running turn** is headed by "Working for 12s"; its newest work group shows only what is happening now, and "Thinking" ends it while nothing is being written or run.
- **Scrolling.** A turn that begins while the thread is open gets the height of the view, so following the end puts its prompt at the top. Scroll position and what was opened are remembered per thread (`stores/timeline-view-store.ts`).
- **The composer's one button** is decided by `composer/primary-action.ts`: stop a running turn, steer it or queue behind it when something is typed (Ctrl held flips which), resume a held queue, or answer an agent's question (the question docks above and what is typed is the free answer). Approvals are asked inline, at the end of the conversation.
- **The slash menu** (`composer/SlashMenu.tsx`, ranked by `composer/slash-commands.ts`) comes up while a command is typed at the very start of a message: Up and Down move, Tab or Enter completes, Escape closes it until the command is typed away.
- **Drafts** persist per thread, and per new-thread tab until it's closed, in `localStorage`; Up and Down step through the thread's earlier prompts.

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

The renderer's look lives in `apps/desktop/src/renderer/styles/`, in layers that only ever point downward:

- **Palette** (`palette.css`): Radix Colors scales with their light and dark variants, aliased to roles (`neutral`, `success`, `warning`, `danger`). Not `gray`: Radix has a scale by that name.
- **Theme** (`theme.css`): shadcn's semantic tokens (`--background`, `--primary`, `--muted-foreground`, `--border`, …) mapped to palette aliases, plus `--success`, `--warning` and `--idle`. Only these become Tailwind utilities, so components can't reach for a raw scale step.
- **Appearance**: the user's choices, which only repoint variables of the layers below. Colors are derived in `lib/palette.ts`: from one background and one accent it computes all twelve neutral steps in OKLCH (surface steps as offsets from the background, so they keep its hue; solids and text at fixed lightness, so they stay readable), the alpha steps, and `--hue-*` for the accent, which `--primary` and `--ring` read. They're set inline on the theme root with `.dark` or `.light`, so a preview is just an element given another palette. Font, corners and surfaces are `data-font`, `data-corners` and `data-surfaces` attributes, handled in `appearance.css`.
- **Identity** (`identity.css`): eight hues (`identity-1` … `identity-8`) that tell things apart at a glance, each a wash and an ink from its Radix scale; workspace monograms use them.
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
- **Terminals in a daemon**: PTYs in a separate long-lived process so they survive restarts.
- **Worktrees as first-class workspaces**, without assuming every workspace is a git repository.
- **Watching more agents' threads**: OpenCode and Grok Build say nothing yet of turns running outside Kosmos.
- **More clients for a standing server**: a browser build of the renderer (it needs the bridge's few calls answered without Electron), and installing the server as a service.
