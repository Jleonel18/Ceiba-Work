English · [Español](README.es.md)

# Ceiba Work

An open source, Jira-style project and issue tracker written in Rust. Built to be light and fast, with three ways to use it:

- **Desktop in local mode**, with no server, keeping the data in a SQLite file.
- **Server for teams**, self-hosted or in the cloud, with PostgreSQL and real-time changes.
- **Browser**, as a client of the server.

Each server hosts accounts and organizations: a person has a single account on the server and works in the organizations they belong to. They can join several and switch between them. For now, only the first person on a server can found an organization; creating more will come with E18-1.

GitHub, artificial intelligence and email are integrated as plugins.

## Status

The MVP is complete (sprints S1–S7): a team can complete the server journey from the browser, and one person can work locally on the desktop with SQLite (walked through by hand on macOS; Linux and Windows are pending, D63). Stories and sprints are in [docs/user-stories.md](docs/user-stories.md); the design is in `docs/`.

## Installing the desktop

[docs/install-desktop.md](docs/install-desktop.md) explains how to install it on macOS, Windows and Linux, and why macOS and Windows show a warning the first time (D94).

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
| `CEIBA_LOG`                 | Level of the logs, overall and per module, as in `RUST_LOG`: `warn,ceiba_http=debug` (D64). Modules not named stay at the overall level, `info` if none is given. The desktop reads it too. | `info`           |
| `CEIBA_LOG_FORMAT`          | Format of the logs: `text`, one line per event, or `json`, one JSON object per line for a log collector (D65). The desktop reads it too. | `text`           |
| `CEIBA_METRICS_TOKEN`       | Token, at least 32 visible ASCII characters without spaces, that your monitoring tool sends as `Authorization: Bearer <token>` to read `/api/v1/metrics` (D65). A secret in the cloud. | no metrics       |
| `CEIBA_PLUGINS`             | Plugins this server carries, separated by commas: `notifications`, `email`, `github`, `mcp` and `ai` (D79). `none` for none. Each organization chooses among them in «Plugins». | all of them |
| `CEIBA_SECRET_KEY`          | Key, at least 32 characters (`openssl rand -base64 32`), that encrypts the GitHub tokens and the key of the AI in the database (D74, D76). Keep it apart from the backups and do not change it. A secret in the cloud. | neither GitHub nor the AI can be connected |
| `CEIBA_GITHUB_SYNC_MINUTES` | How often GitHub is asked for each repository, from 1 to 1440 minutes. | `5` |
| `CEIBA_GITHUB_API_URL`      | API of GitHub; for a GitHub Enterprise Server, `https://<host>/api`. | `https://api.github.com` |
| `CEIBA_AI_API_URL`          | API of Claude, for the AI plugin (D76); the other providers do not use it. Only for a gateway of your own that speaks the same API. | `https://api.anthropic.com` |
| `CEIBA_SMTP_URL`            | Mail server for the emails (D75): `smtps://user:password@host`, or `smtp://…` for `STARTTLS`. Special characters in the password go percent-encoded. A secret in the cloud. | no emails |
| `CEIBA_MAIL_FROM`           | Who the emails come from: `Ceiba <avisos@example.com>`. Required with `CEIBA_SMTP_URL`. | none |
| `CEIBA_PUBLIC_URL`          | Where people open Ceiba, for the links of the emails: `https://ceiba.example.com`. Required with `CEIBA_SMTP_URL`. | none |
| `CEIBA_BACKUP_DIR`          | Folder where the server leaves a backup of its database every day (D68).                                           | no backups       |
| `CEIBA_BACKUP_KEEP`         | How many daily backups are kept.                                                                                   | `7`              |
| `CEIBA_ATTACHMENTS_MAX_MIB` | How many MiB the files attached in each organization may weigh together (D82).                                     | `1024`           |
| `CEIBA_MAX_OWNED_ORGANIZATIONS` | How many organizations a person may own to found one more (D107); with `0`, nobody founds any besides the first one. | `5` |

An invalid value stops the server at startup with a message saying which variable is wrong.

