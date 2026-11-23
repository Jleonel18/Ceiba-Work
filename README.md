# Ceiba Work

Gestor de proyectos y tareas open source al estilo de Jira, escrito en Rust. Pensado para ser liviano y rápido, con tres formas de uso:

- **Escritorio en modo local**, sin servidor, con los datos en un archivo SQLite.
- **Servidor para equipos**, autoalojado o en la nube, con PostgreSQL y cambios en tiempo real.
- **Navegador**, como cliente del servidor.

Cada servidor aloja cuentas y organizaciones: una persona tiene una sola cuenta en el servidor y trabaja en las organizaciones a las que pertenece. Por ahora cada servidor tiene una sola organización; crear más llegará con la épica E18.

GitHub, inteligencia artificial y correo se integran como plugins.

## Estado

Primeros sprints: workspace de Cargo y pruebas de aceptación (BDD), empezando por el backend. El diseño está en `docs/`.

## Arrancar el servidor

El servidor guarda en PostgreSQL y aplica las migraciones al arrancar. Para probarlo en tu equipo, con el PostgreSQL de desarrollo del repositorio:

```bash
docker compose up -d
```

```bash
CEIBA_DATABASE_URL=postgres://ceiba:ceiba@localhost:54329/postgres CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
```

La API queda en `http://127.0.0.1:8080/api/v1` (decisión D27). Variables de entorno:

| Variable                    | Para qué                                                                                                                    | Por defecto       |
| --------------------------- | --------------------------------------------------------------------------------------------------------------------------- | ----------------- |
| `CEIBA_DATABASE_URL`        | Base PostgreSQL (`postgres://…`). Obligatoria; nunca se imprime.                                                            | —                 |
| `CEIBA_LISTEN`              | Dirección y puerto en que escucha.                                                                                          | `127.0.0.1:8080`  |
| `CEIBA_INSECURE_COOKIES`    | `1` quita `Secure` a la cookie de sesión. Solo para desarrollar sin HTTPS.                                                  | cookie `Secure`   |
| `CEIBA_ALLOWED_ORIGINS`     | Orígenes, separados por comas, cuyas páginas pueden enviar cambios además del propio servidor.                              | ninguno           |
| `CEIBA_CLIENT_IP_HEADER`    | Cabecera con la dirección del cliente que añade tu proxy (`X-Forwarded-For`). Solo si el servidor está detrás de ese proxy. | la de la conexión |
| `CEIBA_MAX_PASSWORD_CHECKS` | Contraseñas que se comprueban a la vez (D28).                                                                               | una por núcleo    |
| `CEIBA_WEB_DIR`             | Carpeta de la interfaz web ya compilada (`apps/web/dist`), que el servidor sirve en el mismo origen que la API (D31).       | solo la API       |

Un valor no válido detiene el servidor al arrancar con un mensaje que dice qué variable falla.

Para volver a la versión anterior tras una actualización sin restaurar una copia, se detienen todas las instancias y se deshacen, con la misma `CEIBA_DATABASE_URL`, todas las migraciones que la versión anterior no conoce, de la más reciente a la más antigua. Deshacer una migración borra lo escrito en lo que ella añadió (procedimiento en [docs/arquitectura.md](docs/arquitectura.md#actualizar-y-volver-atrás)). Por ejemplo, para volver a la versión anterior a E4-2:

```bash
CEIBA_DATABASE_URL=postgres://… cargo run -p ceiba-server -- undo-migration 22
```

```bash
CEIBA_DATABASE_URL=postgres://… cargo run -p ceiba-server -- undo-migration 21
```

## Interfaz web

La interfaz está en Leptos, en modo CSR (D31), y se compila a WASM con [`trunk`](https://trunkrs.dev):

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo install trunk --locked
```

```bash
(cd apps/web && trunk build --release)
```

Después, arranca el servidor con `CEIBA_WEB_DIR=apps/web/dist` y abre `http://127.0.0.1:8080`. Para desarrollar con recarga automática, `trunk serve` en `apps/web` sirve la interfaz en `http://127.0.0.1:8081` y reenvía `/api/` al servidor.

## Documentación

- [CONTRIBUTING.md](CONTRIBUTING.md) — cómo trabajar en el proyecto: ramas, commits y pull requests.
- [docs/decisiones.md](docs/decisiones.md) — qué se decidió y por qué.
- [docs/arquitectura.md](docs/arquitectura.md) — micro-kernel, módulos hexagonales y plugins.
- [docs/dominio.md](docs/dominio.md) — vocabulario, roles y reglas del negocio.
- [docs/modelo-datos.md](docs/modelo-datos.md) — diagramas entidad-relación.

## Licencia

Ver [LICENSE](LICENSE).
