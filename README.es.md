[English](README.md) · Español

# Ceiba Work

Gestor de proyectos y tareas open source al estilo de Jira, escrito en Rust. Pensado para ser liviano y rápido, con tres formas de uso:

- **Escritorio en modo local**, sin servidor, con los datos en un archivo SQLite.
- **Servidor para equipos**, autoalojado o en la nube, con PostgreSQL y cambios en tiempo real.
- **Navegador**, como cliente del servidor.

Cada servidor aloja cuentas y organizaciones: una persona tiene una sola cuenta en el servidor y trabaja en las organizaciones a las que pertenece. Puede unirse a varias y cambiar de una a otra. Por ahora, solo la primera persona de un servidor puede fundar una organización; crear más llegará con E18-1.

GitHub, inteligencia artificial y correo se integran como plugins.

## Estado

El MVP está completo (sprints S1–S7): un equipo puede completar el recorrido del servidor desde el navegador y una persona puede trabajar en local con SQLite en el escritorio (recorrido a mano en macOS; Linux y Windows están pendientes, D63). Las historias y los sprints están en [docs/user-stories.es.md](docs/user-stories.es.md); el diseño, en `docs/`.

## Instalar el escritorio

[docs/install-desktop.es.md](docs/install-desktop.es.md) explica cómo instalarlo en macOS, Windows y Linux, y por qué macOS y Windows muestran un aviso la primera vez (D94).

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
| `CEIBA_LOG`                 | Nivel de los registros, general y por módulo, como en `RUST_LOG`: `warn,ceiba_http=debug` (D64). Los módulos que no se nombran siguen el nivel general, `info` si no se da. El escritorio también la lee. | `info`            |
| `CEIBA_LOG_FORMAT`          | Formato de los registros: `text`, una línea por evento, o `json`, un objeto JSON por línea para un recolector de registros (D65). El escritorio también la lee. | `text`            |
| `CEIBA_METRICS_TOKEN`       | Token, de al menos 32 caracteres ASCII visibles sin espacios, que tu herramienta de monitoreo envía como `Authorization: Bearer <token>` para leer `/api/v1/metrics` (D65). Un secreto en la nube. | sin métricas      |
| `CEIBA_PLUGINS`             | Plugins que lleva este servidor, separados por comas: `notifications`, `email`, `github`, `mcp` y `ai` (D79). `none` para ninguno. Cada organización elige entre ellos en «Plugins». | todos |
| `CEIBA_SECRET_KEY`          | Clave, de al menos 32 caracteres (`openssl rand -base64 32`), que cifra los tokens de GitHub y la clave de la IA en la base (D74, D76). Guárdala aparte de las copias y no la cambies. Un secreto en la nube. | ni GitHub ni la IA se pueden conectar |
| `CEIBA_GITHUB_SYNC_MINUTES` | Cada cuánto se pregunta a GitHub por cada repositorio, de 1 a 1440 minutos. | `5` |
| `CEIBA_GITHUB_API_URL`      | API de GitHub; para un GitHub Enterprise Server, `https://<host>/api`. | `https://api.github.com` |
| `CEIBA_AI_API_URL`          | API de Claude, para el plugin de IA (D76); los demás proveedores no la usan. Solo para una pasarela propia que hable la misma API. | `https://api.anthropic.com` |
| `CEIBA_SMTP_URL`            | Servidor de correo para los correos (D75): `smtps://usuario:contraseña@host`, o `smtp://…` para `STARTTLS`. Los caracteres especiales de la contraseña van codificados con `%`. Un secreto en la nube. | sin correos |
| `CEIBA_MAIL_FROM`           | De quién vienen los correos: `Ceiba <avisos@example.com>`. Obligatoria con `CEIBA_SMTP_URL`. | ninguno |
| `CEIBA_PUBLIC_URL`          | Dónde abre la gente Ceiba, para los enlaces de los correos: `https://ceiba.example.com`. Obligatoria con `CEIBA_SMTP_URL`. | ninguna |
| `CEIBA_BACKUP_DIR`          | Carpeta en la que el servidor deja cada día una copia de su base (D68).                                                     | sin copias        |
| `CEIBA_BACKUP_KEEP`         | Cuántas copias diarias se conservan.                                                                                        | `7`               |
| `CEIBA_ATTACHMENTS_MAX_MIB` | Cuántos MiB pueden pesar juntos los archivos adjuntos de cada organización (D82).                                           | `1024`            |
| `CEIBA_MAX_OWNED_ORGANIZATIONS` | De cuántas organizaciones puede ser owner una persona para crear otra (D107); con `0`, nadie crea más que la primera. | `5` |

