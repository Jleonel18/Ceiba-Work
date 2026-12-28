[English](architecture.md) · Español

# Arquitectura de Ceiba Work

Ceiba Work es un gestor de proyectos y tareas open source al estilo de Jira, escrito en Rust. Este documento fija la arquitectura antes de escribir código. El dominio está en [domain.es.md](domain.es.md) y el modelo de datos en [data-model.es.md](data-model.es.md).

## Objetivos que mandan sobre el diseño

1. **Liviano y rápido.** Binarios pequeños, poco consumo de memoria, arranque inmediato.
2. **Tres formas de uso con el mismo núcleo:** escritorio en modo local (sin servidor), escritorio conectado a un servidor, y navegador conectado a un servidor.
3. **Extensible sin tocar el núcleo:** GitHub, IA y correo son plugins; el negocio añadirá más.
4. **Parecido a Jira** en comportamiento, con reglas que el admin del proyecto puede ajustar.

## Vista general

```mermaid
flowchart TB
  subgraph apps[Aplicaciones]
    desktop[Escritorio]
    web[Web WASM]
    server[Servidor HTTP y WebSocket]
  end
  subgraph core[Núcleo: módulos hexagonales]
    identity
    projects
    issues
    workflow
    planning
    search
    insights
    automation
  end
  kernel[Micro-kernel: bus de eventos, registro de plugins, puntos de extensión]
  subgraph plugins[Plugins]
    notifications[Avisos]
    github[GitHub]
    ai[IA]
    email[Correo]
  end
  subgraph adapters[Adaptadores de salida]
    sqlite[SQLite: modo local]
    pg[PostgreSQL: servidor]
  end
  desktop --> core
  server --> core
  web -->|HTTP y WebSocket| server
  core --> kernel
  kernel --> plugins
  adapters -.->|implementan puertos| core
```

Dos ideas se combinan:

- **Micro-kernel a gran escala.** El kernel es mínimo: no sabe qué es una tarea. Solo ofrece el bus de eventos, el registro y ciclo de vida de plugins, los puntos de extensión y tipos compartidos (identificadores, reloj, actor que ejecuta una acción, errores).
- **Hexagonal dentro de cada módulo.** Cada módulo del núcleo es un contexto delimitado con su dominio puro, sus casos de uso y sus puertos. Los adaptadores viven fuera.

## Regla de dependencias

```
dominio  <-  aplicación (casos de uso + puertos)  <-  adaptadores  <-  apps
```

- `domain` no depende de nada externo: ni `sqlx`, ni `axum`, ni `tokio`, ni `serde_json` para lógica. Solo tipos del kernel compartido.
- `application` define los puertos de entrada (casos de uso) y de salida (repositorios, reloj, publicador de eventos).
- Un módulo nunca importa el dominio de otro. Se comunican por **eventos de dominio** o por **puertos de consulta** que el otro módulo expone en su capa de aplicación. El módulo que pregunta declara su propio puerto con lo que necesita, y la raíz de composición lo implementa con el caso de uso de consulta del otro. Por ejemplo, `projects` pregunta si alguien puede crear proyectos en una organización por su puerto `OrganizationAccess`, que se implementa con `CheckOrganizationPermission` de `identity` (D24). Del mismo modo, los módulos que trabajan dentro de un proyecto preguntarán qué puede hacer alguien en él con `CheckProjectPermission` de `projects` (D26). Cuando un módulo necesita un dato de otro para hacer cumplir un invariante de forma atómica, no lo lee en la base del otro: guarda su propia copia, refrescada con los eventos del otro y versionada para que un aviso atrasado no pise uno nuevo, y la comprueba en su propio guardado. Lo que concede a partir de ese dato guarda también la «generación» en que lo concedió, para dejar de valer cuando el otro módulo la cambia aunque la limpieza todavía no haya llegado. Así lo hace `projects` con `OrganizationStanding` y la admisión de cada membresía (D25).
- `ceiba-wiring` (`crates/wiring`) es la raíz de composición compartida para puertos genéricos sobre el almacenamiento, entrega de eventos y el hasher de contraseñas. Solo `apps/*` puede depender de ella; puede depender de módulos, `ceiba-integration` y adaptadores, pero los módulos y adaptadores nunca dependen de la raíz de composición.
- Los plugins solo ven la API pública del kernel y los casos de uso; nunca los repositorios.