The server reads these variables from the environment; it does not load a `.env` file itself. [`apps/server/.env.example`](apps/server/.env.example) lists them with values for your machine: copy it to `apps/server/.env` (ignored by git) and load it before starting:

```bash
set -a && . apps/server/.env && set +a && cargo run -p ceiba-server
```

To back up the database by hand, with the server running or not, and to restore a backup into a new, empty database (D68):

```bash
CEIBA_DATABASE_URL=postgres://… cargo run -p ceiba-server -- backup ceiba.backup.gz
CEIBA_DATABASE_URL=postgres://…/new cargo run -p ceiba-server -- restore ceiba.backup.gz
```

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

## Deploying to the cloud

In the cloud, the API and the interface are two applications deployed apart, each with its own image and its own address (D59):

| Application   | Image                                              | Configuration                                                        | Example address           |
| ------------- | -------------------------------------------------- | -------------------------------------------------------------------- | ------------------------- |
| API (server)  | [`apps/server/Dockerfile`](apps/server/Dockerfile) | [`apps/server/.env.example`](apps/server/.env.example), when it runs | `https://api.example.com` |
| Web interface | [`apps/web/Dockerfile`](apps/web/Dockerfile)       | [`apps/web/.env.example`](apps/web/.env.example), when it is built   | `https://app.example.com` |

Both images are built from the root of the repository:

```bash
docker build -f apps/server/Dockerfile -t ceiba-server .
```

```bash
docker build -f apps/web/Dockerfile --build-arg CEIBA_API_URL=https://api.example.com -t ceiba-web .
```

What a deployment needs:

- **The same site.** The interface and the API go on subdomains of the same domain (`app.example.com` and `api.example.com`), both with HTTPS. Otherwise the browser does not send the session cookie to the API.
- **The API knows the interface.** `CEIBA_ALLOWED_ORIGINS=https://app.example.com` on the server, so that it gives the interface CORS.
- **The interface knows the API.** `CEIBA_API_URL=https://api.example.com` when the interface is built: it ends up inside the WASM, so each environment has its own build. The interface's image needs nothing when it runs.
- **The database, over TLS.** Add `sslmode=verify-full` to `CEIBA_DATABASE_URL`, so that the connection is encrypted and the server checks the database's certificate (D60). If your provider signs with a CA of its own (Amazon RDS, Google Cloud SQL), mount its file in the container and name it in `sslrootcert`:

  ```text
  postgres://user:password@db.example.com:5432/ceiba?sslmode=verify-full&sslrootcert=/etc/ceiba/postgres-ca.pem
  ```

  `CEIBA_DATABASE_URL` is a secret of the platform. Without `sslmode`, the server uses TLS only if the database offers it and without checking its certificate: enough on a private network, not over the internet.

- **Behind the platform's load balancer**, `CEIBA_CLIENT_IP_HEADER=X-Forwarded-For` if the balancer sets that header, so that the sign-in limits (D28) see each client's address.
- **Health and monitoring** (D65). Point the platform's health check at `/api/v1/health/ready`, which answers 200 only when the API reaches its database; an orchestrator that restarts what does not answer uses `/api/v1/health/live`, which never asks the database. For metrics, set `CEIBA_METRICS_TOKEN` (a secret, `openssl rand -hex 32`) and have Prometheus, Grafana Agent or the OpenTelemetry Collector read `/api/v1/metrics` with `Authorization: Bearer <token>`: requests, response times and errors by route and status (`http_server_request_duration_seconds`) and the requests being answered (`http_server_active_requests`). Each instance publishes its own. For a log collector, `CEIBA_LOG_FORMAT=json`.

To try it on your machine, each application in its own container and on its own origin, with the repository's PostgreSQL:

```bash
docker compose --profile split up -d --build
```

The interface is at `http://localhost:8081` and the API at `http://localhost:8080`. Serving the interface from the server itself, on one origin (`CEIBA_WEB_DIR`, D31), still works.

### Your own server

