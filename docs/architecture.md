English · [Español](architecture.es.md)

# Ceiba Work architecture

Ceiba Work is an open source, Jira-style project and issue manager written in Rust. This document sets the architecture before any code is written. The domain is in [domain.md](domain.md) and the data model in [data-model.md](data-model.md).

## Goals that drive the design

1. **Lightweight and fast.** Small binaries, low memory use, instant startup.
2. **Three ways to use it with the same core:** desktop in local mode (no server), desktop connected to a server, and browser connected to a server.
3. **Extensible without touching the core:** GitHub, AI and email are plugins; the business will add more.
4. **Similar to Jira** in behavior, with rules the project admin can adjust.

## Overview

```mermaid
flowchart TB
  subgraph apps[Applications]
    desktop[Desktop]
    web[Web WASM]
    server[HTTP and WebSocket server]
  end
  subgraph core[Core: hexagonal modules]
    identity
    projects
    issues
    workflow
    planning
    search
    insights
    automation
  end
  kernel[Micro-kernel: event bus, plugin registry, extension points]
  subgraph plugins[Plugins]
    notifications[Notifications]
    github[GitHub]
    ai[AI]
    email[Email]
  end
  subgraph adapters[Outbound adapters]
    sqlite[SQLite: local mode]
    pg[PostgreSQL: server]
  end
  desktop --> core
  server --> core
  web -->|HTTP and WebSocket| server
  core --> kernel
  kernel --> plugins
  adapters -.->|implement ports| core
```

Two ideas are combined:

- **Micro-kernel at the large scale.** The kernel is minimal: it does not know what an issue is. It only provides the event bus, plugin registration and lifecycle, the extension points and shared types (identifiers, clock, the actor performing an action, errors).
- **Hexagonal inside each module.** Each core module is a bounded context with its pure domain, its use cases and its ports. The adapters live outside.

## Dependency rule

```
domain  <-  application (use cases + ports)  <-  adapters  <-  apps
```

- `domain` depends on nothing external: not `sqlx`, not `axum`, not `tokio`, not `serde_json` for logic. Only types from the shared kernel.
- `application` defines the inbound ports (use cases) and the outbound ports (repositories, clock, event publisher).
- A module never imports another module's domain. They communicate through **domain events** or through **query ports** that the other module exposes in its application layer. The asking module declares its own port with what it needs, and the composition root implements it with the other module's query use case. For example, `projects` asks whether someone can create projects in an organization through its `OrganizationAccess` port, which is implemented with `CheckOrganizationPermission` from `identity` (D24). Likewise, modules that work inside a project will ask what someone can do in it with `CheckProjectPermission` from `projects` (D26). When a module needs data from another to enforce an invariant atomically, it does not read it from the other's database: it keeps its own copy, refreshed by the other's events and versioned so that a late notice does not overwrite a newer one, and checks it in its own save. Whatever it grants based on that data also stores the "generation" in which it was granted, so it stops being valid when the other module changes it even if the cleanup has not arrived yet. This is how `projects` does it with `OrganizationStanding` and the admission of each membership (D25).
- `ceiba-wiring` (`crates/wiring`) is the shared composition root for storage-generic ports, event delivery and the password hasher. Only `apps/*` may depend on it; it may depend on modules, `ceiba-integration` and adapters, but modules and adapters never depend on the composition root.
- Plugins only see the kernel's public API and the use cases; never the repositories.

## Workspace structure (planned)

```
crates/
  kernel/                 event bus, plugin registry, extension points, shared types
  modules/
    identity/             accounts, organizations, sessions, team code, personal tokens
    projects/             projects, memberships, roles, templates, project rules
    issues/               issues, comments, time, attachments, watchers, history, bulk changes
    workflow/             statuses, board columns, limits
    planning/             sprints, backlog, versions, roadmap
    plugins/              what the organization uses Ceiba for and the plugins it chose (D71)
    search/               query language, saved filters, CSV (D87)
    insights/             activity and reports
    automation/           trigger-condition-action rules
  integration/            bridges between modules: query ports and event reactions (D30)
  wiring/                 shared composition root, used only by apps/*: generic ports and event delivery (D63)
  adapters/
    storage-sql/          SQLite (local mode) and PostgreSQL (server), same logical schema
    security/             password hashing with Argon2id and system randomness
    http/                 REST API + WebSocket
    github-api/           GitHub GraphQL API client (D74)
    ai-providers/         clients of the APIs of the AI providers, for the AI plugin (D76, D81)
    plugin-programs/      the desktop's downloaded plugins: download, signature and conversation (D93)
    smtp/                 SMTP client for the emails (D75)
  plugins/
    notifications/  mcp/  github/  ai/  email/
  ui/                     shared interface (WASM)
apps/
  server/                 server binary
  desktop/                desktop app
  plugins/                the plugins the desktop downloads, one program each (D93)
  web/                    web packaging
```