## Estructura del workspace (prevista)

```
crates/
  kernel/                 bus de eventos, registro de plugins, puntos de extensión, tipos compartidos
  modules/
    identity/             cuentas, organizaciones, sesiones, código de equipo, tokens personales
    projects/             proyectos, membresías, roles, plantillas, reglas del proyecto
    issues/               tareas, comentarios, tiempo, adjuntos, observadores, historial, cambios en bloque
    workflow/             estados, columnas del tablero, límites
    planning/             sprints, backlog, versiones, hoja de ruta
    plugins/              para qué usa Ceiba la organización y los plugins que eligió (D71)
    search/               lenguaje de consultas, filtros guardados, CSV (D87)
    insights/             actividad e informes
    automation/           reglas disparador-condición-acción
  integration/            puentes entre módulos: puertos de consulta y reacciones a eventos (D30)
  wiring/                 raíz de composición compartida, solo para apps/*: puertos genéricos y entrega de eventos (D63)
  adapters/
    storage-sql/          SQLite (modo local) y PostgreSQL (servidor), mismo esquema lógico
    security/             hash de contraseñas con Argon2id y aleatoriedad del sistema
    http/                 API REST + WebSocket
    github-api/           cliente de la API GraphQL de GitHub (D74)
    ai-providers/         clientes de las API de los proveedores de IA, para el plugin de IA (D76, D81)
    plugin-programs/      los plugins que descarga el escritorio: descarga, firma y conversación (D93)
    smtp/                 cliente SMTP para los correos (D75)
  plugins/
    notifications/  mcp/  github/  ai/  email/
  ui/                     interfaz compartida (WASM)
apps/
  server/                 binario del servidor
  desktop/                app de escritorio
  plugins/                los plugins que descarga el escritorio, un programa cada uno (D93)
  web/                    empaquetado web
```

Cada crate de `modules/` tiene `domain/` y `application/` (con `ports/`). El workspace se crea de forma incremental: un crate aparece cuando lo necesita la primera historia que lo usa. Los escenarios de aceptación de cada módulo viven en su carpeta `tests/features/` (decisión D16).

## Micro-kernel y plugins

### Contrato

Un plugin implementa un contrato único y **serializable** (todo lo que cruza la frontera son DTO, nunca tipos internos):

```rust
pub trait Plugin {
    fn manifest(&self) -> PluginManifest;      // id, versión, permisos que pide, puntos que usa
    fn install(&self, ctx: &InstallContext) -> Result<()>;   // crea su almacenamiento
    fn uninstall(&self, ctx: &InstallContext) -> Result<()>; // purga sus datos
    fn register(&self, registry: &mut ExtensionRegistry);    // se engancha a los puntos de extensión
}
```

### Puntos de extensión

| Punto                                 | Para qué                                          | Quién lo usa                |
| ------------------------------------- | ------------------------------------------------- | --------------------------- |
| Suscriptor de eventos                 | reaccionar a eventos de dominio                   | todos                       |
| Canal de notificación                 | entregar avisos por otro medio                    | correo                      |
| Disparador y acción de automatización | ampliar el motor de reglas                        | GitHub                      |
| Panel de tarea                        | mostrar datos externos en la tarea                | GitHub (ramas, commits, PR) |
| Ruta HTTP                             | recibir webhooks                                  | GitHub                      |
| Trabajo programado                    | sincronización periódica                          | GitHub                      |
| Proveedor de IA                       | generar texto y responder en el chat              | IA                          |
| Almacenamiento propio                 | datos del plugin, aislados por espacio de nombres | todos                       |

