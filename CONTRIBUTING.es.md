[English](CONTRIBUTING.md) · Español

# Cómo contribuir a Ceiba Work

Guía para quien se suma al equipo. Antes de escribir código, lee en este orden:

1. [docs/decisions.es.md](docs/decisions.es.md) — qué se decidió y por qué.
2. [docs/architecture.es.md](docs/architecture.es.md) — cómo está organizado el sistema.
3. [docs/domain.es.md](docs/domain.es.md) — el vocabulario y las reglas del negocio.
4. [docs/data-model.es.md](docs/data-model.es.md) — las tablas.

Las historias de usuario están en Notion, página «Historias de Usuario». Cada una tiene un ID (`E4-1`) que se usa en ramas, commits y pull requests.

## Ramas

| Rama                         | Para qué                                                                 | Quién escribe en ella                                            |
| ---------------------------- | ------------------------------------------------------------------------ | ---------------------------------------------------------------- |
| `main`                       | Lo publicado y estable. Cada commit es una versión entregable.           | Nadie directamente; solo recibe `develop` al cerrar una entrega. |
| `develop`                    | Integración del trabajo terminado del sprint.                            | Nadie directamente; solo recibe pull requests.                   |
| `feature/<ID>-<descripcion>` | Una historia de usuario.                                                 | Quien toma la historia.                                          |
| `fix/<descripcion>`          | Corrección de un error que está en `develop`.                            | Quien lo corrige.                                                |
| `docs/<descripcion>`         | Solo documentación.                                                      | Quien la escribe.                                                |
| `chore/<descripcion>`        | Tareas técnicas sin historia: configuración, dependencias, CI.           | Quien la hace.                                                   |
| `hotfix/<descripcion>`       | Error urgente en `main`. Sale de `main` y vuelve a `main` y a `develop`. | Quien lo corrige.                                                |

Las ramas de trabajo siempre salen de `develop` y vuelven a `develop`. Nombres en minúsculas y con guiones: `feature/E4-1-crear-tareas`.

```mermaid
gitGraph
  commit id: "inicial"
  branch develop
  checkout develop
  branch feature/E4-1-crear-tareas
  commit id: "agregado Issue"
  commit id: "caso de uso"
  checkout develop
  merge feature/E4-1-crear-tareas
  branch feature/E4-3-cambiar-estado
  commit id: "transiciones"
  checkout develop
  merge feature/E4-3-cambiar-estado
  checkout main
  merge develop tag: "v0.1.0"
```

## Paso a paso para una historia

Actualiza `develop` y crea tu rama desde ahí:

```bash
git switch develop
```

```bash
git pull
```

```bash
git switch -c feature/E4-1-crear-tareas
```

Trabaja y haz commits pequeños. Cuando termines, sube la rama:

```bash
git push -u origin feature/E4-1-crear-tareas
```

Abre un pull request **hacia `develop`** (no hacia `main`). Si `develop` avanzó mientras trabajabas, tráelo a tu rama antes de pedir revisión:

```bash
git merge develop
```

Después de que se fusione el pull request, borra la rama.

## Metodología: BDD

Cada historia sigue tres pasos, en iteraciones pequeñas que se revisan antes de continuar (decisión D16):

1. **Escenarios.** Se escriben en Gherkin, en español, en `crates/modules/<módulo>/tests/features/<ID>-<descripcion>.feature`, con el ID de la historia como etiqueta (`@E1-1`).
2. **Rojo.** Se escriben las definiciones de pasos contra los casos de uso y se comprueba que fallan.
3. **Verde.** Se escribe el código mínimo que hace pasar los escenarios.

Para ejecutar los escenarios de un módulo:

```bash
cargo test -p ceiba-identity --test bdd
```

Lo que una historia añade fuera de un módulo sigue la misma nomenclatura en la carpeta `tests/features/` de su crate. Los escenarios de la API viven en `crates/adapters/http/tests/features/` y se ejecutan contra la API real con adaptadores en memoria (decisión D27):

```bash
cargo test -p ceiba-http --test bdd
```

## Pruebas de humo y trazabilidad