Each crate in `modules/` has `domain/` and `application/` (with `ports/`). The workspace is created incrementally: a crate appears when the first story that uses it needs it. Each module's acceptance scenarios live in its `tests/features/` folder (decision D16).

## Micro-kernel and plugins

### Contract

A plugin implements a single, **serializable** contract (everything that crosses the boundary is a DTO, never internal types):

```rust
pub trait Plugin {
    fn manifest(&self) -> PluginManifest;      // id, version, permissions it requests, points it uses
    fn install(&self, ctx: &InstallContext) -> Result<()>;   // creates its storage
    fn uninstall(&self, ctx: &InstallContext) -> Result<()>; // purges its data
    fn register(&self, registry: &mut ExtensionRegistry);    // hooks into the extension points
}
```

### Extension points

| Point                         | What for                               | Who uses it                     |
| ----------------------------- | -------------------------------------- | ------------------------------- |
| Event subscriber              | react to domain events                 | all                             |
| Notification channel          | deliver notices through another medium | email                           |
| Automation trigger and action | extend the rule engine                 | GitHub                          |
| Issue panel                   | show external data on the issue        | GitHub (branches, commits, PRs) |
| HTTP route                    | receive webhooks                       | GitHub                          |
| Scheduled job                 | periodic synchronization               | GitHub                          |
| AI provider                   | generate text and answer in the chat   | AI                              |
| Own storage                   | plugin data, isolated by namespace     | all                             |

Plugins act through the same use cases as the interface, with their own **actor**, so they go through the same permissions (E3-3).

### Installation

- **Phase 1 (now):** first-party plugins are crates compiled into the binary. "Installing" means enabling them and running `install`; "uninstalling" means `uninstall` (data purge) and disabling them. They are installed per server (by the server operator, or by the user in local mode) and enabled per project (by the project admin). Today the organization chooses the plugins it wants, in the first launch or in the page «Plugins» (E11-4, D71), among those the server carries (`CEIBA_PLUGINS`, E11-1), and can erase what one it turned off had stored (E11-2, D79); the admin of each project turns off there those it does not need (E11-3, D80); the first one, notifications, lives in `crates/plugins/notifications` and asks everything through its `Core` port, which `ceiba-integration` answers with use cases (D72). The second, `crates/plugins/mcp`, connects an AI assistant over MCP and is built the same way; it has no data or events of its own (D73). The third, `crates/plugins/github`, asks GitHub every few minutes and keeps its own copy of what names each issue (D74). The fourth, `crates/plugins/email`, sends by SMTP what was not read in the bell, which `notifications` offers to any channel (D75). The fifth, `crates/plugins/ai`, asks a model about a project as the person sees it, and can change nothing (D76). The registry, the common `Plugin` contract and `install` wait until two plugins repeat something.
- **Phase 2 (future):** dynamic loading of third-party plugins as WASM components, with the same contract. That is why the contract is serializable from day one. Before that, in the desktop, the first-party plugins that talk to the outside (GitHub and AI) are separate programs, signed by Ceiba, which are downloaded when they are chosen and removed when they no longer are (D91, D93). They only replace the `GitHub` and `AiProvider` adapters: `ceiba-wiring` receives them through `Outside`, which on the server is everything built in.

## Automation (how it works and why it lives in the core)

Story E12-6 asks for rules such as "PR merged → move to Done". Instead of coding that rule inside the GitHub plugin, the core has a generic engine and GitHub only contributes pieces:

- A **rule** belongs to a project and has three parts: a **trigger** (which event activates it), optional **conditions** (filters on the issue or the event) and one or more **actions**.
- The engine listens to the event bus. When an event arrives that matches the trigger of an active rule, it evaluates the conditions and runs the actions by calling ordinary core use cases.
- The core ships its own triggers (issue created, status changed, sprint closed) and its own actions (change status, assign, comment, label).
- A plugin registers new triggers and actions through the extension point. GitHub registers "PR merged", "PR opened", "branch created".

