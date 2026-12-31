# Product

<!-- impeccable:product-schema 1 -->

English · [Español](PRODUCT.es.md)

## Platform

web

## Users

Small and medium software teams that work with Scrum and want a lightweight, self-hosted alternative to Jira. They use Ceiba every day, in the browser against the team's server, to sign in, open their project, create issues and move them across a board within a sprint. Within an organization there are owner, admin and members; within each project, project admin, member and read-only.

## Product Purpose

Open source project and issue manager in the style of Jira, written in Rust. The MVP is a team's full journey on the server from the browser: sign in → create a project → create issues → move them across a board within a sprint. Local desktop mode (Tauri) comes next, with the data in a SQLite file. Success: a team coming from Jira does its daily work without missing it.

## Positioning

Compared with Jira, whoever uses it should notice three things: it is fast and light (opens instantly, small binary and WASM, weight budget in `docs/architecture.md`); it is theirs (open source, self-hosted on their server or on their computer, no mandatory cloud); and it is simple, without noise (only what the team uses, without endless configuration).

## Operating Context

- Each server hosts accounts and organizations; a person can belong to several and switch between them. For now, only the first person on a server can found one (E18-1 will let anyone do it).
- Signing in: sign-in with username and password (E1-3), 30-day session. Sign-up with the team code (E1-2). Founding the first organization on a new server (E1-1). No email recovery: an owner or admin generates a one-time code (E1-6).
- Sign-in limits (E1-11, D28): waits that grow after 5 failures (429 `too_many_attempts`, with `Retry-After`), a per-address limit (`too_many_requests`) and server busy (503 `server_busy`). The interface must explain each one.
- Home page after signing in: **My projects** (E2-2), switching from one to another and creating one from a template (E2-1; Scrum only in the MVP). Each project has a key (for example `CEI`), a name and the person's role in it.
- The API returns stable error codes without text; the interface supplies the words (E13-5).

## Capabilities and Constraints

- Interface in Leptos 0.8 CSR mode (WASM), shared by the web and the Tauri desktop app (D31). The product owner approves the E1 and E2 mockups before the interface's Gherkin scenarios.
- Interface texts in Spanish by default, with English (E13-5). Ubiquitous language from `docs/domain.md` (Issue, Status, Membership…; in the interface: issue, status, project, organization).
- Weight counts: every interface dependency (fonts, libraries) is weighed against the D4 budget.
- Not yet in existence: issues, statuses, sprints, board (S4–S6). Do not show them as finished features outside the demo.

## Brand Commitments

The name, “Ceiba Work” (Ceiba), and the “Manual de Ulm” visual direction approved by the product owner (D32): palette, typography (Schibsted Grotesk) and components in `DESIGN.md`, screens in `docs/mockups/`. There is no final logo yet; the orange power-on dot serves as a provisional mark.

## Evidence on Hand

There are no customers, testimonials, metrics or real screenshots. Do not invent users, companies or figures; the data in the mockups is demo data.

## Product Principles

1. Fast before flashy: nothing in the interface should wait or weigh without reason.
2. Only what the team uses: every control earns its place.
3. Your data, your server: nothing suggests a mandatory cloud.
4. Permissions are explained, not hidden: if something can't be done, say why.
