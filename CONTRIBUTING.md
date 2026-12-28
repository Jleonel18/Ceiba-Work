English · [Español](CONTRIBUTING.es.md)

# Contributing to Ceiba Work

A guide for whoever joins the team. Before writing code, read in this order:

1. [docs/decisions.md](docs/decisions.md) — what was decided and why.
2. [docs/architecture.md](docs/architecture.md) — how the system is organized.
3. [docs/domain.md](docs/domain.md) — the vocabulary and the business rules.
4. [docs/data-model.md](docs/data-model.md) — the tables.

The user stories are in Notion, on the “Historias de Usuario” page (in Spanish). Each one has an ID (`E4-1`) that is used in branches, commits and pull requests.

## Branches

| Branch                       | What for                                                                         | Who writes to it                                                   |
| ---------------------------- | -------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| `main`                       | What is released and stable. Every commit is a deliverable version.              | Nobody directly; it only receives `develop` when a release closes. |
| `develop`                    | Integration of the sprint's finished work.                                       | Nobody directly; it only receives pull requests.                   |
| `feature/<ID>-<descripcion>` | One user story.                                                                  | Whoever takes the story.                                           |
| `fix/<descripcion>`          | Fix for a bug that is in `develop`.                                              | Whoever fixes it.                                                  |
| `docs/<descripcion>`         | Documentation only.                                                              | Whoever writes it.                                                 |
| `chore/<descripcion>`        | Technical tasks without a story: configuration, dependencies, CI.                | Whoever does it.                                                   |
| `hotfix/<descripcion>`       | Urgent bug in `main`. Branches off `main` and goes back to `main` and `develop`. | Whoever fixes it.                                                  |

Work branches always branch off `develop` and go back to `develop`. Names are lowercase with hyphens: `feature/E4-1-crear-tareas`.

```mermaid
gitGraph
  commit id: "initial"
  branch develop
  checkout develop
  branch feature/E4-1-crear-tareas
  commit id: "Issue aggregate"
  commit id: "use case"
  checkout develop
  merge feature/E4-1-crear-tareas
  branch feature/E4-3-cambiar-estado
  commit id: "transitions"
  checkout develop
  merge feature/E4-3-cambiar-estado
  checkout main
  merge develop tag: "v0.1.0"
```

## Step by step for a story

Update `develop` and create your branch from there:

```bash
git switch develop
```

```bash
git pull
```

```bash
git switch -c feature/E4-1-crear-tareas
```

Work and make small commits. When you finish, push the branch:

```bash
git push -u origin feature/E4-1-crear-tareas
```

Open a pull request **into `develop`** (not into `main`). If `develop` moved ahead while you were working, bring it into your branch before asking for review:

```bash
git merge develop
```

After the pull request is merged, delete the branch.

## Methodology: BDD

Each story follows three steps, in small iterations that are reviewed before continuing (decision D16):

1. **Scenarios.** They are written in Gherkin, in Spanish, in `crates/modules/<módulo>/tests/features/<ID>-<descripcion>.feature`, with the story ID as a tag (`@E1-1`).
2. **Red.** The step definitions are written against the use cases, and you check that they fail.
3. **Green.** The minimal code that makes the scenarios pass is written.

To run a module's scenarios:

```bash
cargo test -p ceiba-identity --test bdd
```

What a story adds outside a module follows the same naming in its crate's `tests/features/` folder. The API scenarios live in `crates/adapters/http/tests/features/` and run against the real API with in-memory adapters (decision D27):

```bash
cargo test -p ceiba-http --test bdd
```

## Smoke tests and traceability

What the scenarios don't see (that the page doesn't scroll sideways on a phone, dragging with the mouse or with a finger, the real server on PostgreSQL) is checked by the smoke tests in `apps/web/smoke/`, with Playwright, against the built interface (decisions D34 and D58). The server-backed tests found their own organization, so each needs a new, empty database:

```bash
(cd apps/web && trunk build)
```

```bash
CEIBA_DATABASE_URL=postgres://ceiba:ceiba@localhost:54329/<new database> CEIBA_LISTEN=127.0.0.1:8080 \
  CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
```

```bash
node apps/web/smoke/mvp.js <folder for the screenshots>
```

