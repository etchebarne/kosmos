<div align="center">
  <img width="1200" height="630" alt="Kosmos" src="https://github.com/user-attachments/assets/424b1052-850b-4aff-abca-63ad3c2cedd3" />
  <br>
  <br>
  <p>An agentic development environment where every view is a tab you can place anywhere.</p>
</div>

> This is the experimental `experimental/ade` branch: a from-scratch TypeScript rewrite. The shipping editor lives on `main`.

## Layout

| Path | Owns |
| --- | --- |
| `packages/contracts` | Wire contracts: zod schemas for every RPC method and process handshake. |
| `packages/rpc` | Transport-agnostic RPC: router (server side), typed client, WebSocket transport. |
| `packages/core` | All application logic and state transitions. No transport, no Electron. |
| `apps/server` | The long-lived Node process that owns state. Serves core over authenticated WebSocket RPC. |
| `apps/desktop` | Electron shell: spawns the server, hosts the React renderer, exposes native features through a tiny preload bridge. |

See [docs/architecture.md](docs/architecture.md) for the reasoning.

## Development

Requires Node 22.18+ and pnpm 10.

```sh
pnpm install
pnpm dev                          # desktop app with a hot-reloading renderer
pnpm check                        # typecheck + lint + tests
pnpm --filter @kosmos/server dev  # server alone, straight from TypeScript source
```

The standalone server needs `KOSMOS_SERVER_TOKEN` set; the desktop app sets it for you.

## License

[MIT](LICENSE)
