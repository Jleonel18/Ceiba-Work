[English](data-model.md) · Español

# Modelo de datos de Ceiba Work

Esquema lógico único para los dos motores: SQLite en modo local y PostgreSQL en el servidor (autoalojado o en la nube). El dominio que lo origina está en [domain.es.md](domain.es.md).

Los tipos del diagrama son lógicos. En PostgreSQL `uuid`, `json` y `timestamp` son tipos nativos (`uuid`, `jsonb`, `timestamptz`); en SQLite se guardan como texto con el mismo formato.

Convenciones: identificadores UUID v7 generados por la aplicación (así un proyecto local se sube al servidor sin renumerar), fechas en UTC, secretos solo como hash.

Todas las tablas llevan `created_at` y `updated_at`, que pone la aplicación con su reloj, no la base. Los diagramas no las repiten. En SQLite las fechas son texto con milisegundos (`2026-11-10T15:00:00.000Z`), que ordena igual como texto que como fecha.

Las tablas se crean por pasos: cada migración añade solo las columnas que usa la historia que la introduce. Los diagramas muestran el esquema previsto; lo que existe hoy está en `crates/adapters/storage-sql/migrations/`.

## Identidad, proyectos, flujo y planificación

```mermaid
erDiagram
  ACCOUNT ||--o{ SESSION : abre
  ACCOUNT ||--o{ PASSWORD_RESET : restablece
  ACCOUNT ||--o{ KNOWN_DEVICE : reconoce
  ACCOUNT ||--o{ ACCESS_TOKEN : crea
  ACCOUNT ||--o{ API_TOKEN : emite
  ACCOUNT ||--o{ MEMBERSHIP : tiene
  PROJECT ||--|{ MEMBERSHIP : incluye
  PROJECT ||--o{ PROJECT_REMOVAL : recuerda
  PROJECT ||--|{ PROJECT_KEY : conserva
  PROJECT ||--|{ STATUS : define
  PROJECT ||--|| WORKFLOW : sigue
  WORKFLOW ||--|{ STATUS : define
  PROJECT ||--o{ BOARD_COLUMN : muestra
  BOARD_COLUMN ||--|{ STATUS : agrupa
  PROJECT ||--o{ SPRINT : planifica
  PROJECT ||--o{ VERSION : publica
  PROJECT ||--o{ AUTOMATION_RULE : automatiza
  PROJECT ||--o{ SAVED_FILTER : agrupa
  ACCOUNT ||--o{ SAVED_FILTER : guarda
  ORGANIZATION ||--|{ ORGANIZATION_MEMBER : incluye
  ACCOUNT ||--o{ ORGANIZATION_MEMBER : pertenece
  ORGANIZATION ||--o| OWNERSHIP_TRANSFER : ofrece
  ORGANIZATION ||--o{ PROJECT : contiene
  ORGANIZATION {
    uuid id PK
    string name
    string team_code UK
    int revision
  }
  ORGANIZATION_MEMBER {
    uuid organization_id PK, FK
    uuid account_id PK, FK
    string role "owner, admin o member"
    datetime expelled_at "null si no está expulsado"
    datetime left_at "null salvo que saliera por su cuenta"
    int admission_revision "revision del periodo actual"
    int revision
  }
  OWNERSHIP_TRANSFER {
    uuid organization_id PK, FK
    uuid id UK
    uuid offered_by FK
    uuid recipient FK
    int recipient_admission
    int recipient_credentials
    timestamp offered_at
    timestamp expires_at
  }
  ACCOUNT {
    uuid id PK
    string username UK
    string display_name
    string email UK
    string password_hash
    int credential_version
    string kind "person o service"
    bool active
  }
  SESSION {
    uuid id PK
    uuid account_id FK
    string token_hash UK
    string device "opcional"
    int credential_version
    timestamp expires_at
    timestamp revoked_at "opcional"
  }
  PASSWORD_RESET {
    uuid id PK
    uuid account_id FK
    string token_hash UK
    uuid issued_by FK
    int credential_version
    timestamp expires_at
    timestamp used_at "opcional"
  }
  KNOWN_DEVICE {
    uuid id PK
    uuid account_id FK
    string token_hash UK
    int failures "opcional"
    timestamp last_attempt_at "opcional"
    timestamp locked_until "opcional"
    timestamp last_used_at
  }
  LOGIN_ATTEMPT {
    string username PK
    int failures
    timestamp last_attempt_at
    timestamp locked_until "opcional"
  }
  ACCESS_TOKEN {
    uuid id PK
    uuid account_id FK
    uuid organization_id FK
    string name
    string access "read or write"
    string token_hash UK
    int credential_version
    timestamp created_at
    timestamp expires_at
    timestamp revoked_at "opcional"
  }
  API_TOKEN {
    uuid id PK
    uuid account_id FK
    string token_hash UK
    string scopes
  }
  PROJECT {
    uuid id PK
    uuid organization_id FK, UK "unica con key"
    string key UK "unica en la organizacion"
    string name
    string template "scrum, kanban o bugs"
    string code UK "unico en el servidor"
    text description
    string board_mode "sprint o kanban"
    int members_revision
    uuid done_status_id FK
    bool parallel_sprints "no por defecto"
    bool delete_with_subtasks "sí por defecto"
    bool release_with_open_issues "sí por defecto"
    int revision
  }
  PROJECT_KEY {
    uuid organization_id PK, FK
    string key PK
    uuid project_id FK
  }
  DELETED_PROJECT {
    uuid id PK
    uuid organization_id FK
    string key
    string name
    text description
    string template
    timestamp created_at
    timestamp deleted_at
    uuid deleted_by
  }
  MEMBERSHIP {
    uuid project_id PK, FK
    uuid account_id PK, FK
    string role "admin, member o read_only"
    int admission "admision de la cuenta al concederla"
    int revision
  }
  PROJECT_REMOVAL {
    uuid project_id PK, FK
    uuid account_id PK, FK
  }
  ORGANIZATION_STANDING {
    uuid organization_id PK
    uuid account_id PK
    bool may_work
    int version "revision de la membresia en identity"
    int admission "revision de admision en identity"
  }
  BOARD_COLUMN {
    uuid project_id PK
    string name "null con un solo estado"
    int position PK
    int wip_limit "opcional"
  }
  WORKFLOW {
    uuid project_id PK
    uuid organization_id
    uuid default_done "estado hecho por defecto"
    string board_mode
    int revision
  }
  STATUS {
    uuid id PK
    uuid project_id FK
    int board_column "posición de su columna"
    string name
    string category
    int position
    int retiring_since "revision de la marca, null si no se retira"
  }
  SPRINT {
    uuid id PK
    uuid organization_id "sin FK intermodulo"
    uuid project_id "sin FK intermodulo"
    string name
    text goal "opcional"
    date start_date "opcional"
    date end_date "opcional"
    string state
    int revision "concurrencia"
  }
  VERSION {
    uuid id PK
    uuid organization_id
    uuid project_id FK
    string name "único en el proyecto"
    text description "opcional"
    date release_date "prevista, opcional"
    string state
    int revision "concurrencia"
    datetime released_at "opcional"
  }
  SAVED_FILTER {
    uuid id PK
    uuid organization_id
    uuid project_id
    uuid owner_id
    string name
    text query "texto canónico en inglés"
    string columns "nombres, separados por comas"
    bool shared
    int revision "concurrencia"
  }
  AUTOMATION_RULE {
    uuid id PK
    uuid project_id FK
    string trigger
    json conditions
    json actions
    bool enabled
  }
```

