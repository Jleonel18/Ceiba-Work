# Ceiba Work

Gestor de proyectos y tareas open source al estilo de Jira, escrito en Rust. Liviano, con modo local de escritorio, servidor para equipos y cliente web.

## Estado

Primeros sprints: se construye el workspace de Cargo y las pruebas de aceptación, empezando por el backend. Solo existen los crates listados en el `Cargo.toml` de la raíz; no asumas que existe otro crate o comando hasta verlo en el repo.

## Punto de control (temporal)

> Nota de traspaso entre conversaciones. **Bórrala** cuando se cumpla lo que dice «Al terminar».

- **Dónde estamos:** sprint S3. E13-3 partes 1 y 2 hechas y fusionadas en `develop` (API de cuentas, entrega duradera de eventos D29, API de proyectos D30). E1-11 hecha.
- **Ahora:** parte 3 de E13-3, la interfaz web con las pantallas de E1 y E2, en Leptos modo CSR (D31). Mockups aprobados y fusionados (D32): `docs/mockups/login.html` y `docs/mockups/mis-proyectos.html`. Los puntos que D32 dejaba abiertos están cerrados en D32 («Cerrado después»).
- **Los mockups de las pantallas los diseña el usuario.** No diseñes pantallas por tu cuenta; si una no tiene mockup, pregúntale. Unos primeros mockups hechos por un agente se descartaron. **Excepción: los modales y los formularios** sin mockup se diseñan siempre con la skill _impeccable_, ajustados a «Manual de Ulm» y `DESIGN.md`, y el usuario los aprueba antes de escribir sus escenarios (D32).
- **E3-5 (entrar en un proyecto con su código, D33):** hecha y fusionada en `develop` (PR #31 y su seguimiento, PR #32).
- **Escenarios de la interfaz** (sin commit todavía), en `crates/ui/tests/features/`: E1-3, E2-2 y el modal de E3-5, aprobados; E2-1 (modal de crear proyecto), pendiente de revisión. Modales aprobados en `docs/mockups/unirse-con-codigo.html` y `docs/mockups/crear-proyecto.html`, con sus componentes en `DESIGN.md`. Textos y demás puntos cerrados en D32 («Cerrado después»).
- **Siguiente:** revisión de los escenarios de E2-1 → pasos que fallan → crate `crates/ui` (`ceiba-ui`) en Leptos → PR. Después, E13-5 (español e inglés).
- **Más adelante:** la versión móvil de cada pantalla (mockups del usuario).
- **Al terminar:** cuando las pantallas estén implementadas en `crates/ui` y fusionadas, borra este apartado (y los mockups, si se guardaron en el repositorio).

## Documentos que mandan

- [docs/decisiones.md](docs/decisiones.md) — qué se decidió, por qué y qué sigue abierto.
- [docs/arquitectura.md](docs/arquitectura.md) — micro-kernel, módulos hexagonales, plugins, automatización, persistencia, decisiones tomadas.
- [docs/dominio.md](docs/dominio.md) — lenguaje ubicuo, roles, agregados, invariantes, diagrama de clases.
- [docs/modelo-datos.md](docs/modelo-datos.md) — diagramas ER y disposición de archivos del modo local.
- [docs/historias-de-usuario.md](docs/historias-de-usuario.md) — historias de usuario con su ID y cuáles están hechas. La fuente de verdad es Notion (enlace en ese archivo); si difieren, manda Notion. Cita siempre el ID de la historia (por ejemplo `E4-3`).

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
- **Peso:** antes de añadir una dependencia, valora su impacto en el tamaño del binario y el tiempo de compilación. Presupuesto en `docs/arquitectura.md`.

## Convenciones

- Código, identificadores, comentarios de código y mensajes de commit en inglés. Documentación de diseño y textos de la interfaz por defecto en español, con traducción al inglés (E13-5).
- Usa los términos del lenguaje ubicuo de `docs/dominio.md` (`Issue`, `Status`, `Membership`…); no inventes sinónimos.
- Identificadores UUID v7 generados en la aplicación. Fechas en UTC.
- Errores de dominio como tipos propios por módulo; sin `unwrap` ni `expect` fuera de pruebas.
- El dominio y los casos de uso deben poder probarse sin base de datos, con adaptadores en memoria.

## Flujo de trabajo (Scrum)

- El trabajo se organiza en sprints a partir de las historias de usuario ([docs/historias-de-usuario.md](docs/historias-de-usuario.md)). Al terminar una historia, márcala como hecha en ese archivo.
- **Metodología: BDD** (decisión D16). Por cada historia: primero los escenarios Gherkin en español (`crates/modules/<módulo>/tests/features/<ID>-<descripcion>.feature`, etiquetados con el ID), después las definiciones de pasos que fallan y por último el código que los hace pasar. Iteraciones pequeñas, revisadas antes de seguir. Una historia no está terminada mientras falle alguno de sus escenarios.
- **Sprints:** el MVP y el reparto de historias por sprint están en la decisión D23 y en la columna «Sprint» de `docs/historias-de-usuario.md`. Cada sprint dura una semana; si se termina antes, se empieza el siguiente.
- Ramas: `main` es lo publicado, `develop` integra el sprint. Una rama por historia o tarea técnica, siempre desde `develop` y de vuelta a `develop` por pull request: `feature/E4-1-crear-tareas`, `fix/...`, `docs/...`, `chore/...`. Detalle en [CONTRIBUTING.md](CONTRIBUTING.md).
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