Los plugins actúan a través de los mismos casos de uso que la interfaz, con un **actor** propio, así que pasan por los mismos permisos (E3-3).

### Instalación

- **Fase 1 (ahora):** los plugins propios son crates compilados dentro del binario. «Instalar» es activarlos y ejecutar `install`; «desinstalar» es `uninstall` (purga de datos) y desactivarlos. Se instalan por servidor (quien opera el servidor, o el usuario en modo local) y se activan por proyecto (admin del proyecto). Hoy la organización elige los plugins que quiere, en el primer arranque o en la página «Plugins» (E11-4, D71), entre los que lleva el servidor (`CEIBA_PLUGINS`, E11-1), y puede borrar lo que guardó uno que apagó (E11-2, D79); el admin de cada proyecto apaga en él los que no necesita (E11-3, D80); el primero, los avisos, vive en `crates/plugins/notifications` y lo pide todo por su puerto `Core`, que `ceiba-integration` contesta con casos de uso (D72). El segundo, `crates/plugins/mcp`, conecta un asistente de IA por MCP y está hecho igual; no tiene datos ni eventos propios (D73). El tercero, `crates/plugins/github`, pregunta a GitHub cada pocos minutos y guarda su propia copia de lo que nombra cada tarea (D74). El cuarto, `crates/plugins/email`, envía por SMTP lo que no se leyó en la campana, que `notifications` ofrece a cualquier canal (D75). El quinto, `crates/plugins/ai`, pregunta a un modelo sobre un proyecto tal como lo ve la persona, y no puede cambiar nada (D76). El registro, el contrato común `Plugin` y el `install` esperan a que dos plugins repitan algo.
- **Fase 2 (futuro):** carga dinámica de plugins de terceros como componentes WASM, con el mismo contrato. Por eso el contrato es serializable desde el primer día. Antes, en el escritorio, los plugins propios que hablan con el exterior (GitHub e IA) son programas aparte, firmados por Ceiba, que se descargan al elegirlos y se quitan al dejar de usarlos (D91, D93). Solo sustituyen a los adaptadores de `GitHub` y `AiProvider`: `ceiba-wiring` los recibe por `Outside`, que en el servidor es todo lo que va dentro.

## Automatización (cómo funciona y por qué va en el núcleo)

La historia E12-6 pide reglas como «PR fusionado → mover a Hecho». En vez de programar esa regla dentro del plugin de GitHub, el núcleo tiene un motor genérico y GitHub solo aporta piezas:

- Una **regla** pertenece a un proyecto y tiene tres partes: un **disparador** (qué evento la activa), **condiciones** opcionales (filtros sobre la tarea o el evento) y una o más **acciones**.
- El motor escucha el bus de eventos. Cuando llega un evento que coincide con el disparador de una regla activa, evalúa las condiciones y ejecuta las acciones llamando a casos de uso normales del núcleo.
- El núcleo trae disparadores propios (tarea creada, estado cambiado, sprint cerrado) y acciones propias (cambiar estado, asignar, comentar, etiquetar).
- Un plugin registra disparadores y acciones nuevos por el punto de extensión. GitHub registra «PR fusionado», «PR abierto», «rama creada».

Ejemplo: `cuando github.pr_merged` · `si la tarea está en un estado "en curso"` · `entonces cambiar al estado hecho por defecto`.

Ventajas: el mismo motor sirve a cualquier plugin futuro, las reglas se ven y editan en un solo lugar, y desinstalar GitHub solo desactiva las reglas que dependen de sus disparadores. Protecciones: las acciones se ejecutan con un actor «automatización» sujeto a permisos, y un evento causado por una regla lleva su origen para cortar bucles.

Los commits inteligentes (E12-5) no son reglas: el plugin de GitHub los interpreta y llama a los casos de uso a nombre de la cuenta vinculada (E12-8).