Example: `when github.pr_merged` · `if the issue is in an "in progress" status` · `then change to the default done status`.

Advantages: the same engine serves any future plugin, rules are seen and edited in a single place, and uninstalling GitHub only disables the rules that depend on its triggers. Safeguards: actions run with an "automation" actor subject to permissions, and an event caused by a rule carries its origin to break loops.

Smart commits (E12-5) are not rules: the GitHub plugin interprets them and calls the use cases on behalf of the linked account (E12-8).

## Usage modes and persistence

| Mode               | Where the core runs                         | Persistence  | Accounts                                         |
| ------------------ | ------------------------------------------- | ------------ | ------------------------------------------------ |
| Local desktop      | inside the app                              | SQLite       | one local user, Owner of their only organization |
| Self-hosted server | `server` binary                             | PostgreSQL   | accounts and organizations                       |
| Cloud server       | `server` binary                             | PostgreSQL   | accounts and organizations                       |
| Web                | on the server; the browser is only a client | the server's | accounts and organizations                       |

The same core runs in all of them; only the adapter implementing the repository ports changes. For now there are only two engines: SQLite for local mode and PostgreSQL for the server, whether self-hosted or in the cloud. Other engines would be added as new adapters without touching the core.

Both engines share the same logical schema ([data-model.md](data-model.md)), with separate migrations per dialect. The adapter avoids features specific to a single engine; where that is not possible (JSON types, text search), the difference is contained in the adapter.

### Data integrity and security

Common to both engines:

- **Transactions:** each use case is committed in full or not applied; change events are stored in the same transaction as the change.
- **Constraints in the database:** foreign keys, uniqueness (`username`, project key, issue number per project) and allowed values, in addition to the domain invariants.
- **Versioned migrations** applied at startup; the app does not open a database with a newer schema than the one it knows.
- **Always parameterized queries**, never concatenated text.
- **Append-only history:** change events are neither edited nor deleted.
- **Attached files** (D82): their contents are in the database, under a generated identifier, and the name the user gave is only shown. What a file is, its content says; only the images that run nothing are shown, the rest is downloaded, and no answer lets the browser run anything of a file.
- **Content-Security-Policy** on the web interface: only its own origin's scripts and styles, and the API's for connections (D61).

Specific to local mode (SQLite):

- Foreign keys enabled and WAL mode, which survives power cuts without leaving the database half-written.
- A single database file per workspace, with permissions for the system user only.
- Daily backups, one before each upgrade, and the ones saved and restored from the menu, made with `VACUUM INTO`, not by copying the file while it is open (D70).
- Plugin tokens encrypted in the database with the key of `ceiba.key`, a file next to it that only its user can read and that no copy includes (D74).

Specific to the server (PostgreSQL):

- Connection with a least-privilege user and TLS when the database is on another machine (D60).
- Plugin secrets encrypted at rest with a key that lives outside the database: `CEIBA_SECRET_KEY` (D74).
- The key of the AI provider is sealed with `CEIBA_SECRET_KEY`, like the tokens of GitHub, and the model gets no tools: it cannot change anything (D76).
- Mail server over TLS, with its password only in `CEIBA_SMTP_URL`, never in the logs (D75).
- Automatic daily backups (`CEIBA_BACKUP_DIR`) and manual backup (`ceiba-server backup`) of the database, made by the server itself and restored with `ceiba-server restore` (E13-4, D68). The attached files are in the database (D82), so they go in both.

### Upgrading and rolling back

Migrations are applied at startup and the app does not open a database with a newer schema than the one it knows, so **starting the previous binary does not undo an upgrade**. That is why, when upgrading a server:

1. A backup of the database, attached files included, is taken right before with `ceiba-server backup`, and it is checked that it can be restored, into another empty database, with `ceiba-server restore`.
2. All instances of the previous version are stopped before starting the new one; two versions never run against the same database.
3. The new version is started, it migrates, and it is checked that it serves requests.

If the new version fails after migrating, there are two ways out before restoring the backup:

- **Fix forward:** fix it and release another version on the same database. Nothing is lost.
- **Undo the migrations:** with all instances stopped, `ceiba-server undo-migration <number>` undoes the last applied migration. An upgrade may have applied several, and the previous version only opens the database when none it does not know remain: undo **all those after the last one it knows, one by one, from the most recent to the oldest** (for example, to go back to the version before E4-2, first `undo-migration 23`, then `undo-migration 22` and finally `undo-migration 21`). **Undoing a migration deletes what was written into what it added**, as its decision states (with `0021`, the assignee, priority, points, labels and dates of each issue; with `0023`, the deleted issues, D48); so, before undoing, save a separate copy of that data if you want to keep it. Everything else (issues, accounts, sessions, history) stays as it was.

  The command only undoes a migration that has its reverse script in `crates/adapters/storage-sql/rollbacks/<engine>/`, that is the last one applied and whose content is the one this version knows. The script and the deletion of its row from `_sqlx_migrations` run in one transaction: either it is undone entirely or nothing changes. In PostgreSQL it takes the same lock as the migration at startup, so it never overlaps with a server that is migrating, and it refuses if there is **any other client connection** open on the database: a server of any version, a console or a tool (including one from another database user whose type it cannot see). All of them must be closed first. That check only sees the connections open when it starts: nothing prevents a new one from opening during the rollback, so **all instances stay stopped until the command finishes**, and only then is the previous version started. In SQLite it refuses if the app has the file open: to undo, it takes the database out of WAL mode, which SQLite does not allow with another connection open, and when it finishes it tries to put it back in WAL. The answer is always the rollback's: if it was undone, it says so even if it could not return to WAL (the app sets it again when it opens the database); if it answers with an error, neither the applied migrations nor their data changed, although in SQLite the database may stay out of WAL until the app opens it.

Restoring the backup (`ceiba-server restore <file>` into an empty database, with the version that made it or a newer one, D68) is the last resort: if the database was damaged, if a migration has no reverse script, or if the command refuses to undo it (for example, because what was applied is not what this version knows) and there is no fix forward in time. It loses everything written after the backup was taken, including security changes. After restoring, review the open sessions, close those that should not continue, and ask for a password change from the accounts that changed it after the backup (D21). Each decision that adds a migration states in its deployment section whether it needs any special care and whether it can be undone (for example D21 with `0005_credential_version` and D45 with `0021_issue_fields`). A new migration comes with its reverse script, with a test that compares the undone schema with the previous version's on both engines, unless its decision explains why it cannot have one.

In local mode the application itself makes that backup before migrating, and without it does not migrate (D70).

### Search

JQL text (in Spanish or English) is compiled into a canonical, language-independent query tree. The domain evaluates that tree over the issues of the project, which it reads through a port (`SearchableIssues`); it is not translated to SQL, so both engines answer the same (D87). Saved filters store the tree, so a filter written in Spanish is shown in English to whoever uses the interface in English.

### Real time

The server publishes domain events over WebSocket. The client applies its changes optimistically and confirms or reverts them when the response arrives. Each issue carries a revision number: if the client sends a change against an old revision, the server merges nothing and rejects it with `changed_meanwhile`. The client rereads the issue and reconciles the form: a field the person did not touch takes the new value, one they typed in keeps what they wrote, and the person saves again from the new revision (D45). Drag-and-drop ordering uses a fractional rank, which allows inserting between two cards without renumbering the others.

## Interface

A single interface in Rust compiled to WASM, used in the browser and inside the desktop window. The interface talks to a `Gateway` port whose adapter is HTTP (+ WebSocket for real time) everywhere: on the web and the connected desktop it calls the server's API; on the local desktop it calls the same API, run inside the app on SQLite and reached through a Tauri custom protocol, without a network port (D63). The desktop build leaves `CEIBA_API_URL` unset, so the interface and API share the window's origin.

**Decided: Tauri 2 for the desktop and Leptos, in CSR mode, for the interface (D31).** Tauri does not bundle a browser: it uses the webview the operating system already ships, so the installer and memory use are a fraction of an Electron app's. The core runs natively, not in the webview.

**On the web, two ways to serve it (D31, D59).** The server can serve the interface's static files itself, on the same origin as the API (`CEIBA_WEB_DIR`). In the cloud, the interface and the API are deployed apart, each with its own image (`apps/web/Dockerfile`, `apps/server/Dockerfile`) and its own address on the same site (`app.example.com`, `api.example.com`): the interface is built with the API's origin (`CEIBA_API_URL`), and the server gives that interface CORS (`CEIBA_ALLOWED_ORIGINS`).