[`deploy/docker-compose.yml`](deploy/docker-compose.yml) puts everything on one machine with Docker (D68): the application, its PostgreSQL, HTTPS with a certificate that Caddy gets and renews, and a backup every day. If something stops or the machine restarts, it starts again by itself. It needs a domain that points to the machine and the ports 80 and 443 open.

```bash
cd deploy
cp .env.example .env    # the domain, the password of the database and the key of GitHub and the AI
docker compose up -d --build
```

The daily backups are in the volume `backups`, and the newest 7 are kept. They are on the same machine as the database and are not encrypted, so copy them regularly to another safe place:

```bash
docker compose cp app:/var/lib/ceiba/backups ./backups
```

To make one now, for example before upgrading (it is not deleted by itself):

```bash
docker compose exec app ceiba-server backup
```

To restore one, on this machine or on a new one. **It replaces the whole database**, so make a backup of what is there first, if it still works:

```bash
docker compose stop app
docker compose exec postgres dropdb -U ceiba ceiba
docker compose exec postgres createdb -U ceiba ceiba
docker compose run --rm app restore /var/lib/ceiba/backups/<file>
docker compose up -d
```

On a new machine, start only `postgres` first (`docker compose up -d postgres`, whose database is born empty) and give the file to the command with `-v "$PWD/backups:/restore:ro"` after `--rm`; only its owner can read it, so allow the container's user (`chmod a+r`) while you restore it. Use the same `CEIBA_SECRET_KEY` too: with another one, GitHub and the AI have to be connected again.

### Continuous deployment

Every push to `main` runs [`.github/workflows/cd.yml`](.github/workflows/cd.yml) (D62): the checks of CI, the image tagged with the commit's SHA and pushed to `ghcr.io`, and its deployment on the platform named in `DEPLOY_TARGET`, through a script of [`.github/deploy/`](.github/deploy/).

By default it is **one service**: the root [`Dockerfile`](Dockerfile) holds the server and the interface, which the server serves from its own origin, so it needs no domain of your own. To try it:

```bash
docker compose --profile single up -d --build
```

It is at `http://localhost:8082`, with the repository's PostgreSQL.

To also connect GitHub or the AI in either of the two trials, first create the key that encrypts their secrets. It stays in `.env`, which git ignores; do not change it afterwards:

```bash
grep -qs '^CEIBA_SECRET_KEY=' .env || echo "CEIBA_SECRET_KEY=$(openssl rand -base64 32)" >> .env
```

With Render, on a free instance ([`render.sh`](.github/deploy/render.sh)):