## Modos de uso y persistencia

| Modo                 | Dónde corre el núcleo                        | Persistencia    | Cuentas                                          |
| -------------------- | -------------------------------------------- | --------------- | ------------------------------------------------ |
| Escritorio local     | dentro de la app                             | SQLite          | un usuario local, Owner de su única organización |
| Servidor autoalojado | binario `server`                             | PostgreSQL      | cuentas y organizaciones                         |
| Servidor en la nube  | binario `server`                             | PostgreSQL      | cuentas y organizaciones                         |
| Web                  | en el servidor; el navegador solo es cliente | la del servidor | cuentas y organizaciones                         |

El mismo núcleo corre en todos; solo cambia el adaptador que implementa los puertos de repositorio. Por ahora solo hay dos motores: SQLite para el modo local y PostgreSQL para el servidor, sea autoalojado o en la nube. Otros motores se añadirían como adaptadores nuevos sin tocar el núcleo.

Los dos motores comparten el mismo esquema lógico ([data-model.es.md](data-model.es.md)), con migraciones separadas por dialecto. El adaptador evita funciones propias de un solo motor; donde no se puede (tipos JSON, búsqueda de texto), la diferencia queda encerrada en el adaptador.

### Integridad y seguridad de los datos

Comunes a ambos motores:

- **Transacciones:** cada caso de uso se confirma entero o no se aplica; los eventos de cambio se guardan en la misma transacción que el cambio.
- **Restricciones en la base:** claves foráneas, unicidad (`username`, clave de proyecto, número de tarea por proyecto) y valores permitidos, además de los invariantes del dominio.
- **Migraciones versionadas** que se aplican al arrancar; la app no abre una base con un esquema más nuevo que el que conoce.
- **Consultas siempre parametrizadas**, nunca texto concatenado.
- **Historial solo de añadido:** los eventos de cambio no se editan ni se borran.
- **Archivos adjuntos** (D82): su contenido está en la base, con un identificador generado, y el nombre que dio el usuario solo se muestra. Qué es un archivo lo dice su contenido; solo se muestran las imágenes que no ejecutan nada, lo demás se descarga, y ninguna respuesta deja que el navegador ejecute algo de un archivo.
- **Content-Security-Policy** en la interfaz web: solo scripts y estilos de su propio origen, y el de la API para las conexiones (D61).

Propias del modo local (SQLite):

- Claves foráneas activadas y modo WAL, que resiste cortes de luz sin dejar la base a medias.
- Un solo archivo de base por espacio de trabajo, con permisos solo para el usuario del sistema.
- Copias diarias, una antes de cada actualización, y las que se guardan y restauran desde el menú, hechas con `VACUUM INTO`, no copiando el archivo mientras está abierto (D70).
- Tokens de los plugins cifrados en la base con la clave de `ceiba.key`, un archivo junto a ella que solo puede leer su usuario y que ninguna copia incluye (D74).

Propias del servidor (PostgreSQL):

- Conexión con usuario de mínimos privilegios y TLS cuando la base está en otra máquina (D60).
- Secretos de plugins cifrados en reposo con una clave que vive fuera de la base: `CEIBA_SECRET_KEY` (D74).
- La clave del proveedor de IA se sella con `CEIBA_SECRET_KEY`, como los tokens de GitHub, y el modelo no recibe herramientas: no puede cambiar nada (D76).
- Servidor de correo por TLS, con su contraseña solo en `CEIBA_SMTP_URL`, nunca en los registros (D75).
- Copias diarias automáticas (`CEIBA_BACKUP_DIR`) y copia manual (`ceiba-server backup`) de la base, que hace el propio servidor y se restauran con `ceiba-server restore` (E13-4, D68). Los archivos adjuntos están en la base (D82), así que van en las dos.

### Actualizar y volver atrás

Las migraciones se aplican al arrancar y la app no abre una base con un esquema más nuevo que el que conoce, así que **arrancar el binario anterior no deshace una actualización**. Por eso, al actualizar un servidor:

1. Se toma una copia de la base, archivos adjuntos incluidos, justo antes con `ceiba-server backup`, y se comprueba que se puede restaurar, en otra base vacía, con `ceiba-server restore`.
2. Se detienen todas las instancias de la versión anterior antes de arrancar la nueva; nunca conviven dos versiones sobre la misma base.
3. Se arranca la versión nueva, que migra, y se comprueba que atiende.

Si la versión nueva falla después de migrar, hay dos salidas antes que restaurar la copia:

- **Corregir hacia delante:** se arregla y se publica otra versión sobre la misma base. No pierde nada.
- **Deshacer las migraciones:** con todas las instancias detenidas, `ceiba-server undo-migration <número>` deshace la última migración aplicada. Una actualización puede haber aplicado varias, y la versión anterior solo abre la base cuando no queda ninguna que no conozca: se deshacen **todas las posteriores a la última que conoce, una a una, de la más reciente a la más antigua** (por ejemplo, para volver a la versión anterior a E4-2, primero `undo-migration 23`, después `undo-migration 22` y por último `undo-migration 21`). **Deshacer una migración borra lo que se escribió en lo que ella añadió**, que dice su decisión (con `0021`, el asignado, la prioridad, los puntos, las etiquetas y las fechas de cada tarea; con `0023`, las tareas eliminadas, D48); por eso, antes de deshacer, se guarda aparte una copia de esos datos si se quieren conservar. El resto (tareas, cuentas, sesiones, historial) queda como estaba.

  La orden solo deshace una migración que tenga su script inverso en `crates/adapters/storage-sql/rollbacks/<motor>/`, que sea la última aplicada y cuyo contenido sea el que conoce esta versión. El script y el borrado de su fila de `_sqlx_migrations` van en una transacción: o se deshace entera o no cambia nada. En PostgreSQL toma el mismo bloqueo que la migración al arrancar, así que nunca coincide con un servidor que está migrando, y se niega si hay **cualquier otra conexión de cliente** abierta en la base: un servidor de cualquier versión, una consola o una herramienta (también una de otro usuario de la base cuyo tipo no puede ver). Hay que cerrarlas todas antes. Esa comprobación solo ve las conexiones abiertas al empezar: nada impide que se abra una nueva durante la reversión, así que **todas las instancias siguen detenidas hasta que la orden termine**, y solo entonces se arranca la versión anterior. En SQLite se niega si la app tiene el archivo abierto: para deshacer saca la base del modo WAL, cosa que SQLite no permite con otra conexión abierta, y al terminar intenta dejarla otra vez en WAL. La respuesta es siempre la de la reversión: si se deshizo, lo dice aunque no pudiera volver a WAL (la app vuelve a ponerlo al abrir la base); si responde un error, no cambiaron ni las migraciones aplicadas ni sus datos, aunque en SQLite la base puede quedar fuera de WAL hasta que la app la abra.

Restaurar la copia (`ceiba-server restore <archivo>` en una base vacía, con la versión que la hizo o una más nueva, D68) es el último recurso: si la base quedó dañada, si una migración no tiene script inverso o si la orden se niega a deshacerla (por ejemplo, porque lo aplicado no es lo que conoce esta versión) y no hay una corrección hacia delante a tiempo. Pierde todo lo escrito después de tomarla, incluidos cambios de seguridad. Tras restaurar se revisan las sesiones abiertas, se cierran las que no deban seguir y se pide un cambio de contraseña a las cuentas que la cambiaron después de la copia (D21). Cada decisión que añade una migración dice en su apartado de despliegue si tiene algún cuidado propio y si se puede deshacer (por ejemplo D21 con `0005_credential_version` y D45 con `0021_issue_fields`). Una migración nueva lleva su script inverso, con una prueba que compara el esquema deshecho con el de la versión anterior en los dos motores, salvo que su decisión explique por qué no puede tenerlo.

