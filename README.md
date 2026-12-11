<div align="center">
  <img width="1200" height="630" alt="Kosmos" src="https://github.com/user-attachments/assets/424b1052-850b-4aff-abca-63ad3c2cedd3" />
  <br>
  <br>
  <p>An agentic development environment where every view is a tab you can place anywhere.</p>
</div>

> This is the experimental `experimental/ade-rune` branch: `experimental/ade` with its desktop client rebuilt natively in Rust on [Rune](https://github.com/anomalyco/rune). The shipping editor lives on `main`.

## Layout

| Path | Owns |
| --- | --- |
| `packages/contracts` | Wire contracts: zod schemas for every RPC method and process handshake. |
| `packages/rpc` | Transport-agnostic RPC: router (server side), typed client, WebSocket transport. |
| `packages/core` | All application logic and state transitions. No transport, no Electron. |
| `apps/server` | The long-lived Node process that owns state. Serves core over authenticated WebSocket RPC. |
| `crates/contracts` | The wire contracts mirrored in Rust (serde), with the same pure reducers; kept in step with zod by fixtures. |
| `crates/rpc` | The client's end of the RPC: WebSocket transport that reconnects, typed calls and events. |
| `crates/server-link` | Finds the server for a data directory or starts it, and remembers a remote one. |
| `crates/app` | The client's state and its stores, with no views: what the window knows and how it talks to the server. |
| `crates/design` | The design system: theme, depth, icons, fonts and wrappers over rune-kit's components. |
| `crates/*-ui` | One crate per feature: workspace, chat, composer, agents, settings, usage. |
| `apps/desktop` | The Rune window (`kosmos`): puts the feature crates together, starts the server and routes window events. |

See [docs/architecture.md](docs/architecture.md) for the reasoning.

## Development

Requires Node 22.18+, pnpm 10 and rustup (the Rust toolchain is pinned in `rust-toolchain.toml`).

```sh
pnpm install
pnpm dev                          # the desktop app (cargo run), which starts the server from source
pnpm check                        # typecheck, oxlint + clippy, Vitest + cargo tests
pnpm --filter @kosmos/server dev  # server alone, straight from TypeScript source
```

The standalone server needs `KOSMOS_SERVER_TOKEN` set; the desktop app sets it for you.

## License

[MIT](LICENSE)