**Size targets** (goals, not a condition for using Tauri):

- desktop installer ≤ 15 MB;
- server binary ≤ 25 MB;
- desktop cold start < 1 s.

Part 4 and 6 measurements (macOS arm64): the release `ceiba-desktop` binary, after the review fixes, is 20,771,488 bytes before stripping and 15,656,648 bytes after `strip -S -x`; 480,896 of those bytes (332,032 stripped) are `tauri-plugin-dialog`, kept for the startup error dialog (D63). A clean release rebuild of the `ceiba-desktop` package took 17.76 seconds with dependencies already cached. The earlier unsigned DMG installer, built with the provisional icon, was 9,367,292 bytes. In iteration 2, the unsigned DMG was rebuilt with `(cd apps/desktop && cargo tauri build --config tauri.bundle.conf.json --bundles dmg --no-sign)` and measured on 2026-12-14 at 9,388,510 bytes (below the 15 MB target). From launching the bundled executable to the first API request from the loaded interface took 0.824, 0.323 and 0.311 seconds in three fresh-process launches; the first was below the 1 s target. These earlier launches were measured in one macOS session, not after an operating-system restart, and no new cold-start readings were obtained in iteration 2.

## Artificial intelligence

The AI plugin defines an `AiProvider` port (check a key, answer with the project in view; D76). Adapters:

- **Now:** a provider with each organization's own API key (E14-2): Claude, OpenAI, Gemini or DeepSeek (E14-8, D81), in `crates/adapters/ai-providers`.
- **Future:** an AI service managed by Ceiba (E14-6), which is the planned line of business. It will be another adapter of the same port; billing lives in that service, not in the core.

The built-in chat (E14-4) queries the project with the permissions of the user who asks. External agents (E14-5) come in through the public API with a service account's token, which is an ordinary account with memberships and a role.

## Security

- Passwords with Argon2id. Opaque sessions stored on the server (only their hash), valid for 30 days and revocable; changing the password revokes the other sessions.
- Tokens stored as a hash, with limited scope: today the personal ones, of one person in one organization, that only let see or also change (E1-12, D73).
- Authorization in the application layer: each use case receives the actor and the organization, and checks the actor's role in it (`OrganizationRole::allows`) before touching the domain.
- GitHub webhooks verified by HMAC signature and deduplicated by delivery identifier.
- The server sits behind a proxy that terminates HTTPS: the platform's, or Caddy in `deploy/docker-compose.yml` (E13-4, D68).

## Decisions made

| #  | Decision                                                                                                                       |
| -- | ------------------------------------------------------------------------------------------------------------------------------ |
| 1  | First-party plugins compiled in with a serializable contract; third-party WASM later.                                          |
| 2  | One WASM interface for web and desktop; Tauri 2 on desktop, Leptos in CSR mode for the interface (D31).                        |
| 3  | SQLite in local mode; PostgreSQL on the server, self-hosted or in the cloud.                                                   |
| 4  | The browser is only a client of the server; local mode exists only on desktop.                                                 |
| 5  | An organization's owner and admins can administer any of its projects.                                                         |
| 6  | Generic automation engine in the core; plugins contribute triggers and actions.                                                |
| 7  | One workflow per project with free transitions; simple defaults and rules adjustable by the project admin.                     |
| 8  | AI with your own API key today; Ceiba's managed service as a future adapter.                                                   |
| 9  | Sign-in by username; email is required.                                                                                        |
| 10 | Global accounts on the server and organizations with Owner, Admin and Member; the server has no application-level roles (D22). |
| 11 | MVP on the server from the browser, split across seven sprints; local mode comes later (D23).                                  |
| 12 | In the cloud, the API and the web interface are deployed apart, on the same site (D59).                                        |
| 13 | Local mode runs the server's API inside the desktop, on SQLite, with a local account that does not sign in (D63).              |
| 14 | Logs with `tracing`, filtered by `CEIBA_LOG`; errors as RFC 9457 problem details with a request identifier (D64).              |
| 15 | JSON logs with `CEIBA_LOG_FORMAT`, liveness and readiness probes, and Prometheus metrics behind a token (D65).                    |