En el modo local la propia aplicación hace esa copia antes de migrar, y sin ella no migra (D70).

### Búsqueda

El texto JQL (en español o inglés) se compila a un árbol de consulta canónico, independiente del idioma. El dominio evalúa ese árbol sobre las tareas del proyecto, que lee por un puerto (`SearchableIssues`); no se traduce a SQL, así que los dos motores responden lo mismo (D87). Los filtros guardados almacenan el árbol, así que un filtro escrito en español se muestra en inglés a quien use la interfaz en inglés.

### Tiempo real

El servidor publica los eventos de dominio por WebSocket. El cliente aplica sus cambios de forma optimista y los confirma o revierte al llegar la respuesta. Cada tarea lleva un número de revisión: si el cliente envía un cambio sobre una revisión vieja, el servidor no fusiona nada y lo rechaza con `changed_meanwhile`. El cliente relee la tarea y concilia el formulario: un campo que la persona no tocó toma el valor nuevo, uno que escribió conserva lo escrito, y la persona vuelve a guardar desde la revisión nueva (D45). El orden por arrastre usa un rango fraccionario, que permite insertar entre dos tarjetas sin renumerar las demás.

## Interfaz

Una sola interfaz en Rust compilada a WASM, usada en el navegador y dentro de la ventana de escritorio. La interfaz habla con un puerto `Gateway` cuyo adaptador es HTTP (+ WebSocket para el tiempo real) en todos los casos: en la web y en el escritorio conectado llama a la API del servidor; en el escritorio local llama a la misma API, ejecutada dentro de la aplicación sobre SQLite y alcanzada por un protocolo propio de Tauri, sin puerto de red (D63). La compilación de escritorio deja `CEIBA_API_URL` sin definir, así que la interfaz y la API comparten el origen de la ventana.

**Decidido: Tauri 2 para el escritorio y Leptos, en modo CSR, para la interfaz (D31).** Tauri no empaqueta un navegador: usa el webview que ya trae el sistema operativo, por lo que el instalador y la memoria son una fracción de lo que pesa una app Electron. El núcleo corre nativo, no en el webview.

**En la web, dos formas de servirla (D31, D59).** El servidor puede servir él mismo los archivos estáticos de la interfaz, en el mismo origen que la API (`CEIBA_WEB_DIR`). En la nube, la interfaz y la API se despliegan por separado, cada una con su imagen (`apps/web/Dockerfile`, `apps/server/Dockerfile`) y su dirección en el mismo sitio (`app.example.com`, `api.example.com`): la interfaz se construye con el origen de la API (`CEIBA_API_URL`) y el servidor da CORS a esa interfaz (`CEIBA_ALLOWED_ORIGINS`).

**Objetivos de peso** (son metas, no una condición para usar Tauri):

- instalador de escritorio ≤ 15 MB;
- binario del servidor ≤ 25 MB;
- arranque en frío del escritorio < 1 s.

Mediciones de las partes 4 y 6 (macOS arm64): el binario `ceiba-desktop` en release, después de las correcciones de la revisión, ocupa 20.771.488 bytes antes de retirar símbolos y 15.656.648 bytes después de `strip -S -x`; 480.896 de esos bytes (332.032 sin símbolos) son `tauri-plugin-dialog`, que se mantiene para el diálogo de error al arrancar (D63). Una reconstrucción limpia de release del paquete `ceiba-desktop` tardó 17,76 segundos con las dependencias ya en caché. El DMG sin firmar anterior, construido con el icono provisional, ocupó 9.367.292 bytes. En la iteración 2 se volvió a construir el DMG sin firmar con `(cd apps/desktop && cargo tauri build --config tauri.bundle.conf.json --bundles dmg --no-sign)` y se midió el 2026-12-14: 9.388.510 bytes (por debajo de la meta de 15 MB). Desde el lanzamiento del ejecutable empaquetado hasta la primera petición API de la interfaz cargada pasaron 0,824, 0,323 y 0,311 segundos en tres arranques de procesos nuevos; el primero quedó por debajo de la meta de 1 s. Estos arranques anteriores se midieron en una misma sesión de macOS, no después de reiniciar el sistema operativo, y en la iteración 2 no se obtuvieron nuevos tiempos de arranque en frío.