The local-mode smoke starts its own loopback-only process and a fresh SQLite workspace for each pass; it does not need the server or PostgreSQL:

```bash
cargo build -p ceiba-wiring --example local_desktop
```

```bash
node apps/web/smoke/local.js <folder for the screenshots>
```

| Test         | What it walks through                                                                                                                                     |
| ------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `mvp.js`     | The MVP through the interface only, in Spanish and English, on desktop and phone; the questions to begin (E11-4), founding and the second person, only in Spanish and on desktop (E13-3). |
| `local.js`   | Local desktop mode: the questions to begin and the first launch, project, issues, sprint, drag, server-only routes, persistence through process restart, every response's `X-Request-Id` and a forced failure followed from the screen to the logs, in Spanish and English (E13-1, D64). |
| `downloads.js` | The plugins that the desktop downloads, on the page «Plugins» of the local mode: downloading, a download that fails, one that is not from Ceiba and one missing after an update, on desktop and phone (E11-5, D93). It is started like `local.js`, and pretends the programs of the plugins. |
| `cuentas.js` | Accounts, organization, members and project code (E1, E3, E13-5).                                                                                         |
| `issues.js`  | Creating, moving, commenting on, watching and deleting issues (E4).                                                                                       |
| `board.js`   | The board: columns, dragged cards, sprints (E5-1, E5-4, E6-1).                                                                                            |
| `sprints.js` | Planning, starting and closing a sprint, with the reaction that moves what is pending (E6-2, E6-3).                                                       |
| `backlog.js` | Ordering the backlog (E6-4).                                                                                                                              |
| `timeline.js` | The timeline: moving, stretching and drawing bars with the mouse, the keyboard and a finger, and the three zooms, on desktop and phone (E7-3). |
| `dependencies.js` | What blocks each issue: the form, the card, the panel, the history and the arrows of the timeline, on desktop and phone (E4-9). |
| `attachments.js` | The files of an issue: the preview, the download with its name, what is never shown, the limit and removing, on desktop and phone (E4-6). |
| `versions.js` | Creating, editing and releasing versions, the one of each issue, and the reaction that moves what is open, on desktop and phone (E7-1). |
| `release-notes.js` | The release notes: a draft and a released version, copying them as Markdown, and a browser that refuses, on desktop and phone (E7-2). |
| `rules.js` | The rules of a project: deleting with subtasks, two active sprints on the board and a release that is prevented, on desktop and phone (E2-6). |
| `search.js` | The list of a project: searching, a shared filter and its columns, changing and deleting several issues, and exporting and importing CSV, on desktop and phone (E8-1 to E8-5). |
| `plugins.js` | The plugins a server carries, and erasing what one that is off had stored, and those of each project, on desktop and phone (E11-1, E11-2, E11-3). Start the server with `CEIBA_PLUGINS=notifications,email,github,mcp`. |
| `avisos.js`  | The notifications plugin: the bell, its menu and opening the issue, on desktop and phone (E9-1, E9-2).                                                    |
| `mcp.js`     | Connecting an AI assistant: the token from «My account», the assistant using it and revoking it, on desktop and phone (E1-12, E14-7).                     |
| `github.js`  | The GitHub plugin: connecting a repository, what the issue shows, a token that stops working and disconnecting, on desktop and phone (E12-1 to E12-3). It plays GitHub itself: its opening comment has the two variables the server needs. |
| `correo.js`  | The email plugin: what was not read leaves by email, its link opens the issue, and «My account» decides whether it arrives and in which language, on desktop and phone (E15-1 to E15-3). It plays the mail server itself: its opening comment has the variables. |
| `ai.js`      | The AI plugin: connecting it, a summary, ideas that become issues, summing up an issue from its panel, a provider that fails and disconnecting, on desktop and phone (E14-1 to E14-4). It plays the provider itself: its opening comment has the two variables the server needs. |

`mvp.js` also walks the MVP with the interface and the API deployed apart, each on its own origin (D59): start them with `docker compose --profile split up -d --build` and run it with `CEIBA_SMOKE_BASE=http://localhost:8081`.

