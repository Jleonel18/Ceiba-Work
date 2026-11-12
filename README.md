# Ceiba Work

Gestor de proyectos y tareas open source al estilo de Jira, escrito en Rust. Pensado para ser liviano y rápido, con tres formas de uso:

- **Escritorio en modo local**, sin servidor, con los datos en un archivo SQLite.
- **Servidor para equipos**, autoalojado o en la nube, con PostgreSQL y cambios en tiempo real.
- **Navegador**, como cliente del servidor.

Cada servidor aloja cuentas y organizaciones: una persona tiene una sola cuenta en el servidor y trabaja en las organizaciones a las que pertenece. Por ahora cada servidor tiene una sola organización; crear más llegará con la épica E18.

GitHub, inteligencia artificial y correo se integran como plugins.

## Estado

Primeros sprints: workspace de Cargo y pruebas de aceptación (BDD), empezando por el backend. El diseño está en `docs/`.

## Documentación

- [CONTRIBUTING.md](CONTRIBUTING.md) — cómo trabajar en el proyecto: ramas, commits y pull requests.
- [docs/decisiones.md](docs/decisiones.md) — qué se decidió y por qué.
- [docs/arquitectura.md](docs/arquitectura.md) — micro-kernel, módulos hexagonales y plugins.
- [docs/dominio.md](docs/dominio.md) — vocabulario, roles y reglas del negocio.
- [docs/modelo-datos.md](docs/modelo-datos.md) — diagramas entidad-relación.

## Licencia

Ver [LICENSE](LICENSE).