## Inteligencia artificial

El plugin de IA define un puerto `AiProvider` (comprobar una clave, contestar con el proyecto a la vista; D76). Adaptadores:

- **Ahora:** proveedor con la API key propia de cada organización (E14-2): Claude, OpenAI, Gemini o DeepSeek (E14-8, D81), en `crates/adapters/ai-providers`.
- **Futuro:** servicio de IA gestionado por Ceiba (E14-6), que es la línea de negocio prevista. Será otro adaptador del mismo puerto; la facturación vive en ese servicio, no en el núcleo.

El chat integrado (E14-4) consulta el proyecto con los permisos del usuario que pregunta. Los agentes externos (E14-5) entran por la API pública con el token de una cuenta de servicio, que es una cuenta normal con membresías y rol.

## Seguridad

- Contraseñas con Argon2id. Sesiones opacas guardadas en el servidor (solo su hash), con 30 días de vigencia y revocables; cambiar la contraseña revoca las demás sesiones.
- Tokens guardados como hash, con alcance limitado: hoy los personales, de una persona en una organización, que solo dejan ver o también cambiar (E1-12, D73).
- Autorización en la capa de aplicación: cada caso de uso recibe el actor y la organización, y comprueba el rol del actor en ella (`OrganizationRole::allows`) antes de tocar el dominio.
- Webhooks de GitHub verificados por firma HMAC y deduplicados por identificador de entrega.
- El servidor se coloca detrás de un proxy que termina HTTPS: el de la plataforma, o Caddy en `deploy/docker-compose.yml` (E13-4, D68).

## Decisiones tomadas

| #  | Decisión                                                                                                                        |
| -- | ------------------------------------------------------------------------------------------------------------------------------- |
| 1  | Plugins propios compilados con contrato serializable; WASM de terceros más adelante.                                            |
| 2  | Una interfaz WASM para web y escritorio; Tauri 2 en escritorio, Leptos en modo CSR para la interfaz (D31).                      |
| 3  | SQLite en modo local; PostgreSQL en el servidor, autoalojado o en la nube.                                                      |
| 4  | El navegador es solo cliente del servidor; el modo local existe solo en escritorio.                                             |
| 5  | El owner y los admins de una organización pueden administrar cualquier proyecto de ella.                                        |
| 6  | Motor de automatización genérico en el núcleo; los plugins aportan disparadores y acciones.                                     |
| 7  | Un flujo por proyecto con transiciones libres; valores por defecto simples y reglas ajustables por el admin del proyecto.       |
| 8  | IA con API key propia hoy; servicio gestionado de Ceiba como adaptador futuro.                                                  |
| 9  | Inicio de sesión por nombre de usuario; el correo es obligatorio.                                                               |
| 10 | Cuentas globales en el servidor y organizaciones con Owner, Admin y Member; el servidor no tiene roles en la aplicación (D22).  |
| 11 | MVP en el servidor desde el navegador, repartido en siete sprints; el modo local va después (D23).                              |
| 12 | En la nube, la API y la interfaz web se despliegan por separado, en el mismo sitio (D59).                                       |
| 13 | El modo local ejecuta la API del servidor dentro del escritorio, sobre SQLite, con una cuenta local que no inicia sesión (D63). |
| 14 | Registros con `tracing`, filtrados por `CEIBA_LOG`; errores como problem details de la RFC 9457 con identificador de petición (D64). |
| 15 | Registros en JSON con `CEIBA_LOG_FORMAT`, sondas de vida y de disponibilidad, y métricas de Prometheus tras un token (D65). |
