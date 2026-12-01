English · [Español](README.es.md)

# Ceiba Work

An open source, Jira-style project and issue tracker written in Rust. Built to be light and fast, with three ways to use it:

- **Desktop in local mode**, with no server, keeping the data in a SQLite file.
- **Server for teams**, self-hosted or in the cloud, with PostgreSQL and real-time changes.
- **Browser**, as a client of the server.

Each server hosts accounts and organizations: a person has a single account on the server and works in the organizations they belong to. For now each server has a single organization; creating more will come with epic E18.

GitHub, artificial intelligence and email are integrated as plugins.

## Status

The MVP of the server is complete (sprints S1–S6): from the browser, a team signs in, creates a project, creates issues and moves them across a board within a sprint. Next comes local mode on the desktop (S7). Stories and sprints are in [docs/user-stories.md](docs/user-stories.md); the design is in `docs/`.

## Running the server

The server stores its data in PostgreSQL and applies the migrations on startup. To try it on your machine, with the repository's development PostgreSQL:

```bash
docker compose up -d
```

```bash
CEIBA_DATABASE_URL=postgres://ceiba:ceiba@localhost:54329/postgres CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
```

The API is served at `http://127.0.0.1:8080/api/v1` (decision D27). Environment variables:

| Variable                    | What for                                                                                                           | Default          |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------ | ---------------- |
| `CEIBA_DATABASE_URL`        | PostgreSQL database (`postgres://…`). Required; never printed.                                                     | —                |
| `CEIBA_LISTEN`              | Address and port to listen on.                                                                                     | `127.0.0.1:8080` |
| `CEIBA_INSECURE_COOKIES`    | `1` removes `Secure` from the session cookie. Only for developing without HTTPS.                                   | `Secure` cookie  |
| `CEIBA_ALLOWED_ORIGINS`     | Comma-separated origins whose pages may send changes, besides the server itself.                                   | none             |
| `CEIBA_CLIENT_IP_HEADER`    | Header with the client's address added by your proxy (`X-Forwarded-For`). Only if the server is behind that proxy. | the connection's |
| `CEIBA_MAX_PASSWORD_CHECKS` | Passwords checked at the same time (D28).                                                                          | one per core     |
| `CEIBA_WEB_DIR`             | Folder of the built web interface (`apps/web/dist`), which the server serves on the same origin as the API (D31).  | the API only     |

An invalid value stops the server at startup with a message saying which variable is wrong.

To go back to the previous release after an upgrade without restoring a backup, stop every instance and, with the same `CEIBA_DATABASE_URL`, undo every migration the previous release does not know, from the newest to the oldest. Undoing a migration deletes what was written in what it added (procedure in [docs/architecture.md](docs/architecture.md#upgrading-and-rolling-back)). For example, to go back to the release before E4-2:

```bash
CEIBA_DATABASE_URL=postgres://… cargo run -p ceiba-server -- undo-migration 22
```

```bash
CEIBA_DATABASE_URL=postgres://… cargo run -p ceiba-server -- undo-migration 21
```

## Web interface

The interface is written in Leptos, in CSR mode (D31), and compiled to WASM with [`trunk`](https://trunkrs.dev):

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo install trunk --locked
```

```bash
(cd apps/web && trunk build --release)
```

Then start the server with `CEIBA_WEB_DIR=apps/web/dist` and open `http://127.0.0.1:8080`. To develop with automatic reload, `trunk serve` in `apps/web` serves the interface at `http://127.0.0.1:8081` and forwards `/api/` to the server.

The interface is available in Spanish and English (E13-5).

## Documentation

Every document is in English, with its Spanish version next to it (`*.es.md`). The Gherkin scenarios (`*.feature`) are written in Spanish.

- [CONTRIBUTING.md](CONTRIBUTING.md) — how to work on the project: branches, commits and pull requests.
- [docs/decisions.md](docs/decisions.md) — what was decided and why.
- [docs/architecture.md](docs/architecture.md) — micro-kernel, hexagonal modules and plugins.
- [docs/domain.md](docs/domain.md) — vocabulary, roles and business rules.
- [docs/data-model.md](docs/data-model.md) — entity-relationship diagrams.
- [docs/user-stories.md](docs/user-stories.md) — user stories, sprints and which ones are done.

## License

See [LICENSE](LICENSE).
