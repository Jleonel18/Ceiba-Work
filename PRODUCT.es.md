# Product

<!-- impeccable:product-schema 1 -->

[English](PRODUCT.md) · Español

## Platform

web

## Users

Equipos de software pequeños y medianos que trabajan con Scrum y quieren una alternativa ligera y autoalojada a Jira. Usan Ceiba a diario, en el navegador contra el servidor del equipo, para entrar, abrir su proyecto, crear tareas y moverlas por un tablero dentro de un sprint. Dentro de una organización hay owner, admin y miembros; dentro de cada proyecto, admin del proyecto, miembro y solo lectura.

## Product Purpose

Gestor de proyectos y tareas open source al estilo de Jira, escrito en Rust. El MVP es el recorrido completo de un equipo en el servidor desde el navegador: entrar → crear un proyecto → crear tareas → moverlas por un tablero dentro de un sprint. Después llega el modo local de escritorio (Tauri) con los datos en un archivo SQLite. Éxito: un equipo que viene de Jira hace su trabajo diario sin echarlo de menos.

## Positioning

Frente a Jira, quien lo usa debe notar tres cosas: es rápido y liviano (abre al instante, binario y WASM pequeños, presupuesto de peso en `docs/architecture.es.md`); es suyo (open source, autoalojado en su servidor o en su equipo, sin nube obligatoria); y es simple, sin ruido (solo lo que el equipo usa, sin configuraciones infinitas).

## Operating Context

- Cada servidor aloja cuentas y organizaciones; una persona puede pertenecer a varias y cambiar de una a otra. Por ahora, solo la primera persona de un servidor puede fundar una (E18-1 dejará que lo haga cualquiera).
- Entrar: inicio de sesión con nombre de usuario y contraseña (E1-3), sesión de 30 días. Registro con el código del equipo (E1-2). Fundar la primera organización en un servidor nuevo (E1-1). Sin recuperación por correo: un owner o admin genera un código de un solo uso (E1-6).
- Límites de inicio de sesión (E1-11, D28): esperas que crecen tras 5 fallos (429 `too_many_attempts`, con `Retry-After`), límite por dirección (`too_many_requests`) y servidor ocupado (503 `server_busy`). La interfaz debe explicar cada uno.
- Página principal tras entrar: **Mis proyectos** (E2-2), cambiar de uno a otro y crear uno desde una plantilla (E2-1; en el MVP solo Scrum). Cada proyecto tiene clave (por ejemplo `CEI`), nombre y el rol de la persona en él.
- La API devuelve códigos de error estables sin texto; la interfaz pone las palabras (E13-5).

## Capabilities and Constraints

- Interfaz en Leptos 0.8 modo CSR (WASM), compartida por la web y el escritorio Tauri (D31). Los mockups de E1 y E2 los aprueba el product owner antes de los escenarios Gherkin de la interfaz.
- Textos de la interfaz en español por defecto, con inglés (E13-5). Lenguaje ubicuo de `docs/domain.es.md` (Issue, Status, Membership…; en la interfaz: tarea, estado, proyecto, organización).
- El peso cuenta: cada dependencia de la interfaz (fuentes, bibliotecas) se valora frente al presupuesto de D4.
- Aún no existen: tareas, estados, sprints, tablero (S4–S6). No mostrarlos como funciones terminadas fuera de la demostración.

## Brand Commitments

El nombre, «Ceiba Work» (Ceiba), y la dirección visual «Manual de Ulm» aprobada por el product owner (D32): paleta, tipografía (Schibsted Grotesk) y componentes en `DESIGN.es.md`, pantallas en `docs/mockups/`. Aún no hay logo definitivo; el punto de encendido naranja hace de marca provisional.

## Evidence on Hand

No hay clientes, testimonios, métricas ni capturas reales. No inventar usuarios, empresas ni cifras; los datos de los mockups son de demostración.

## Product Principles

1. Rápido antes que vistoso: nada en la interfaz debe esperar ni pesar sin motivo.
2. Solo lo que el equipo usa: cada control se gana su sitio.
3. Tus datos, tu servidor: nada sugiere una nube obligatoria.
4. Los permisos se explican, no se esconden: si algo no se puede hacer, se dice por qué.