El código del equipo se guarda legible en `ORGANIZATION`, porque el owner y los admins tienen que poder verlo para compartirlo; es único en el servidor. No es una contraseña personal, sino una invitación que se invalida al regenerarla (D19). La fila única `INSTANCE_SETTINGS`, que guardaba el código cuando era de todo el servidor, desaparece con la migración `0008_organizations`; los ajustes del servidor que lleguen (registro abierto, idioma por defecto) tendrán su propia tabla.

## Tareas, eventos y plugins

```mermaid
erDiagram
  PROJECT ||--o{ ISSUE : contiene
  PROJECT ||--o| ISSUE_COUNTER : numera
  STATUS |o--o| STATUS_RETIREMENT : retira
  STATUS ||--o{ ISSUE : clasifica
  SPRINT |o--o{ ISSUE : agrupa
  VERSION |o--o{ ISSUE : entrega
  ISSUE |o--o{ ISSUE : padre
  ISSUE ||--o{ ISSUE_LABEL : etiqueta
  ISSUE ||--o{ ISSUE_DEPENDENCY : "bloqueada por"
  ISSUE ||--o{ COMMENT : recibe
  ACCOUNT ||--o{ COMMENT : escribe
  ISSUE ||--o{ WORKLOG : registra
  ISSUE ||--o{ ATTACHMENT : adjunta
  ATTACHMENT ||--|| ATTACHMENT_CONTENT : contiene
  ISSUE ||--o{ WATCHER : observada
  ACCOUNT ||--o{ WATCHER : observa
  ISSUE |o--o{ CHANGE_EVENT : historial
  PROJECT ||--o{ CHANGE_EVENT : actividad
  CHANGE_EVENT ||--o{ NOTIFICATION : genera
  CHANGE_EVENT ||--o{ EVENT_DELIVERY : entregado
  CHANGE_EVENT ||--o{ EVENT_FAILURE : reintento
  ACCOUNT ||--o{ NOTIFICATION : recibe
  ACCOUNT ||--o{ EMAIL_PREFERENCE : elige
  ORGANIZATION ||--o{ EMAIL_PREFERENCE : tiene
  ORGANIZATION ||--o| AI_CONNECTION : tiene
  ORGANIZATION ||--o| PLUGIN_CHOICE : responde
  PLUGIN_CHOICE ||--o{ CHOSEN_PLUGIN : tiene
  PROJECT ||--o{ PROJECT_PLUGIN_OFF : apagó
  ISSUE ||--o{ EXTERNAL_LINK : vincula
  PLUGIN_INSTALLATION ||--o{ EXTERNAL_LINK : aporta
  ACCOUNT ||--o{ EXTERNAL_IDENTITY : vincula
  ISSUE {
    uuid id PK
    uuid project_id FK
    int number "unico por proyecto"
    string type
    string title
    text description
    uuid status_id FK
    uuid parent_id FK
    uuid assignee_id FK
    uuid reporter_id FK
    uuid sprint_id FK
    uuid fix_version_id FK
    string priority
    int story_points
    text rank "orden fraccionario"
    date start_date
    date due_date
    int revision "concurrencia"
    timestamp deleted_at
  }
  ISSUE_COUNTER {
    uuid project_id PK
    int next_number "empieza en 1, solo sube"
  }
  STATUS_RETIREMENT {
    uuid project_id PK
    uuid status_id PK
    int mark_revision "marca de la decision"
    bool retired "retirado o tiene tareas"
  }
  ISSUE_LABEL {
    uuid issue_id PK, FK
    string label PK
  }
  ISSUE_DEPENDENCY {
    uuid blocked_id PK, FK
    uuid blocker_id PK, FK
  }
  ISSUE_WRITER {
    uuid project_id PK
    uuid account_id PK
    bool may_write "copia de lo que dice projects"
  }
  ISSUE_CLOSED_SPRINT {
    uuid sprint_id PK "copia de los sprints cerrados de planning"
    uuid project_id
    timestamp closed_at
  }
  COMMENT {
    uuid id PK
    uuid issue_id FK
    uuid author_id "cuenta; sin clave foránea a identity"
    text body_md "Markdown tal como se escribió"
    timestamp created_at
  }
  WORKLOG {
    uuid id PK
    uuid issue_id FK
    uuid author_id FK
    int seconds
    timestamp started_at
  }
  ATTACHMENT {
    uuid id PK
    uuid issue_id FK
    uuid uploader_id "cuenta; sin FK a identidad"
    string file_name
    string media_type "lo que dice su contenido"
    int size_bytes
    timestamp created_at
  }
  ATTACHMENT_CONTENT {
    uuid attachment_id PK, FK
    bytes content
  }
  WATCHER {
    uuid issue_id PK, FK
    uuid account_id PK "cuenta; sin FK a identity"
    timestamp created_at
    timestamp updated_at
  }
  CHANGE_EVENT {
    uuid id PK
    uuid project_id FK
    text issue_id "generado desde payload; indexado con occurred_at"
    uuid actor_id FK
    string kind
    string field
    json old_value
    json new_value
    string origin "usuario, regla o plugin"
    timestamp occurred_at
  }
  EVENT_DELIVERY {
    string subscriber PK
    uuid event_id PK, FK
    timestamp delivered_at
  }
  EVENT_FAILURE {
    string subscriber PK
    uuid event_id PK, FK
    int attempts
    timestamp retry_at
  }
  NOTIFICATION {
    uuid id PK
    uuid recipient_id FK
    uuid event_id FK
    uuid organization_id FK
    uuid project_id
    uuid issue_id
    int issue_number
    string issue_title
    string actor_name
    string reason "assigned, mentioned, commented, status_changed"
    string status_name
    timestamp occurred_at
    timestamp read_at
    timestamp relay_at
  }
  AI_CONNECTION {
    uuid organization_id PK, FK
    string api_key "cifrada"
    string provider "claude, openai, gemini, deepseek"
    string model "best, balanced, fast"
    uuid connected_by FK
    timestamp connected_at
  }
  EMAIL_PREFERENCE {
    uuid account_id PK, FK
    uuid organization_id PK, FK
    boolean wanted
    string language "es, en"
  }
  PLUGIN_CHOICE {
    uuid organization_id PK, FK
    string workspace_use "personal, team"
    int revision
  }
  CHOSEN_PLUGIN {
    uuid organization_id PK, FK
    string plugin PK
  }
  PLUGIN_INSTALLATION {
    string plugin_id PK
    string version
    bool enabled
    json settings
  }
  PROJECT_PLUGIN_OFF {
    uuid project_id PK, FK
    string plugin PK
  }
  EXTERNAL_LINK {
    uuid id PK
    uuid issue_id FK
    string plugin_id FK
    string kind "rama, commit, pr, issue"
    string external_id
    string url
    json state
  }
  EXTERNAL_IDENTITY {
    uuid account_id PK, FK
    string plugin_id PK
    string external_user
  }
```