Lo que los escenarios no ven (que la página no se desplace de lado en un teléfono, arrastrar con el ratón o con el dedo, el servidor real sobre PostgreSQL) lo comprueban las pruebas de humo de `apps/web/smoke/`, con Playwright, sobre la interfaz ya construida (decisiones D34 y D58). Las pruebas que usan el servidor fundan su propia organización, así que cada una necesita una base nueva y vacía:

```bash
(cd apps/web && trunk build)
```

```bash
CEIBA_DATABASE_URL=postgres://ceiba:ceiba@localhost:54329/<base nueva> CEIBA_LISTEN=127.0.0.1:8080 \
  CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
```

```bash
node apps/web/smoke/mvp.js <carpeta para las capturas>
```

La prueba del modo local arranca su propio proceso, limitado a loopback, y un espacio SQLite nuevo para cada pasada; no necesita servidor ni PostgreSQL:

```bash
cargo build -p ceiba-wiring --example local_desktop
```

```bash
node apps/web/smoke/local.js <carpeta para las capturas>
```

| Prueba       | Qué recorre                                                                                                                                     |
| ------------ | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `mvp.js`     | El MVP solo por la interfaz, en español e inglés, en ordenador y teléfono; las preguntas para empezar (E11-4), fundar y la segunda persona, solo en español y en ordenador (E13-3). |
| `local.js`   | El modo local del escritorio: las preguntas para empezar y el primer arranque, proyecto, tareas, sprint, arrastre, rutas solo del servidor, persistencia al reiniciar el proceso, el `X-Request-Id` de cada respuesta y un fallo forzado seguido desde la pantalla hasta los registros, en español e inglés (E13-1, D64). |
| `downloads.js` | Los plugins que descarga el escritorio, en la página «Plugins» del modo local: la descarga, una que falla, una que no es de Ceiba y una que falta tras actualizar, en computadora y teléfono (E11-5, D93). Se arranca como `local.js`, y simula los programas de los plugins. |
| `cuentas.js` | Cuentas, organización, miembros y código del proyecto (E1, E3, E13-5).                                                                          |
| `issues.js`  | Crear, mover, comentar, observar y eliminar tareas (E4).                                                                                        |
| `board.js`   | El tablero: columnas, tarjetas arrastradas, sprints (E5-1, E5-4, E6-1).                                                                         |
| `sprints.js` | Planificar, iniciar y cerrar un sprint, con la reacción que mueve lo pendiente (E6-2, E6-3).                                                    |
| `backlog.js` | Ordenar el backlog (E6-4).                                                                                                                      |
| `timeline.js` | El cronograma: mover, estirar y dibujar barras con el ratón, el teclado y el dedo, y los tres detalles, en computadora y teléfono (E7-3). |
| `dependencies.js` | Qué bloquea a cada tarea: el formulario, la tarjeta, el panel, el historial y las flechas del cronograma, en computadora y teléfono (E4-9). |
| `attachments.js` | Los archivos de una tarea: la vista previa, la descarga con su nombre, lo que nunca se muestra, el límite y quitarlos, en computadora y teléfono (E4-6). |
| `versions.js` | Crear, editar y publicar versiones, la de cada tarea y la reacción que mueve lo abierto, en computadora y teléfono (E7-1). |
| `release-notes.js` | Las notas de versión: un borrador y una versión publicada, copiarlas en Markdown y un navegador que no deja, en computadora y teléfono (E7-2). |
| `rules.js` | Las reglas de un proyecto: eliminar con subtareas, dos sprints activos en el tablero y una publicación que se impide, en escritorio y teléfono (E2-6). |
| `search.js` | La lista de un proyecto: buscar, un filtro compartido y sus columnas, cambiar y eliminar varias tareas, y exportar e importar CSV, en escritorio y teléfono (E8-1 a E8-5). |
| `plugins.js` | Los plugins que lleva un servidor, y borrar lo que guardó uno apagado, y los de cada proyecto, en computadora y teléfono (E11-1, E11-2, E11-3). Arranca el servidor con `CEIBA_PLUGINS=notifications,email,github,mcp`. |
| `avisos.js`  | El plugin de avisos: la campana, su menú y abrir la tarea, en computadora y teléfono (E9-1, E9-2).                                              |
| `mcp.js`     | Conectar un asistente de IA: el token desde «Mi cuenta», el asistente usándolo y revocarlo, en computadora y teléfono (E1-12, E14-7).           |
| `github.js`  | El plugin de GitHub: conectar un repositorio, lo que muestra la tarea, un token que deja de valer y desconectar, en computadora y teléfono (E12-1 a E12-3). Hace él mismo de GitHub: su comentario inicial tiene las dos variables que necesita el servidor. |
| `correo.js`  | El plugin de correo: lo no leído sale por correo, su enlace abre la tarea, y «Mi cuenta» decide si llega y en qué idioma, en computadora y teléfono (E15-1 a E15-3). Hace él mismo de servidor de correo: su comentario inicial tiene las variables. |
| `ai.js`      | El plugin de IA: conectarla, un resumen, ideas que se vuelven tareas, resumir una tarea desde su panel, un proveedor que falla y desconectar, en computadora y teléfono (E14-1 a E14-4). Hace él mismo de proveedor: su comentario inicial tiene las dos variables que necesita el servidor. |