Un valor no válido detiene el servidor al arrancar con un mensaje que dice qué variable falla.

El servidor lee estas variables del entorno; no carga él mismo un archivo `.env`. [`apps/server/.env.example`](apps/server/.env.example) las enumera con valores para tu equipo: cópialo a `apps/server/.env` (git lo ignora) y cárgalo antes de arrancar:

```bash
set -a && . apps/server/.env && set +a && cargo run -p ceiba-server
```

Para copiar la base a mano, con el servidor en marcha o no, y para restaurar una copia en una base nueva y vacía (D68):

```bash
CEIBA_DATABASE_URL=postgres://… cargo run -p ceiba-server -- backup ceiba.backup.gz
CEIBA_DATABASE_URL=postgres://…/nueva cargo run -p ceiba-server -- restore ceiba.backup.gz
```

Para volver a la versión anterior tras una actualización sin restaurar una copia, se detienen todas las instancias y se deshacen, con la misma `CEIBA_DATABASE_URL`, todas las migraciones que la versión anterior no conoce, de la más reciente a la más antigua. Deshacer una migración borra lo escrito en lo que ella añadió (procedimiento en [docs/architecture.es.md](docs/architecture.es.md#actualizar-y-volver-atrás)). Por ejemplo, para volver a la versión anterior a E4-2:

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

La interfaz está en español y en inglés (E13-5).

## Desplegar en la nube

En la nube, la API y la interfaz son dos aplicaciones que se despliegan por separado, cada una con su imagen y su dirección (D59):

| Aplicación     | Imagen                                             | Configuración                                                         | Dirección de ejemplo      |
| -------------- | -------------------------------------------------- | --------------------------------------------------------------------- | ------------------------- |
| API (servidor) | [`apps/server/Dockerfile`](apps/server/Dockerfile) | [`apps/server/.env.example`](apps/server/.env.example), al ejecutarse | `https://api.example.com` |
| Interfaz web   | [`apps/web/Dockerfile`](apps/web/Dockerfile)       | [`apps/web/.env.example`](apps/web/.env.example), al construirse      | `https://app.example.com` |

Las dos imágenes se construyen desde la raíz del repositorio:

```bash
docker build -f apps/server/Dockerfile -t ceiba-server .
```

```bash
docker build -f apps/web/Dockerfile --build-arg CEIBA_API_URL=https://api.example.com -t ceiba-web .
```

Lo que necesita un despliegue:

- **El mismo sitio.** La interfaz y la API van en subdominios del mismo dominio (`app.example.com` y `api.example.com`), las dos con HTTPS. Si no, el navegador no envía la cookie de sesión a la API.
- **La API conoce a la interfaz.** `CEIBA_ALLOWED_ORIGINS=https://app.example.com` en el servidor, para que dé CORS a la interfaz.
- **La interfaz conoce a la API.** `CEIBA_API_URL=https://api.example.com` al construir la interfaz: acaba dentro del WASM, así que cada entorno tiene su propia construcción. La imagen de la interfaz no necesita nada al ejecutarse.
- **La base, con TLS.** Añade `sslmode=verify-full` a `CEIBA_DATABASE_URL`, para que la conexión vaya cifrada y el servidor compruebe el certificado de la base (D60). Si tu proveedor firma con una CA propia (Amazon RDS, Google Cloud SQL), monta su archivo en el contenedor y nómbralo en `sslrootcert`:

  ```text
  postgres://usuario:contraseña@db.example.com:5432/ceiba?sslmode=verify-full&sslrootcert=/etc/ceiba/postgres-ca.pem
  ```

  `CEIBA_DATABASE_URL` es un secreto de la plataforma. Sin `sslmode`, el servidor usa TLS solo si la base lo ofrece y sin comprobar su certificado: basta en una red privada, no por internet.

- **Detrás del balanceador de la plataforma**, `CEIBA_CLIENT_IP_HEADER=X-Forwarded-For` si el balanceador pone esa cabecera, para que los límites de inicio de sesión (D28) vean la dirección de cada cliente.
- **Salud y monitoreo** (D65). Apunta la comprobación de salud de la plataforma a `/api/v1/health/ready`, que responde 200 solo cuando la API llega a su base de datos; un orquestador que reinicia lo que no responde usa `/api/v1/health/live`, que nunca pregunta a la base de datos. Para las métricas, define `CEIBA_METRICS_TOKEN` (un secreto, `openssl rand -hex 32`) y haz que Prometheus, Grafana Agent o el OpenTelemetry Collector lean `/api/v1/metrics` con `Authorization: Bearer <token>`: peticiones, tiempos de respuesta y errores por ruta y estado (`http_server_request_duration_seconds`) y las peticiones que se están atendiendo (`http_server_active_requests`). Cada instancia publica las suyas. Para un recolector de registros, `CEIBA_LOG_FORMAT=json`.

Para probarlo en tu equipo, cada aplicación en su contenedor y en su origen, con el PostgreSQL del repositorio:

```bash
docker compose --profile split up -d --build
```

La interfaz queda en `http://localhost:8081` y la API en `http://localhost:8080`. Servir la interfaz desde el propio servidor, en un solo origen (`CEIBA_WEB_DIR`, D31), sigue funcionando.

### Tu propio servidor

[`deploy/docker-compose.yml`](deploy/docker-compose.yml) lo pone todo en una máquina con Docker (D68): la aplicación, su PostgreSQL, HTTPS con un certificado que Caddy obtiene y renueva, y una copia cada día. Si algo se detiene o la máquina se reinicia, vuelve a arrancar solo. Necesita un dominio que apunte a la máquina y los puertos 80 y 443 abiertos.

```bash
cd deploy
cp .env.example .env    # el dominio, la contraseña de la base y la clave de GitHub y la IA
docker compose up -d --build
```

Las copias diarias están en el volumen `backups`, y se conservan las 7 más nuevas. Están en la misma máquina que la base y no van cifradas, así que cópialas con regularidad a otro lugar seguro:

```bash
docker compose cp app:/var/lib/ceiba/backups ./backups
```

Para hacer una ahora, por ejemplo antes de actualizar (no se borra sola):

```bash
docker compose exec app ceiba-server backup
```

Para restaurar una, en esta máquina o en una nueva. **Sustituye la base entera**, así que haz antes una copia de lo que hay, si todavía funciona:

```bash
docker compose stop app
docker compose exec postgres dropdb -U ceiba ceiba
docker compose exec postgres createdb -U ceiba ceiba
docker compose run --rm app restore /var/lib/ceiba/backups/<archivo>
docker compose up -d
```

En una máquina nueva, arranca primero solo `postgres` (`docker compose up -d postgres`, cuya base nace vacía) y dale el archivo a la orden con `-v "$PWD/backups:/restore:ro"` después de `--rm`; solo lo puede leer su dueño, así que permite leerlo al usuario del contenedor (`chmod a+r`) mientras lo restauras. Usa también la misma `CEIBA_SECRET_KEY`: con otra, hay que volver a conectar GitHub y la IA.

### Despliegue continuo

Cada push a `main` ejecuta [`.github/workflows/cd.yml`](.github/workflows/cd.yml) (D62): las comprobaciones de CI, la imagen etiquetada con el SHA del commit y subida a `ghcr.io`, y su despliegue en la plataforma que nombra `DEPLOY_TARGET`, mediante un script de [`.github/deploy/`](.github/deploy/).

Por defecto es **un solo servicio**: el [`Dockerfile`](Dockerfile) de la raíz lleva el servidor y la interfaz, que el servidor sirve desde su propio origen, así que no necesita dominio propio. Para probarlo:

```bash
docker compose --profile single up -d --build
```

Queda en `http://localhost:8082`, con el PostgreSQL del repositorio.

Para conectar también GitHub o la IA en cualquiera de las dos pruebas, crea antes la clave que cifra sus secretos. Queda en `.env`, que git ignora; no la cambies después:

```bash
grep -qs '^CEIBA_SECRET_KEY=' .env || echo "CEIBA_SECRET_KEY=$(openssl rand -base64 32)" >> .env
```

Con Render, en una instancia gratuita ([`render.sh`](.github/deploy/render.sh)):

1. Un web service del tipo «existing image», `ghcr.io/<propietario>/ceiba:<SHA>`, con las variables `CEIBA_DATABASE_URL` (secreto; con Neon, su conexión directa con `sslmode=verify-full`) y `PORT=8080`. Si el paquete de `ghcr.io` es privado, da a Render una credencial de registro con un token classic de GitHub que solo tenga `read:packages`; cuando ese token caduque, Render no podrá descargar versiones nuevas hasta que lo cambies.
2. En GitHub, en el repositorio (Settings → Secrets and variables → Actions), las variables `DEPLOY_TARGET=render`, `CEIBA_APP_URL` (la dirección del servicio) y `RENDER_SERVICE_ID`, y el secreto `RENDER_API_KEY`. También pueden ir en el entorno `production`, si tu plan de GitHub ofrece entornos para el repositorio.

Render termina HTTPS y reinicia el servicio si se detiene. Una instancia gratuita no tiene un disco que dure, así que no cuentes allí con `CEIBA_BACKUP_DIR`: necesita un disco de pago, o usa las copias del proveedor de la base, o ejecuta `ceiba-server backup` desde otra máquina.

Para dos servicios (D59), pon la variable de repositorio `CEIBA_API_URL` con el origen de la API: `cd.yml` construye entonces `ceiba-server` y `ceiba-web`, y Render necesita un segundo servicio, su id en `RENDER_WEB_SERVICE_ID`, y subdominios de un mismo dominio propio.

## Conectar un asistente de IA

Con el plugin «Conectar por MCP», tu asistente lee, crea, edita, mueve y comenta tareas con tus mismos permisos; no puede borrar nada (E14-7, D73). Necesita el servidor, no el escritorio.

1. El owner o un admin marca «Conectar por MCP» en «Plugins».
2. En «Mi cuenta» → «Conectar por MCP», crea un token y elige si solo puede ver o también cambiar.
3. Ejecuta en tu terminal el comando que aparece, para Claude Code:

   ```bash
   claude mcp add --transport http ceiba https://ceiba.example.com/api/v1/mcp --header "Authorization: Bearer ceiba_…"
   ```

Si ya lo habías conectado desde esa carpeta, por ejemplo con un token que ya no vale, ejecuta antes `claude mcp remove ceiba`: Claude Code no reemplaza un servidor que tenga el mismo nombre.

Cualquier otro asistente que permita añadir un servidor MCP por HTTP con una cabecera funciona con la misma dirección y el mismo token. claude.ai en la web todavía no, porque pide OAuth.

El token actúa como tú: no lo compartas. Dura un año y deja de valer si lo revocas o cambias tu contraseña.

## Conectar GitHub

Con el plugin «GitHub», cada tarea muestra las ramas, los commits y los pull requests que la nombran por su clave, como `APP-12` (E12-1 a E12-3, D74). Solo lee: no cambia nada en GitHub. Funciona en el servidor y en el escritorio.

1. En un servidor, define `CEIBA_SECRET_KEY` y reinícialo. El escritorio no necesita nada.
2. Marca «GitHub» en «Plugins».
3. En el proyecto, abre la pestaña «GitHub», sigue «Crear un token en GitHub» y dale acceso al repositorio. Para los de una organización, elígela como dueña del token.
4. Escribe el repositorio como `dueño/nombre`, pega el token y pulsa «Conectar».

Ceiba pregunta a GitHub cada 5 minutos, o al momento con «Sincronizar ahora». Cuando el token vence, la pestaña lo dice: conecta de nuevo el repositorio con otro.

## Enviar correos

Con el plugin «Correo», lo que alguien no ha leído en la campana en 5 minutos le llega por correo, todo junto (E15-1 a E15-3, D75). Solo en el servidor.

1. Define `CEIBA_SMTP_URL`, `CEIBA_MAIL_FROM` y `CEIBA_PUBLIC_URL` con los datos de tu proveedor de correo. Con `deploy/docker-compose.yml`, van en `deploy/.env` (tienes plantillas ahí); el archivo compose ya se las pasa al servidor.
2. Pruébalo: `ceiba-server test-email tu@ejemplo.com`. Después reinicia el servidor.
3. Marca «Correo» en «Plugins»; trae consigo «Avisos».

Cada persona decide en «Mi cuenta» si recibe correos y en qué idioma.

## Preguntar a la IA

Con el plugin «Asistente de IA», cada proyecto tiene una pestaña «Asistente» para preguntar sobre él, resumirlo y buscar ideas (E14-1 a E14-4, E14-8, D76, D81). En el servidor y en el escritorio.

1. En el servidor, define `CEIBA_SECRET_KEY` si aún no lo está: la clave de la IA se guarda cifrada con ella.
2. Marca «Asistente de IA» en «Plugins».
3. Abre la pestaña en cualquier proyecto, elige el proveedor, pega una clave de API suya ([Claude](https://platform.claude.com/settings/keys), [OpenAI](https://platform.openai.com/api-keys), [Gemini](https://aistudio.google.com/apikey) o [DeepSeek](https://platform.deepseek.com/api_keys)) y elige el modelo. Vale para toda la organización.

Al preguntar, los textos de ese proyecto se envían al proveedor elegido (Anthropic, OpenAI, Google o DeepSeek), y el gasto va a la cuenta de la clave: ponle allí un límite. Con una clave del plan gratuito de Gemini, Google puede usar lo que recibe para mejorar sus productos.

## Copias del escritorio

El escritorio hace una copia cada día que está abierto y conserva las 7 más nuevas, y otra antes de que una actualización cambie tus datos (D70). Están en el mismo disco, así que de vez en cuando guarda una en otro lugar, como una memoria USB: menú **Copias de seguridad → Guardar una copia…**. El mismo menú las restaura, y la aplicación lo ofrece sola si no puede abrir tus datos.

## Documentación

Cada documento está en inglés, con su versión en español al lado (`*.es.md`). Los escenarios Gherkin (`*.feature`) están en español.

- [docs/install-desktop.es.md](docs/install-desktop.es.md) — cómo instalar la aplicación de escritorio, actualizarla y desinstalarla.
- [CONTRIBUTING.es.md](CONTRIBUTING.es.md) — cómo trabajar en el proyecto: ramas, commits y pull requests.
- [docs/decisions.es.md](docs/decisions.es.md) — qué se decidió y por qué.
- [docs/architecture.es.md](docs/architecture.es.md) — micro-kernel, módulos hexagonales y plugins.
- [docs/domain.es.md](docs/domain.es.md) — vocabulario, roles y reglas del negocio.
- [docs/data-model.es.md](docs/data-model.es.md) — diagramas entidad-relación.
- [docs/user-stories.es.md](docs/user-stories.es.md) — historias de usuario, sprints y cuáles están hechas.

## Licencia

Ver [LICENSE](LICENSE).
