[English](CLAUDE.md) · Español

# Ceiba Work

Gestor de proyectos y tareas open source al estilo de Jira, escrito en Rust. Liviano, con modo local de escritorio, servidor para equipos y cliente web.

## Estado

El MVP del servidor está completo (S1–S6); lo siguiente es el modo local (S7, E13-1). Solo existen los crates listados en el `Cargo.toml` de la raíz; no asumas que existe otro crate o comando hasta verlo en el repo.

## Documentos que mandan

- [docs/decisions.es.md](docs/decisions.es.md) — qué se decidió, por qué y qué sigue abierto.
- [docs/architecture.es.md](docs/architecture.es.md) — micro-kernel, módulos hexagonales, plugins, automatización, persistencia, decisiones tomadas.
- [docs/domain.es.md](docs/domain.es.md) — lenguaje ubicuo, roles, agregados, invariantes, diagrama de clases.
- [docs/data-model.es.md](docs/data-model.es.md) — diagramas ER y disposición de archivos del modo local.
- [docs/user-stories.es.md](docs/user-stories.es.md) — historias de usuario con su ID y cuáles están hechas. La fuente de verdad es Notion (enlace en ese archivo); si difieren, manda Notion. Cita siempre el ID de la historia (por ejemplo `E4-3`).

Si un cambio contradice estos documentos, actualiza el documento en el mismo cambio o pregunta antes; no dejes que el código y el diseño diverjan.

## Reglas de arquitectura

- **Dependencias hacia adentro:** `domain` ← `application` ← adaptadores ← `apps`. El dominio no importa `sqlx`, `axum`, `tokio` ni nada de entrada/salida.
- **Un módulo no importa el dominio de otro.** Se comunican por eventos de dominio o por puertos de consulta de la capa de aplicación.
- **El kernel no conoce conceptos de negocio** (tarea, sprint). Solo bus de eventos, registro de plugins, puntos de extensión y tipos compartidos.
- **Los plugins usan casos de uso, nunca repositorios**, y pasan por los mismos permisos que un usuario.
- **La autorización va en la capa de aplicación:** cada caso de uso que actúa sobre una organización existente recibe el actor y la organización, y comprueba el rol del actor en ella con `OrganizationRole::allows`; nunca compares roles sueltos (las demás reglas sobre roles son métodos de `OrganizationRole` en el dominio). Fundar una organización (E1-1) y registrarse con el código (E1-2) no tienen todavía actor ni organización, así que no pasan por esta comprobación.
- **Toda persistencia pasa por un puerto** con dos motores: SQLite (modo local) y PostgreSQL (servidor, autoalojado o en la nube). Una función nueva debe funcionar en ambos; no uses SQL propio de un solo motor fuera del adaptador.
- **Los invariantes viven en el dominio**, en constructores y métodos de los agregados, no en los adaptadores ni en la interfaz.
- **Todo cambio de estado emite un evento de dominio**; historial, avisos, informes, tiempo real y automatización dependen de ello.
- **Peso:** antes de añadir una dependencia, valora su impacto en el tamaño del binario y el tiempo de compilación. Presupuesto en `docs/architecture.es.md`.
- **Requisitos para compilar en Linux:** para compilar el workspace con Tauri 2, instala `libwebkit2gtk-4.1-dev`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev` y `librsvg2-dev` (consulta los [requisitos oficiales de Tauri](https://v2.tauri.app/start/prerequisites)).

## Convenciones

- Código, identificadores, comentarios de código y mensajes de commit en inglés. Textos de la interfaz por defecto en español, con inglés (E13-5).
- **Documentación en dos idiomas:** cada documento está en inglés (`<nombre>.md`) con su versión en español al lado (`<nombre>.es.md`), y cada uno empieza con un enlace al otro. Un cambio en un documento actualiza las dos versiones en el mismo cambio, con el mismo contenido; los enlaces de una versión en español apuntan a las versiones en español. Los escenarios Gherkin (`*.feature`) siguen solo en español.
- Usa los términos del lenguaje ubicuo de `docs/domain.es.md` (`Issue`, `Status`, `Membership`…); no inventes sinónimos.
- Identificadores UUID v7 generados en la aplicación. Fechas en UTC.
- Errores de dominio como tipos propios por módulo; sin `unwrap` ni `expect` fuera de pruebas.
- El dominio y los casos de uso deben poder probarse sin base de datos, con adaptadores en memoria.

## Flujo de trabajo (Scrum)

- El trabajo se organiza en sprints a partir de las historias de usuario ([docs/user-stories.es.md](docs/user-stories.es.md)). Al terminar una historia, márcala como hecha en ese archivo y en su versión en inglés.
- **Metodología: BDD** (decisión D16). Por cada historia: primero los escenarios Gherkin en español (`crates/modules/<módulo>/tests/features/<ID>-<descripcion>.feature`, etiquetados con el ID), después las definiciones de pasos que fallan y por último el código que los hace pasar. Iteraciones pequeñas, revisadas antes de seguir. Una historia no está terminada mientras falle alguno de sus escenarios.
- **Sprints:** el MVP y el reparto de historias por sprint están en la decisión D23 y en la columna «Sprint» de `docs/user-stories.es.md`. Cada sprint dura una semana; si se termina antes, se empieza el siguiente.
- Ramas: `main` es lo publicado, `develop` integra el sprint. Una rama por historia o tarea técnica, siempre desde `develop` y de vuelta a `develop` por pull request: `feature/E4-1-crear-tareas`, `fix/...`, `docs/...`, `chore/...`. Detalle en [CONTRIBUTING.es.md](CONTRIBUTING.es.md).
- Commits pequeños con el ID de la historia: `feat(issues): create issue aggregate (E4-1)`.
- No hacer commit ni push sin que se pida.

## Comandos

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Solo los escenarios BDD de un módulo:

```bash
cargo test -p ceiba-identity --test bdd
```

Las pruebas del adaptador de PostgreSQL necesitan un servidor; sin la variable se omiten con un aviso:

```bash
docker compose up -d
export CEIBA_TEST_POSTGRES_URL=postgres://ceiba:ceiba@localhost:54329/postgres
cargo test -p ceiba-storage-sql
```

Las pruebas de la conexión con TLS (D60) necesitan además el PostgreSQL con TLS del repositorio:

```bash
sh crates/adapters/storage-sql/tests/postgres-tls-certs.sh
docker compose --profile tls up -d --wait
export CEIBA_TEST_POSTGRES_TLS_URL=postgres://ceiba:ceiba@localhost:54330/postgres
cargo test -p ceiba-storage-sql --test postgres_tls
```
