English · [Español](CLAUDE.es.md)

# Ceiba Work

An open source, Jira-style project and issue tracker written in Rust. Lightweight, with a local desktop mode, a server for teams and a web client.

## Status

The MVP of the server is complete (S1–S6); next comes local mode (S7, E13-1). Only the crates listed in the root `Cargo.toml` exist; do not assume another crate or command exists until you see it in the repo.

## Governing documents

- [docs/decisions.md](docs/decisions.md) — what was decided, why, and what is still open.
- [docs/architecture.md](docs/architecture.md) — micro-kernel, hexagonal modules, plugins, automation, persistence, decisions taken.
- [docs/domain.md](docs/domain.md) — ubiquitous language, roles, aggregates, invariants, class diagram.
- [docs/data-model.md](docs/data-model.md) — ER diagrams and the file layout of local mode.
- [docs/user-stories.md](docs/user-stories.md) — user stories with their ID and which ones are done. The source of truth is Notion (link in that file); if they differ, Notion wins. Always cite the story ID (for example `E4-3`).

If a change contradicts these documents, update the document in the same change or ask first; do not let the code and the design drift apart.

## Architecture rules

- **Dependencies point inward:** `domain` ← `application` ← adapters ← `apps`. The domain does not import `sqlx`, `axum`, `tokio` or anything that does I/O.
- **A module does not import another module's domain.** They communicate through domain events or through query ports of the application layer.
- **The kernel knows no business concepts** (issue, sprint). Only the event bus, the plugin registry, extension points and shared types.
- **Plugins use use cases, never repositories**, and go through the same permissions as a user.
- **Authorization lives in the application layer:** every use case that acts on an existing organization receives the actor and the organization, and checks the actor's role in it with `OrganizationRole::allows`; never compare bare roles (the other rules about roles are methods of `OrganizationRole` in the domain). Founding an organization (E1-1) and signing up with the code (E1-2) have no actor or organization yet, so they skip this check.
- **All persistence goes through a port** with two engines: SQLite (local mode) and PostgreSQL (server, self-hosted or in the cloud). A new feature must work on both; do not use SQL specific to one engine outside the adapter.
- **Invariants live in the domain**, in the constructors and methods of the aggregates, not in the adapters or the interface.
- **Every state change emits a domain event**; history, notifications, reports, real time and automation depend on it.
- **Weight:** before adding a dependency, weigh its impact on binary size and compile time. Budget in `docs/architecture.md`.
- **Linux build prerequisites:** to compile the workspace with Tauri 2, install `libwebkit2gtk-4.1-dev`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev` and `librsvg2-dev` (see the [official Tauri prerequisites](https://v2.tauri.app/start/prerequisites)).

## Conventions

- Code, identifiers, code comments and commit messages in English. Interface texts in Spanish by default, with English (E13-5).
- **Documentation in two languages:** every document is in English (`<name>.md`) with its Spanish version next to it (`<name>.es.md`), and each one starts with a link to the other. A change to a document updates both versions in the same change, with the same content; links inside a Spanish version point to the Spanish versions. The Gherkin scenarios (`*.feature`) stay in Spanish only.
- Use the ubiquitous-language terms of `docs/domain.md` (`Issue`, `Status`, `Membership`…); do not invent synonyms.
- UUID v7 identifiers generated in the application. Dates in UTC.
- Domain errors as each module's own types; no `unwrap` or `expect` outside tests.
- The domain and the use cases must be testable without a database, with in-memory adapters.

## Workflow (Scrum)

- Work is organized in sprints from the user stories ([docs/user-stories.md](docs/user-stories.md)). When a story is finished, mark it as done in that file and in its Spanish version.
- **Methodology: BDD** (decision D16). For each story: first the Gherkin scenarios in Spanish (`crates/modules/<module>/tests/features/<ID>-<description>.feature`, tagged with the ID), then the failing step definitions and finally the code that makes them pass. Small iterations, reviewed before moving on. A story is not finished while any of its scenarios fails.
- **Sprints:** the MVP and the split of stories per sprint are in decision D23 and in the "Sprint" column of `docs/user-stories.md`. Each sprint lasts a week; if it finishes early, the next one starts.
- Branches: `main` is what is released, `develop` integrates the sprint. One branch per story or technical task, always from `develop` and back to `develop` through a pull request: `feature/E4-1-crear-tareas`, `fix/...`, `docs/...`, `chore/...`. Details in [CONTRIBUTING.md](CONTRIBUTING.md).
- Small commits with the story ID: `feat(issues): create issue aggregate (E4-1)`.
- Do not commit or push unless asked.

## Commands

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Only the BDD scenarios of one module:

```bash
cargo test -p ceiba-identity --test bdd
```

The PostgreSQL adapter tests need a server; without the variable they are skipped with a warning:

```bash
docker compose up -d
export CEIBA_TEST_POSTGRES_URL=postgres://ceiba:ceiba@localhost:54329/postgres
cargo test -p ceiba-storage-sql
```

The tests of the connection over TLS (D60) also need the PostgreSQL with TLS of the repository:

```bash
sh crates/adapters/storage-sql/tests/postgres-tls-certs.sh
docker compose --profile tls up -d --wait
export CEIBA_TEST_POSTGRES_TLS_URL=postgres://ceiba:ceiba@localhost:54330/postgres
cargo test -p ceiba-storage-sql --test postgres_tls
```