1. A web service of the kind “existing image”, `ghcr.io/<owner>/ceiba:<SHA>`, with the variables `CEIBA_DATABASE_URL` (secret; with Neon, its direct connection with `sslmode=verify-full`) and `PORT=8080`. If the package of `ghcr.io` is private, give Render a registry credential with a classic GitHub token that only has `read:packages`; when that token expires, Render cannot pull new versions until you replace it.
2. In GitHub, in the repository (Settings → Secrets and variables → Actions), the variables `DEPLOY_TARGET=render`, `CEIBA_APP_URL` (the service's address) and `RENDER_SERVICE_ID`, and the secret `RENDER_API_KEY`. They can also go in the environment `production`, if your GitHub plan offers environments for the repository.

Render ends HTTPS and restarts the service if it stops. A free instance has no disk that lasts, so do not count on `CEIBA_BACKUP_DIR` there: it needs a paid disk, or use the backups of the database's provider, or run `ceiba-server backup` from another machine.

For two services (D59), set the repository variable `CEIBA_API_URL` to the API's origin: `cd.yml` then builds `ceiba-server` and `ceiba-web`, and Render needs a second service, its id in `RENDER_WEB_SERVICE_ID`, and subdomains of one domain of your own.

## Connecting an AI assistant

With the plugin «Connect over MCP», your assistant reads, creates, edits, moves and comments on issues with your same permissions; it cannot delete anything (E14-7, D73). It needs the server, not the desktop.

1. The owner or an admin ticks «Connect over MCP» in «Plugins».
2. In «My account» → «Connect over MCP», create a token and choose whether it can only view or also change.
3. Run in your terminal the command it shows, for Claude Code:

   ```bash
   claude mcp add --transport http ceiba https://ceiba.example.com/api/v1/mcp --header "Authorization: Bearer ceiba_…"
   ```

If you had already connected it from that folder, for example with a token that no longer works, first run `claude mcp remove ceiba`: Claude Code does not replace a server that has the same name.

Any other assistant that lets you add an MCP server over HTTP with a header works with the same address and token. claude.ai on the web does not yet, because it asks for OAuth.

The token acts as you: do not share it. It lasts a year, and stops working if you revoke it or change your password.

## Connecting GitHub

With the plugin «GitHub», each issue shows the branches, commits and pull requests that name it by its key, such as `APP-12` (E12-1 to E12-3, D74). It only reads: it changes nothing on GitHub. It works on the server and on the desktop.

1. On a server, set `CEIBA_SECRET_KEY` and restart it. The desktop needs nothing.
2. Tick «GitHub» in «Plugins».
3. In the project, open the tab «GitHub», follow «Create a token on GitHub» and give the token access to the repository. For the repositories of an organization, choose it as the owner of the token.
4. Write the repository as `owner/name`, paste the token and press «Connect».

Ceiba asks GitHub every 5 minutes, or at once with «Sync now». When the token expires the tab says so: connect the repository again with a new one.

## Sending emails

With the plugin «Email», what someone has not read in the bell after 5 minutes reaches them by email, all together (E15-1 to E15-3, D75). Only on the server.

1. Set `CEIBA_SMTP_URL`, `CEIBA_MAIL_FROM` and `CEIBA_PUBLIC_URL` with the details of your mail provider. With `deploy/docker-compose.yml`, they go in `deploy/.env` (templates there); the compose file already passes them to the server.
2. Try it: `ceiba-server test-email you@example.com`. Then restart the server.
3. Tick «Email» in «Plugins»; it brings «Notifications» with it.

Each person decides in «My account» whether they get emails and in which language.

## Asking the AI

With the plugin «AI assistant», each project has a tab «Assistant» to ask about it, sum it up and look for ideas (E14-1 to E14-4, E14-8, D76, D81). On the server and on the desktop.

1. On the server, set `CEIBA_SECRET_KEY` if it is not set yet: the key of the AI is stored encrypted with it.
2. Tick «AI assistant» in «Plugins».
3. Open the tab in any project, choose the provider, paste an API key of it ([Claude](https://platform.claude.com/settings/keys), [OpenAI](https://platform.openai.com/api-keys), [Gemini](https://aistudio.google.com/apikey) or [DeepSeek](https://platform.deepseek.com/api_keys)) and choose the model. It serves the whole organization.

When someone asks, the texts of that project are sent to the provider chosen (Anthropic, OpenAI, Google or DeepSeek), and the cost goes to the account of the key: set a spending limit there. With a key on the free tier of Gemini, Google may use what it receives to improve its products.

## Backups of the desktop

The desktop makes a backup every day it is open and keeps the newest 7, and another before an upgrade changes your data (D70). They are on the same disk, so from time to time save one somewhere else, such as a USB drive: menu **Backups → Save a backup…**. The same menu restores them, and the application offers it by itself if it cannot open your data.

## Documentation

Every document is in English, with its Spanish version next to it (`*.es.md`). The Gherkin scenarios (`*.feature`) are written in Spanish.

- [docs/install-desktop.md](docs/install-desktop.md) — how to install the desktop application, update it and uninstall it.
- [CONTRIBUTING.md](CONTRIBUTING.md) — how to work on the project: branches, commits and pull requests.
- [docs/decisions.md](docs/decisions.md) — what was decided and why.
- [docs/architecture.md](docs/architecture.md) — micro-kernel, hexagonal modules and plugins.
- [docs/domain.md](docs/domain.md) — vocabulary, roles and business rules.
- [docs/data-model.md](docs/data-model.md) — entity-relationship diagrams.
- [docs/user-stories.md](docs/user-stories.md) — user stories, sprints and which ones are done.

## License

See [LICENSE](LICENSE).