Every smoke test counts as a page error anything the interface's Content-Security-Policy refuses (D61): a `style` attribute or an inline script fails it. For the same reason they wait for the page with `until` (`apps/web/smoke/until.js`) instead of `page.waitForFunction`, which evaluates its condition as a string and the policy refuses.

They don't run in CI yet. What does run with `cargo test --workspace` is the traceability test (`apps/web/tests/mvp_traceability.rs`): it covers the MVP stories from S1 through S7 (D23) and fails if a story has no scenarios with its tag in a module, in the API or in the interface, or no smoke test that says it walks through it in the `// Covers:` line of its opening comment. When you add an MVP story, add its scenarios in each layer and its ID to the `// Covers:` line of the smoke test that walks through it.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/) format, in English, with the story ID at the end:

```
feat(issues): create issue aggregate (E4-1)
fix(workflow): reject deleting a status with issues (E5-1)
docs: explain branching model
```

Types: `feat`, `fix`, `docs`, `refactor`, `test`, `chore`. The scope in parentheses is the module (`issues`, `projects`, `kernel`…).

## Pull requests

- One per story. If the story is large, split it into several pull requests that make sense on their own.
- The title follows the commit format. The description says which story it resolves and how to test it.
- At least one person other than the author reviews it before merging.
- If the change contradicts a document in `docs/`, the same pull request updates the document.
- A change to a document updates its English (`<name>.md`) and Spanish (`<name>.es.md`) versions in the same pull request, with the same content.

## Architecture rules the reviewer checks

- The domain imports nothing from input/output (database, HTTP, file system).
- A module does not import another module's domain; they communicate through events or query ports.
- Permissions are checked in the use case, not in the interface.
- Every new feature works on SQLite and on PostgreSQL.
- Every state change emits a domain event.
- The terms from [docs/domain.md](docs/domain.md) are used, without synonyms.

The details are in [docs/architecture.md](docs/architecture.md).

## Changing a decision

The decisions in [docs/decisions.md](docs/decisions.md) are not set in stone, but they are not changed silently. To change one, open a pull request that edits that document explaining the reason, and wait for the team's agreement before touching the code.

## Continuous integration

On every pull request into `develop`, and again when it is merged, GitHub Actions runs [`.github/workflows/ci.yml`](.github/workflows/ci.yml): `cargo fmt --check`, `cargo clippy` with `-D warnings` and `cargo test --workspace`, with a PostgreSQL service so that the tests for that engine also run. It also runs `cargo audit`, which fails if a dependency has a known vulnerability; the exceptions, each with its reason, are in [`.cargo/audit.toml`](.cargo/audit.toml). A pull request should not be merged with the pipeline red. It can also be triggered by hand from the “Actions” tab. CodeRabbit keeps reviewing pull requests into `develop` as before ([`.coderabbit.yaml`](.coderabbit.yaml)).

Every push to `main` runs [`.github/workflows/cd.yml`](.github/workflows/cd.yml): the same checks, then the images tagged with the commit's SHA and their deployment (D62, README «Continuous deployment»).