`mvp.js` también recorre el MVP con la interfaz y la API desplegadas por separado, cada una en su origen (D59): arráncalas con `docker compose --profile split up -d --build` y ejecútala con `CEIBA_SMOKE_BASE=http://localhost:8081`.

Cada prueba de humo cuenta como error de la página cualquier cosa que rechace la Content-Security-Policy de la interfaz (D61): un atributo `style` o un script dentro de la página la hacen fallar. Por lo mismo, esperan a la página con `until` (`apps/web/smoke/until.js`) en lugar de `page.waitForFunction`, que evalúa su condición como texto y la política la rechaza.

Todavía no corren en CI. Lo que sí corre con `cargo test --workspace` es la prueba de trazabilidad (`apps/web/tests/mvp_traceability.rs`): cubre las historias del MVP de S1 a S7 (D23) y falla si una historia no tiene escenarios con su etiqueta en un módulo, en la API o en la interfaz, o una prueba de humo que diga que la recorre en la línea `// Covers:` de su comentario inicial. Al añadir una historia del MVP, añade sus escenarios en cada capa y su ID en la línea `// Covers:` de la prueba de humo que la recorre.

## Commits

Formato [Conventional Commits](https://www.conventionalcommits.org/), en inglés, con el ID de la historia al final:

```
feat(issues): create issue aggregate (E4-1)
fix(workflow): reject deleting a status with issues (E5-1)
docs: explain branching model
```

Tipos: `feat`, `fix`, `docs`, `refactor`, `test`, `chore`. El ámbito entre paréntesis es el módulo (`issues`, `projects`, `kernel`…).

## Pull requests

- Uno por historia. Si la historia es grande, divídela en varios pull requests que tengan sentido por separado.
- El título sigue el formato de los commits. La descripción dice qué historia resuelve y cómo probarlo.
- Al menos una persona distinta del autor lo revisa antes de fusionar.
- Si el cambio contradice un documento de `docs/`, el mismo pull request actualiza el documento.
- Un cambio en un documento actualiza su versión en inglés (`<nombre>.md`) y en español (`<nombre>.es.md`) en el mismo pull request, con el mismo contenido.

## Reglas de arquitectura que revisa quien revisa

- El dominio no importa nada de entrada/salida (base de datos, HTTP, sistema de archivos).
- Un módulo no importa el dominio de otro; se comunican por eventos o por puertos de consulta.
- Los permisos se comprueban en el caso de uso, no en la interfaz.
- Toda función nueva funciona en SQLite y en PostgreSQL.
- Todo cambio de estado emite un evento de dominio.
- Se usan los términos de [docs/domain.es.md](docs/domain.es.md), sin sinónimos.

El detalle está en [docs/architecture.es.md](docs/architecture.es.md).

## Cambiar una decisión

Las decisiones de [docs/decisions.es.md](docs/decisions.es.md) no son intocables, pero no se cambian en silencio. Para cambiar una, abre un pull request que edite ese documento explicando el motivo, y espera el acuerdo del equipo antes de tocar el código.

## Integración continua

En cada pull request hacia `develop`, y otra vez cuando se fusiona, GitHub Actions ejecuta [`.github/workflows/ci.yml`](.github/workflows/ci.yml): `cargo fmt --check`, `cargo clippy` con `-D warnings` y `cargo test --workspace`, con un PostgreSQL de servicio para que también corran las pruebas de ese motor. También ejecuta `cargo audit`, que falla si una dependencia tiene una vulnerabilidad conocida; las excepciones, cada una con su motivo, están en [`.cargo/audit.toml`](.cargo/audit.toml). Un pull request no debería fusionarse con el pipeline en rojo. También se puede lanzar a mano desde la pestaña «Actions». CodeRabbit sigue revisando los pull requests hacia `develop` como antes ([`.coderabbit.yaml`](.coderabbit.yaml)).

Cada push a `main` ejecuta [`.github/workflows/cd.yml`](.github/workflows/cd.yml): las mismas comprobaciones, después las imágenes etiquetadas con el SHA del commit y su despliegue (D62, README «Despliegue continuo»).

Para compilar el workspace con Tauri 2 en Linux, instala antes `libwebkit2gtk-4.1-dev`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev` y `librsvg2-dev` (los [requisitos oficiales de Tauri](https://v2.tauri.app/start/prerequisites)).

La aplicación de escritorio (`apps/desktop`, D63) lee la interfaz del disco al arrancar, así que compílala antes. Una compilación de depuración encuentra `apps/web/dist` sola; cualquier otra toma la carpeta de `CEIBA_DESKTOP_WEB_DIR`:

```bash
(cd apps/web && trunk build --release)
```

```bash
cargo run -p ceiba-desktop
```

El instalador lleva la interfaz como recurso, que se añade solo al empaquetar (`apps/desktop/tauri.bundle.conf.json`), así que compilar el workspace nunca necesita `apps/web/dist`. Se genera con la [CLI de Tauri](https://v2.tauri.app/reference/cli/), cada uno en su sistema: `dmg` en macOS, `nsis` en Windows y `deb,rpm` en Linux:

```bash
(cd apps/desktop && cargo tauri build --config tauri.bundle.conf.json --bundles dmg --no-sign)
```

GitHub Actions los genera, los instala y los prueba en los tres sistemas en cada push que cambia `apps/desktop` o los plugins que descarga ([`installers.yml`](.github/workflows/installers.yml), D92), y los deja en los artefactos de la ejecución. Para probar uno ya instalado en tu equipo, en Linux:

```bash
CEIBA_TEST_INSTALLED_APP=/usr/bin/ceiba-desktop CEIBA_TEST_INSTALLERS=target/release/bundle/deb cargo test -p ceiba-desktop --test installed
```

Para publicar una versión, sube antes la `version` del `Cargo.toml` raíz y crea en `main` la etiqueta `v<versión>`: los instaladores y los programas de los plugins quedan en un borrador de la versión en GitHub, que publica una persona. La etiqueta no pasa sin la clave de los plugins.

### La clave de los plugins

El escritorio descarga GitHub y la IA como programas aparte, y solo ejecuta los firmados con la clave de Ceiba (D93). Quien publica la crea una vez, en su propio equipo:

```bash
cargo run -p ceiba-plugin-programs --example sign_programs -- new-key ceiba-plugins.key
```

Muestra la clave pública, que va en `crates/adapters/plugin-programs/ceiba-plugins.pub` con un pull request. El contenido de `ceiba-plugins.key` es la privada: guárdala en GitHub como el secreto `CEIBA_PLUGIN_SIGNING_KEY` y conserva una copia en un sitio seguro, fuera del repositorio. Quien la tenga puede hacer que la aplicación ejecute cualquier programa. Si se pierde, o la consigue otra persona, crea otra: solo la usarán las versiones de la aplicación publicadas desde entonces.

Para probarlos sin publicar, compila la aplicación con una clave tuya y dile dónde están los programas:

```bash
export CEIBA_PLUGIN_KEY="$(cargo run -q -p ceiba-plugin-programs --example sign_programs -- new-key /tmp/plugins.key)"
export CEIBA_PLUGIN_SIGNING_KEY="$(cat /tmp/plugins.key)"
```

Después compílalos con `cargo build --release -p ceiba-plugin-apps`, copia cada uno con el nombre de su sistema y fírmalo, como hace [`installers.yml`](.github/workflows/installers.yml), y abre la aplicación con `CEIBA_PLUGINS_URL=file:///la/carpeta/`.

## El escritorio, a mano

Instala el instalador de tu sistema y comprueba lo siguiente:

1. **Instalación y apertura.** Copia la aplicación del instalador a la carpeta habitual de aplicaciones y ábrela. En macOS la aplicación no está firmada, así que la primera vez Gatekeeper la rechaza: ábrela con clic derecho → Abrir, o permítela en Ajustes del Sistema → Privacidad y seguridad → Abrir igualmente. En Windows, SmartScreen avisa: Más información → Ejecutar de todas formas. Resultado esperado: aparece la ventana del escritorio sin pedir la dirección de un servidor ni iniciar sesión.
2. **Primer arranque.** Escribe un nombre de organización y un nombre de usuario. Resultado esperado: se abre el espacio local y aparece la lista vacía de proyectos; no se piden correo, contraseña ni configuración de cuenta.
3. **Trabajo en un proyecto.** Crea un proyecto Scrum, dos tareas y un sprint; planifica una tarea, inicia el sprint y arrastra su tarjeta a «En curso». Resultado esperado: aparecen el proyecto, las tareas y el sprint, y la tarjeta queda en la columna de destino.
4. **Idioma.** Cambia el idioma de la interfaz. Resultado esperado: cambian los textos sin perder el proyecto abierto ni sus datos.
5. **Reinicio.** Cierra la aplicación de escritorio y vuelve a abrirla. Resultado esperado: siguen el proyecto, las tareas, el sprint y la tarjeta movida, y no vuelve el formulario del primer arranque.
6. **Archivo SQLite.** Abre la carpeta de datos de la aplicación, con el nombre de su identificador `org.ceibawork.desktop`: `~/Library/Application Support/org.ceibawork.desktop` en macOS, `~/.local/share/org.ceibawork.desktop` en Linux y `%APPDATA%\org.ceibawork.desktop` en Windows. Comprueba que allí está `ceiba.db` (su estructura está en [el modelo de datos](docs/data-model.es.md)). Resultado esperado: la base del espacio local está en ese archivo, no en una base de datos de servidor.
7. **Uso sin conexión.** Apaga el wifi y abre el proyecto; crea o mueve una tarea. Resultado esperado: el espacio local sigue funcionando sin conexión de red.
8. **Modo de una persona.** Busca pantallas de cuenta, organización, inicio de sesión, miembros del proyecto y códigos para unirse. Resultado esperado: no se ofrecen; el espacio de trabajo es local a su propietario.
9. **Plugins.** En la página «Plugins», elige GitHub y guarda. Resultado esperado: dice que se está descargando y, al terminar, la pestaña «GitHub» de un proyecto conecta un repositorio. Sin conexión, dice que no se pudo descargar y ofrece reintentar. Al quitarlo y guardar, su programa desaparece de la carpeta `plugins` de los datos.
10. **Copias.** Desde el menú «Copias de seguridad», guarda una copia, cambia algo y restáurala. Después cierra la aplicación, sustituye el contenido de `ceiba.db` por cualquier texto (en un espacio de prueba) y ábrela. Resultado esperado: al restaurar, la aplicación se reinicia con lo que tenía la copia, y lo que había queda en `backups` como `ceiba-before-restore-…`; con el archivo dañado, ofrece restaurar una copia y lo recupera. En macOS, copiar y pegar con el teclado siguen funcionando.

## Pendiente de acordar

- Protección de las ramas `main` y `develop`.
