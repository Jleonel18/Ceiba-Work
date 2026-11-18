---
version: 1
slug: "docs-mockups-login-html"
primary_target: "docs/mockups/login.html"
related_targets: ["docs/mockups/mis-proyectos.html"]
---

# Login y Mis proyectos (E1-3, E2-2)

Scope: the web UI's entry screens: sign in (E1-3, with links to E1-2 registration and E1-6 one-time codes) and the home screen «Mis proyectos» (E2-2, E2-1 create). Mode: Operate.

Audience and job: members of a software team on their own Ceiba server sign in by username and get to their project fast. Constraints: no email recovery; errors come as stable API codes (D27, D28) and the UI writes the words (E13-5); Leptos CSR (D31), weight matters (D4).

Approved by the product owner on 2026-11-17 as the base to iterate on: the split login and the Ulm «Mis proyectos». Open: whether the left half of the login stays the dot illustration or becomes a photo; mobile layout; login error, rate-limit (`too_many_attempts`, `too_many_requests`) and `server_busy` states; empty state with no projects.

## Direction contract

THESIS: Less, but better. A Braun/Ulm product manual turned into a working tool: it explains itself through function labels and one colour dot per state, refusing the dark-sidebar, purple-accent, Inter-everywhere project-tracker default and the cream-and-terracotta AI house style.

OWN-WORLD: matte light grey body (#e9e9e5) and panel (#f7f7f4), white work surfaces, near-black ink (#1b1b1a), one burnt orange (#c24c1c) reserved for the primary action and the brand's power dot, green (#3f9a5b) for live/ok. Schibsted Grotesk throughout; small tracked uppercase function labels. Rounded 6–12px corners, hairline rules, soft offset shadows. Role dots: filled orange admin, filled green member, hollow grey read-only.

STORY: the visitor sees their server and organisation, signs in with their username, and lands on a table of their projects with their role in each; they open one or create one.

FIRST VIEWPORT: login is a 50/50 split. Left: near-black field with a ceiba drawn as a speaker-grille dot field (umbrella crown, buttress roots), orange sun dot, logo top-left, headline «Menos menús. Más trabajo hecho.» bottom-left. Right: registration link top-right, form centred (username, password with show toggle, 30-day note, orange «Entrar»), one-time-code help below, server and language at the foot. Mis proyectos: top bar with tabs and user, left filter rail by role with a dot legend, table (Clave, Nombre, Plantilla, Miembros, Tu papel, Abrir) and the orange «Crear proyecto» top-right.

FORM: Manual de Ulm, the IMPECCABLE'S PICK card (position 1 of my ordered list), combined by the product owner with the split-login layout. seed:3821e5f59402c644

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