To compile the workspace with Tauri 2 on Linux, first install `libwebkit2gtk-4.1-dev`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev` and `librsvg2-dev` (the [official Tauri prerequisites](https://v2.tauri.app/start/prerequisites)).

The desktop app (`apps/desktop`, D63) reads the interface from disk when it starts, so build it first. A debug build finds `apps/web/dist` by itself; any other build takes the folder from `CEIBA_DESKTOP_WEB_DIR`:

```bash
(cd apps/web && trunk build --release)
```

```bash
cargo run -p ceiba-desktop
```

The installer carries the interface as a resource, added only when packaging (`apps/desktop/tauri.bundle.conf.json`), so compiling the workspace never needs `apps/web/dist`. It is generated with the [Tauri CLI](https://v2.tauri.app/reference/cli/), each one on its system: `dmg` on macOS, `nsis` on Windows and `deb,rpm` on Linux:

```bash
(cd apps/desktop && cargo tauri build --config tauri.bundle.conf.json --bundles dmg --no-sign)
```

GitHub Actions builds, installs and tests them on the three systems on each push that changes `apps/desktop` or the plugins it downloads ([`installers.yml`](.github/workflows/installers.yml), D92), and leaves them in the artifacts of the run. To test one already installed on your computer, on Linux:

```bash
CEIBA_TEST_INSTALLED_APP=/usr/bin/ceiba-desktop CEIBA_TEST_INSTALLERS=target/release/bundle/deb cargo test -p ceiba-desktop --test installed
```

To release a version, first raise the `version` of the root `Cargo.toml` and create the tag `v<version>` on `main`: the installers and the programs of the plugins stay in a draft of the release on GitHub, which a person publishes. The tag does not pass without the key of the plugins.

### The key of the plugins

The desktop downloads GitHub and the AI as separate programs, and only runs those signed with the key of Ceiba (D93). Whoever publishes creates it once, on their own computer:

```bash
cargo run -p ceiba-plugin-programs --example sign_programs -- new-key ceiba-plugins.key
```

It prints the public key, which goes in `crates/adapters/plugin-programs/ceiba-plugins.pub` with a pull request. The content of `ceiba-plugins.key` is the private one: save it in GitHub as the secret `CEIBA_PLUGIN_SIGNING_KEY` and keep a copy in a safe place, outside the repository. Whoever has it can make the application run any program. If it is lost, or somebody else gets it, create another: only the versions of the application published from then on will use it.

To try them without publishing, build the application with a key of your own and tell it where the programs are:

```bash
export CEIBA_PLUGIN_KEY="$(cargo run -q -p ceiba-plugin-programs --example sign_programs -- new-key /tmp/plugins.key)"
export CEIBA_PLUGIN_SIGNING_KEY="$(cat /tmp/plugins.key)"
```

Then compile them with `cargo build --release -p ceiba-plugin-apps`, copy each one with the name of its system and sign it, as [`installers.yml`](.github/workflows/installers.yml) does, and open the application with `CEIBA_PLUGINS_URL=file:///the/folder/`.

## The desktop, by hand

Install the installer for your platform, then check:

1. **Install and launch.** Copy the app from the installer to the usual applications folder and open it. On macOS the app is not signed, so the first time Gatekeeper refuses it: open it with right click → Open, or allow it in System Settings → Privacy & Security → Open Anyway. On Windows, SmartScreen warns: More info → Run anyway. Expected: the desktop window opens without a server address or sign-in.
2. **First launch.** Enter an organization name and a username. Expected: the workspace opens and shows the empty project list; no email, password or account setup is requested.
3. **Project work.** Create a Scrum project, two issues and a sprint; plan one issue, start the sprint and drag its card to “In progress”. Expected: the project, issues and sprint appear, and the moved card is in the destination column.
4. **Language.** Switch the interface language. Expected: the labels change language without losing the open project or its data.
5. **Restart.** Quit the desktop app and open it again. Expected: the project, issues, sprint and moved card are still there, and the first-launch form does not return.
6. **SQLite file.** Open the app's data directory, named after its identifier `org.ceibawork.desktop`: `~/Library/Application Support/org.ceibawork.desktop` on macOS, `~/.local/share/org.ceibawork.desktop` on Linux and `%APPDATA%\org.ceibawork.desktop` on Windows. Check `ceiba.db` there (its layout is in [the data model](docs/data-model.md)). Expected: the workspace database is stored as that file, not in a server database.
7. **Offline use.** Turn Wi-Fi off and open the project; create or move an issue. Expected: the local workspace remains usable without a network connection.
8. **Single-person mode.** Look for account, organization, sign-in, project-member and join-code screens. Expected: none are offered; the workspace is local to its owner.
9. **Plugins.** In the page «Plugins», choose GitHub and save. Expected: it says that it is downloading and, when it ends, the tab «GitHub» of a project connects a repository. Without a connection, it says that it could not be downloaded and offers to try again. When you take it out and save, its program disappears from the folder `plugins` of the data.
10. **Backups.** From the menu “Backups”, save a backup, change something and restore it. Then close the app, replace the contents of `ceiba.db` with any text (in a trial workspace) and open it. Expected: after restoring, the app restarts with what the backup had, and what was there stays in `backups` as `ceiba-before-restore-…`; with the damaged file, it offers to restore a backup and recovers it. On macOS, copy and paste still work with the keyboard.

## Pending agreement

- Protection of the `main` and `develop` branches.