Notas:

- `ISSUE (project_id, number)` es único. La clave visible `APP-12` se compone al leer, por eso cambiar la clave del proyecto no toca las tareas. El contador de numeración es del módulo `issues`, no de `projects` (D40): `ISSUE_COUNTER` (`project_id` PK, `next_number`) tiene una fila por proyecto, creada con su primera tarea, que se avanza en la misma transacción que inserta la tarea. `ISSUE.title` tiene de 1 a 255 caracteres y `ISSUE.reporter_id` es quien la creó. Las crea la migración `0019_issues` (E4-1), con solo las columnas de esa historia. La migración `0021_issue_fields` (E4-2) añade `assignee_id`, `priority` (`lowest`, `low`, `medium`, `high` o `highest`), `points` (entero no negativo), `start_date` y `due_date` (fechas civiles, en PostgreSQL `date` y en SQLite texto `AAAA-MM-DD`), su índice `ISSUE(assignee_id)` y la tabla `ISSUE_LABEL` (`issue_id`, `label`, clave primaria de los dos), que reemplaza el conjunto de etiquetas de la tarea en el mismo guardado que la edita. Las columnas del sprint y de la versión llegan con sus historias. `STATUS_RETIREMENT` es la decisión de `issues` sobre la retirada de un estado (D42): `mark_revision` es la revisión del flujo en que `workflow` lo marcó retirándose (`STATUS.retiring_since`), y `retired` dice si se retiró (ninguna tarea entra ya en él) o si tenía tareas (el estado vuelve al flujo). Una decisión de una marca no cambia; una marca más reciente solo sustituye a una decisión «tiene tareas». La fila no se borra. La migración `0020_status_retiring` la rehízo sin las columnas de la reserva de D41 (`reservation_id`, `reserved_until`, `stale_before`), conservó como «retirado» con marca 0 las filas definitivas y las de estados que ya no están en `STATUS` (quitados aunque su `StatusRemoved` no se hubiera entregado), y borró las demás, que eran reservas de estados que siguen en el flujo. Se refiere al estado y al proyecto solo por su identificador, sin claves foráneas a tablas de `workflow`.
- `ISSUE.rank` (migración `0029_issue_rank`, D54) es `TEXT NOT NULL DEFAULT ''` en SQLite (SQLite solo añade una columna `NOT NULL` con valor por defecto; el valor vacío no es un rango válido, nunca se usa porque crear una tarea siempre escribe su rango, y si una fila lo tuviera, leerla daría un error en vez de un orden falso) y `text COLLATE "C" NOT NULL` en PostgreSQL, sin valor por defecto; es un rango fraccionario compartido por todo el proyecto. El índice único `issue_rank_per_project (project_id, rank)` impide repetirlo. La migración rellena las tareas existentes desde `number` (`0000000001i`, `0000000002i`, …), conservando el orden que ya tenía el tablero.
- `ISSUE_WRITER` (migración `0022_issue_writer`, D46) es la copia que guarda `issues` de quién puede escribir en las tareas de cada proyecto: una fila por cuenta y proyecto de los que ha sabido algo, con lo que `projects` respondió a la pregunta más reciente (`may_write`): cada actualización pregunta y guarda con la copia del proyecto tomada en exclusiva, así que dos nunca se solapan. Crear y editar una tarea la leen en su misma transacción y rechazan a una cuenta con `may_write` falso; una cuenta sin fila no se rechaza. No tiene claves foráneas a tablas de `projects`. La rellena la reacción `issues.project-writers` con los eventos de miembros de `projects`, también los de antes de la migración, que se le entregan al arrancar.
- `COMMENT` (tabla `comment`, migración `0024_issue_comments`, E4-4, D49) guarda los comentarios de las tareas. `body_md` es Markdown tal como se escribió; `author_id` es la cuenta que comentó, sin clave foránea a tablas de `identity`, como `ISSUE.reporter_id`; `issue_id` sí es clave foránea a `ISSUE`, del mismo módulo. Como el borrado de una tarea es lógico (E4-8), sus comentarios se conservan aunque la tarea ya no se vea. `created_at` es el momento en UTC en que se escribió; en el MVP un comentario no se edita, así que `updated_at` no cambia. El índice `COMMENT(issue_id, created_at)` sirve el listado en orden. La migración solo añade la tabla y su script inverso la quita, de modo que deshacerla borra los comentarios; los eventos `CommentAdded` se quedan en `change_event`, que la versión anterior no lee.
- `WATCHER` (tabla `watcher`, migración `0025_issue_watchers_history`, E4-7, D50) guarda una preferencia por par tarea-cuenta, con clave primaria `(issue_id, account_id)`. `issue_id` referencia `ISSUE` con `ON DELETE CASCADE`; `account_id` no tiene clave foránea a `identity`, como `COMMENT.author_id`. `created_at` es el inicio de la observación (`since`) y `updated_at` es el mismo instante, pues la fila no se edita. El guardado de la fila y su evento es atómico. El rollback elimina la tabla y sus filas; al volver a aplicar la migración, las filas se reconstruyen desde el último `IssueWatched`/`IssueUnwatched` de cada par tarea-cuenta en `change_event` (D50).
- `CHANGE_EVENT.issue_id` (migración `0025_issue_watchers_history`, D50) es una columna generada `text` en los dos motores desde `payload`, para consultar el historial sin buscar con `LIKE` ni modificar los eventos ya guardados. SQLite la genera virtualmente con `json_extract(payload, '$.issue_id')`; PostgreSQL la genera como columna almacenada con `payload ->> 'issue_id'`. La comparación se hace como texto: en PostgreSQL se enlaza `issue_id.to_string()`, no un `Uuid`, para evitar `operator does not exist: text = uuid`. El índice `CHANGE_EVENT(issue_id, occurred_at)` sirve el historial, que filtra los tipos permitidos y ordena por `occurred_at, id`; dos eventos del mismo instante no tienen un orden relativo garantizado. El rollback quita el índice y la columna; los eventos permanecen.
- `WRITE_BUDGET` (tabla `write_budget`, migración `0026_write_budget`, D51) guarda el presupuesto de escrituras de cada cuenta en las rutas con sesión: `account_id` (clave primaria, sin clave foránea, como `ISSUE_WRITER`), `window_started_ms` (inicio de la ventana en milisegundos UTC desde 1970), `spent` y `counted_at_ms` (cuándo se contó la última escritura). Los instantes salen del reloj de la base, el mismo para todas las instancias del servidor. Se actualiza con un único `INSERT … ON CONFLICT DO UPDATE … RETURNING`. El rollback quita la tabla; solo se pierden los contadores de la ventana en curso.
- `SPRINT` (tabla `sprint`, migración `0027_sprints`, E6-1, D52) guarda `id`, `organization_id`, `project_id`, nombre, objetivo opcional, fechas civiles opcionales, estado y revisión; `created_at` y `updated_at` siguen la convención UTC de todas las tablas. Los identificadores de organización y proyecto no tienen claves foráneas entre módulos. El índice `(project_id, created_at, id)` sirve el orden del listado. SQLite usa `TEXT` en tabla `STRICT`; PostgreSQL usa `uuid`, `text`, `date`, `bigint` y `timestamptz`. La mutación y su evento `SprintCreated`, `SprintEdited` o `SprintStarted` se guardan en la misma transacción; el objetivo no se copia al evento. La migración `0028_one_active_sprint` (E6-2 parte 1, D53) añade el índice único parcial `sprint_one_active_per_project` sobre `sprint(project_id)` cuando `state = 'active'`, para que haya como máximo un sprint activo por proyecto; `0047_project_rules` lo cambia por `sprint_active`, que no es único, porque las reglas del proyecto pueden permitir varios (D86). Su rollback elimina ese índice; el rollback de `0027_sprints` elimina la tabla y su índice.
- `ISSUE.sprint_id` (migración `0030_issue_sprint`, E6-2, D55) es el sprint de una historia, una tarea o un error, sin clave foránea a `SPRINT`, que es de `planning`; vacío es el backlog. Una subtarea no tiene sprint propio: está en el de su padre. El índice `issue_sprint (project_id, sprint_id)` sirve el tablero del sprint activo y cerrar un sprint. El rollback quita el índice y la columna.
- `ISSUE_CLOSED_SPRINT` (tabla `issue_closed_sprint`, migración `0031_issue_closed_sprint`, E6-3, D56) es la copia que guarda `issues` de los sprints cerrados: `sprint_id` (clave primaria), `project_id` y `closed_at`, sin claves foráneas a `planning`. La inserta la reacción `issues.sprint-closed` en la misma transacción que mueve las tareas sin terminar del sprint, y una edición que pondría una tarea en un sprint de esta tabla no se guarda; si el destino de lo pendiente ya está en ella, lo pendiente va al backlog. Su rollback quita la tabla y conserva las entregas del suscriptor.
- `VERSION` (tabla `version`, migración `0046_versions`, E7-1, D84) guarda `id`, `organization_id`, `project_id`, nombre, descripción opcional, fecha prevista opcional, estado (`unreleased` o `released`), revisión, `released_at` y las marcas de tiempo. `name_key`, el nombre en minúsculas, es único junto con `project_id` (índice `version_name_per_project`). No tiene claves foráneas entre módulos, y cada cambio se guarda con su evento. `ISSUE.version_id` es la versión de una tarea, sin clave foránea, con el índice `issue_version (project_id, version_id)`. `ISSUE_RELEASED_VERSION` (`version_id` como clave primaria, `project_id` y `released_at`) es la copia que guarda `issues` de las versiones publicadas, como `ISSUE_CLOSED_SPRINT` lo es de los sprints cerrados. Deshacerla quita las tres cosas y aparta las entradas del historial sobre la versión.
- `SAVED_FILTER` (tabla `saved_filter`, migración `0048_saved_filters`, E8-2, D87) guarda los filtros guardados: el proyecto, su dueño, un nombre que se puede repetir, la consulta como su texto canónico en inglés, los nombres de sus columnas y si está compartido; además, la revisión y las fechas. No tiene claves foráneas entre módulos, y cada cambio se guarda con su evento. El índice `saved_filter_owner (project_id, owner_id)` los lista y cuenta los de una persona. Deshacer la migración borra la tabla.
- `ACCOUNT.email` es único y se guarda en minúsculas. Las cuentas creadas antes de que fuera obligatorio lo tienen vacío (`NULL`), que no choca con el índice único (D8).
- En `SESSION`, `created_at` es el momento en que empezó la sesión. El servidor borra una sesión 90 días después de cerrarse o vencer (D67).
- `PASSWORD_RESET` guarda los códigos de un solo uso para restablecer una contraseña (E1-6): solo el hash del código, quién lo generó y la versión de credencial de la cuenta en ese momento. `created_at` es cuando se generó; una vez usado (`used_at`), la fila no vuelve a cambiar. El servidor la borra 90 días después de usarse o vencer (D67).
- `LOGIN_ATTEMPT` cuenta los intentos fallidos seguidos de inicio de sesión de cada nombre de usuario (E1-11, D28, migración `0013_login_attempt`). No tiene clave foránea a `ACCOUNT` a propósito: también se cuentan los nombres que no tienen cuenta, para no revelar quién la tiene. `failures` sube con cada intento antes de comprobar la contraseña; `locked_until` dice hasta cuándo hay que esperar. La fila se borra al entrar bien y cuando lleva una hora sin intentos, así que la tabla no guarda historial.
- El almacenamiento también rechaza un inicio posterior a su fin, en `ISSUE` y en `SPRINT` (D67, migración `0033_ordered_dates`).
- `KNOWN_DEVICE` guarda los dispositivos desde los que una cuenta entró bien (E1-11, D28, migración `0014_known_device`): solo el hash de su marca, su propia cuenta de fallos (`failures`, `last_attempt_at`, `locked_until`) y su último uso. Una cuenta tiene como mucho 20; al guardar uno nuevo sale en la misma transacción el usado hace más tiempo. Se borran al año sin usarse. Al cambiar la contraseña (E1-4) se borran todos los de la cuenta menos aquel desde el que se cambia, y al elegirla con un código de un solo uso (E1-6), todos.
- `ACCOUNT.credential_version` empieza en 1 y sube en uno con cada cambio de contraseña. `SESSION.credential_version` es el valor que tenía la cuenta cuando se comprobó la contraseña al iniciar la sesión. La sesión desde la que se cambia la contraseña pasa a la versión nueva al final del cambio, y el valor guardado de una sesión nunca baja. La sesión solo sirve mientras los dos coinciden (D21).
- `ORGANIZATION_MEMBER` tiene un índice único parcial sobre `organization_id` donde `role = 'owner'`: una organización nunca tiene dos Owner. `revision` empieza en 1 y sube con cada cambio del miembro; un guardado hecho con una copia vieja se rechaza. `created_at` es cuando la cuenta entró en la organización. `expelled_at` dice desde cuándo está expulsado (E1-7, migración `0009_member_expulsion`); vuelve a `NULL` al readmitirlo. `left_at` dice desde cuándo está fuera por haber salido por su cuenta (E18-9, D109, migración `0054_member_departure`); vuelve a `NULL` cuando regresa o lo expulsan, y nunca están los dos a la vez. Deshacer la migración convierte en expulsado a quien había salido.
- `OWNERSHIP_TRANSFER` llega con la migración `0053_ownership_transfer` (E18-5, D102): la propiedad que el Owner ofrece a otro miembro, con una fila como máximo por organización. `recipient_admission` es la `admission_revision` del destino cuando se le ofreció: si lo expulsan y lo readmiten, ya no vale. `recipient_credentials` es la `credential_version` de su cuenta en ese momento: si cambia su contraseña, tampoco vale. Se borra al aceptarla, rechazarla o cancelarla; una vencida se queda hasta que otra la reemplaza. La reversión quita la tabla y el Owner sigue siendo Owner.
- `PROJECT (organization_id, key)` es único: la clave de un proyecto es única dentro de su organización, no en todo el servidor (D24), y lo mismo las claves que tuvo: `PROJECT_KEY` guarda todas las claves de cada proyecto, también la actual. La migración `0011_projects` (E2-1) crea `PROJECT` con `id`, `organization_id`, `key`, `name`, `template`, `next_issue_number` (lo retiró la migración `0019_issues`: la numeración es de `ISSUE_COUNTER`, D40) y `revision`, y `MEMBERSHIP` con `role` y `revision`; las demás columnas del diagrama llegan con sus historias. `PROJECT.template` es la plantilla con la que se creó (`scrum`, `kanban` o `bugs`; las dos últimas desde la migración `0045_project_template`, D83), de la que `workflow` saca los estados y el tablero iniciales. `MEMBERSHIP.created_at` es cuando la cuenta entró en el proyecto. Quitar a alguien del proyecto borra su fila de `MEMBERSHIP` (E3-1, D25). `PROJECT.members_revision` (migración `0012_project_members`) empieza en 1 y sube con cada miembro añadido, quitado o con el papel cambiado; el guardado lo comprueba en la misma transacción, para que dos cambios de miembros a la vez no dejen el proyecto sin admin. `ORGANIZATION_STANDING` (misma migración) es la copia que guarda `projects` de si una cuenta puede trabajar en una organización (D25); no tiene claves foráneas a `identity`, porque solo guarda sus identificadores. Una fila solo se sustituye por una `version` mayor, y guardar miembros la lee en la misma transacción. La migración la rellena una vez desde `ORGANIZATION_MEMBER` y `ACCOUNT`. `ORGANIZATION_MEMBER.admission_revision` es la revisión en que empezó el periodo actual del miembro (al entrar o al ser readmitido), y `MEMBERSHIP.admission`, la que tenía su cuenta cuando se concedió la membresía: una membresía solo cuenta mientras coincide con la de la copia y la cuenta puede trabajar en la organización. La misma migración rellena ambas con la revisión actual de cada miembro, y con 0 la de una membresía cuya cuenta no es miembro de la organización.
- `PROJECT_KEY`, `DELETED_PROJECT` y `PROJECT.description` llegan con la migración `0034_project_keys` (E2-3, E2-4, D68). `PROJECT_KEY` tiene una fila por cada clave que un proyecto tiene o tuvo, única en la organización; `PROJECT.key` dice cuál es la actual. `DELETED_PROJECT` recuerda qué se borró, cuándo y quién lo hizo: borrar un proyecto lleva allí su fila y borra sus membresías, sus salidas y sus claves en la misma transacción, mientras que sus tareas, sus sprints y su flujo siguen en sus tablas, fuera de alcance.
- Las reglas de un proyecto (migración `0047_project_rules`, E2-6, D86) son tres columnas de `PROJECT`, con sus valores por defecto para los que ya existían: `parallel_sprints`, `delete_with_subtasks` y `release_with_open_issues`. Cambiarlas sube `revision`. El rollback las quita y, donde un proyecto tiene varios sprints activos, deja activo el más antiguo y planificados los demás, para devolver `sprint_one_active_per_project`.
- `PROJECT.code` (migración `0017_project_code`, E3-5) es el código del proyecto: 12 símbolos sin los que se confunden, en mayúsculas y sin guiones (`H4NP7WQC3MXE`, que se muestra `H4NP-7WQC-3MXE`), único en todo el servidor. La migración da uno al azar a cada proyecto que ya existía. Regenerarlo cambia `code` y `members_revision` en la misma fila. `PROJECT_REMOVAL` (misma migración) guarda a quién quitó un admin de cada proyecto, para que el código no le deje volver; se borra su fila cuando un admin lo añade otra vez. Quien se quita a sí mismo o sale por una expulsión de la organización no tiene fila (D33).
- `WORKFLOW` y `STATUS` (migración `0018_workflow`, E5-1, D37) son del módulo `workflow`: un flujo por proyecto, con su estado hecho por defecto, el modo del tablero (`sprint` o `kanban`, el tablero continuo; la migración `0052_board_mode`, E5-3, D100, admite el segundo, y deshacerla devuelve cada proyecto a `sprint`) y su `revision`, que sube con cada cambio y comprueba el guardado. Se refieren al proyecto y a la organización solo por su identificador, sin claves foráneas a tablas de otros módulos. `STATUS.category` es `to_do`, `in_progress` o `done`, y `position` ordena los estados del flujo desde 0. Que no se repita un nombre sin distinguir mayúsculas lo comprueba el dominio. `BOARD_COLUMN` (migración `0050_board_columns`, E5-5, D98) guarda las columnas del tablero por su `position`, con su nombre solo si tienen varios estados, y `STATUS.board_column` es la posición de la columna de cada estado; las columnas se guardan con el flujo, y deshacer la migración vuelve a una por estado. `BOARD_COLUMN.wip_limit` (migración `0051_column_limit`, E5-2, D99) es el límite de tareas de la columna, de 1 a 999, o nulo si no tiene; deshacer la migración pierde los límites y nada más. `STATUS.retiring_since` (migración `0020_status_retiring`, D42) es la revisión del flujo en que el estado se marcó retirándose, o nulo si no se retira.
- `ORGANIZATION.revision` empieza en 1 y sube con cada cambio de la organización, como la del miembro: un guardado hecho con una copia vieja se rechaza. La añade la migración `0010_organization_revision` (E1-8), con 1 para las organizaciones que ya existían. Regenerar el código del equipo cambia `team_code` y `revision` en la misma fila.
- La migración `0008_organizations` convierte los datos anteriores a las organizaciones (D22): crea una organización con el código de `INSTANCE_SETTINGS`, el admin activo más antiguo como Owner, los demás admins como Admin y los usuarios como Member, y después borra `ACCOUNT.server_role` e `INSTANCE_SETTINGS`.
- `CHANGE_EVENT` solo admite inserciones. Sirve al historial de la tarea, a la actividad del proyecto y a los informes. La actividad y los informes lo leen por el índice `change_event_project_occurred` (migración `0049_project_activity`, D96, D97): el proyecto sacado de `payload`, `occurred_at` e `id`; deshacerla lo quita y no pierde nada. Además de las columnas del diagrama lleva `payload` (JSON), con el contenido de los eventos que no son cambios de un campo, como `AccountRegistered`. Como una fila nunca se edita, su `updated_at` coincide siempre con `created_at`.
- `EVENT_DELIVERY` dice qué suscriptor ya reaccionó a qué evento (D29). Lo pendiente para un suscriptor son los eventos de los tipos que pide sin fila suya aquí, en el orden en que ocurrieron; para buscarlos hay un índice `CHANGE_EVENT(kind, occurred_at)`. `EVENT_FAILURE` guarda, para cada evento cuya reacción falló, cuántas veces falló y cuándo toca el siguiente intento; hasta entonces no cuenta como pendiente. Se borra al entregarlo.
- `PLUGIN_CHOICE` y `CHOSEN_PLUGIN` llegan con la migración `0035_plugin_choice` (E11-4, D71): para qué usa Ceiba la organización y los plugins que quiere. `CHOSEN_PLUGIN.plugin` es un nombre del catálogo del código, que crece sin migración. Una organización sin fila nunca respondió. `PLUGIN_INSTALLATION` no es una tabla: los plugins de la instalación están en la configuración del servidor (E11-1, D79). `PROJECT_PLUGIN_OFF` llega con la migración `0042_project_plugin_off` (E11-3, D80): los plugins que apagó cada proyecto; sin fila, usa los que eligió su organización.
- `NOTIFICATION` llega con la migración `0036_notification` (E9-1, D72): una fila por persona y evento, con los nombres de ese momento. `project_id` e `issue_id` son de otros módulos, así que no son claves foráneas; eliminar una tarea borra sus filas. `status_name` solo va con `status_changed`. La migración marca como entregados a `notifications.issues` los eventos que ya había. Sus índices son `(recipient_id, organization_id, occurred_at, id)` y `(issue_id)`.
- `ACCESS_TOKEN` llega con la migración `0037_access_token` (E1-12, D73): los tokens personales, de una cuenta en una organización. Solo se guarda el hash del token. `credential_version` es la de la cuenta al crearlo: un cambio de contraseña lo deja atrás. El servidor borra un token 90 días después de revocarse o vencer. `API_TOKEN` está previsto, para las cuentas de servicio (E1-9).
- `GITHUB_REPOSITORY` y `GITHUB_LINK` llegan con la migración `0038_github` (E12-1, E12-2, D74), y son del plugin de GitHub. La primera es cada repositorio conectado con un proyecto, único en él por `canonical_name`, con su token cifrado y `next_sync_at`, cuándo se pregunta a GitHub la próxima vez. La segunda es lo que en él nombra una tarea, por el número de la tarea en su proyecto: una copia que GitHub puede volver a llenar, y que se borra con su repositorio. `project_id` es de otro módulo, así que no es clave foránea.
- `EMAIL_PREFERENCE` llega con la migración `0039_email` (E15-3, D75): lo que eligió cada persona sobre los correos de una organización; sin fila, los recibe en español. La misma migración añade `NOTIFICATION.relay_at`, cuándo sale por correo lo que sigue sin leer (E15-2); queda vacío cuando ya se leyó o se envió, con su propio índice parcial.
- `AI_CONNECTION` llega con la migración `0040_ai` (E14-2, D76): el proveedor con el que está conectada una organización, con su clave cifrada. `provider` dice de quién es (`0043_ai_provider`, E14-8, D81) y `model` qué clase de modelo contesta, no su nombre. Las conversaciones no se guardan.
- `ISSUE_DEPENDENCY` llega con la migración `0041_issue_dependency` (E4-9, D78): qué tareas bloquean a cada una, del mismo proyecto. Sus filas se van al eliminar cualquiera de las dos; que no haya círculos lo comprueba el dominio dentro de la transacción.
- `ATTACHMENT` y `ATTACHMENT_CONTENT` llegan con la migración `0044_attachment` (E4-6, D82): los archivos de una tarea y, aparte, el contenido de cada uno, para que verlos en la lista nunca lo lea. Quitar un archivo borra las dos filas; una tarea eliminada (D48) conserva los suyos.
- `EXTERNAL_LINK` y `EXTERNAL_IDENTITY` están previstas, genéricas para cualquier plugin; GitHub guarda sus vínculos en su propia tabla (D74); los secretos de un plugin (tokens de GitHub, API key de IA) se guardan cifrados aparte, no en `settings`.
- Índices previstos: `ISSUE(project_id, status_id)`, `ISSUE(project_id, sprint_id)` (creado por `0030_issue_sprint`), `ISSUE(assignee_id)`, `COMMENT(issue_id, created_at)`, `CHANGE_EVENT(project_id, occurred_at)`, `CHANGE_EVENT(issue_id, occurred_at)`.

## Modo local

El modo local usa el mismo esquema en un único archivo SQLite por espacio de trabajo:

```
<espacio-de-trabajo>/
  ceiba.db                   base SQLite con todas las tablas de este documento
  plugins/<versión>/         programas de los plugins en uso, descargados y firmados; ninguna copia los lleva (D93)
```

Para no tener dos modelos distintos, el modo local no elimina las tablas de identidad: al crear el espacio de trabajo se insertan una única fila en `ACCOUNT` (el usuario local) y su organización, de la que es Owner, y se le da membresía de admin en cada proyecto que crea. La cuenta local (`Account::local`) tiene nombre de usuario y ni email ni contraseña, así que `password_hash` es opcional en los dos motores; nunca inicia sesión y no tiene sesiones. El código del equipo de la organización se genera, pero nunca se muestra ni se usa (D63).

Al subir un proyecto al servidor (E2-5) se exportan sus filas y adjuntos y se importan en PostgreSQL, dentro de la organización que elige quien lo sube. Los UUID se conservan; las referencias al usuario local se sustituyen por la cuenta que lo sube, que queda como admin del proyecto. Si la clave del proyecto ya existe, se pide otra.

Las garantías de integridad y seguridad están en [architecture.es.md](architecture.es.md).
