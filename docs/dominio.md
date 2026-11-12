# Dominio de Ceiba Work

Modelo de dominio derivado de las historias de usuario (Notion, página «Historias de Usuario»). Los nombres en código van en inglés; entre paréntesis, el término en español que usan las historias.

## Lenguaje ubicuo

| Término (código)            | En las historias                        | Significado                                                     |
| --------------------------- | --------------------------------------- | --------------------------------------------------------------- |
| `Account`                   | cuenta, usuario                         | Identidad en un servidor. Puede ser de persona o de servicio.   |
| `ServerRole`                | admin del servidor                      | `Admin` o `User`, a nivel de instancia.                         |
| `Project`                   | proyecto                                | Contenedor de tareas con clave única (`APP`).                   |
| `Membership` / `Role`       | miembro, papel                          | Vínculo cuenta-proyecto con rol `Admin`, `Member` o `ReadOnly`. |
| `Issue`                     | tarea, incidencia                       | Unidad de trabajo. Su clave es `APP-12`.                        |
| `IssueType`                 | épica, historia, tarea, error, subtarea | Tipo de la tarea.                                               |
| `Status` / `StatusCategory` | estado, grupo                           | Estado del flujo; su categoría es por hacer, en curso o hecho.  |
| `BoardColumn`               | columna                                 | Columna del tablero; agrupa uno o más estados.                  |
| `Sprint`                    | sprint                                  | Iteración con estado planificado, activo o cerrado.             |
| `Version`                   | versión                                 | Entrega; al publicarse genera notas.                            |
| `Rank`                      | orden                                   | Posición de la tarea en backlog y tablero.                      |
| `Worklog`                   | tiempo trabajado                        | Registro de tiempo sobre una tarea.                             |
| `Watcher`                   | observar, seguir                        | Cuenta que recibe avisos de una tarea.                          |
| `ChangeEvent`               | historial, actividad                    | Hecho ocurrido sobre una tarea o proyecto.                      |
| `Notification`              | aviso                                   | Un `ChangeEvent` dirigido a una cuenta.                         |
| `SavedFilter`               | filtro guardado                         | Consulta JQL con nombre, privada o compartida.                  |
| `AutomationRule`            | regla                                   | Disparador, condiciones y acciones.                             |

## Roles y permisos

Dos niveles independientes:

- **Servidor:** `Admin` gestiona cuentas, código de equipo, plugins instalados, copias y puede administrar cualquier proyecto. `User` puede crear proyectos y ver la lista de cuentas.
- **Proyecto:**

| Acción                                                         | Admin | Member                 | ReadOnly      |
| -------------------------------------------------------------- | ----- | ---------------------- | ------------- |
| Ver proyecto, tareas, informes, buscar                         | sí    | sí                     | sí            |
| Crear, editar, mover, comentar, adjuntar, registrar tiempo     | sí    | sí                     | no            |
| Borrar tareas y cambios en bloque                              | sí    | sí                     | no            |
| Gestionar sprints y versiones                                  | sí    | sí                     | no            |
| Importar y exportar CSV                                        | sí    | sí (sin crear estados) | solo exportar |
| Configurar flujo, tablero, reglas del proyecto, automatización | sí    | no                     | no            |
| Gestionar miembros, plugins del proyecto, repositorios         | sí    | no                     | no            |
| Renombrar o borrar el proyecto                                 | sí    | no                     | no            |

Quien crea un proyecto queda como su `Admin`. En modo local hay un único usuario implícito con todos los permisos.

## Agregados e invariantes

### identity

- **`Account`** — `username` único e inmutable como identificador de inicio de sesión (el repositorio rechaza guardar una segunda cuenta con el mismo, también si llegan a la vez); `email` obligatorio y único en el servidor (D8), guardado sin espacios y en minúsculas; no sirve para iniciar sesión. Cualquier cuenta activa ve quién tiene cuenta, pero el correo solo lo ven el admin del servidor y la propia persona (E1-5). Una cuenta desactivada no puede iniciar sesión ni recibir asignaciones nuevas, pero conserva su historial. Siempre queda al menos un `Admin` del servidor activo. Para cambiar su contraseña la persona escribe la actual, y la nueva tiene que ser distinta; el evento `PasswordChanged` no lleva la contraseña ni su hash. Cada cambio de contraseña sube en uno la versión de credencial de la cuenta; una copia de la cuenta leída antes de un cambio no puede guardarse encima de él. Quien olvidó su contraseña la restablece con un código de un solo uso que le da el admin del servidor (E1-6); el admin nunca conoce la contraseña nueva.
- **`Username`** — de 3 a 32 caracteres; solo letras minúsculas sin acento (`a`–`z`), dígitos, punto, guion bajo y guion. Empieza por una letra y termina en letra o dígito, sin dos caracteres especiales seguidos. No se normaliza: un nombre con mayúsculas se rechaza.
- **`Password`** — al menos 8 caracteres, una letra mayúscula, una minúscula y un símbolo especial (cualquier carácter que no sea letra, dígito ni espacio). Solo se guarda su hash, con Argon2id (D20). La política se aplica al elegir la contraseña, no al usarla.
- **`Session`** — inicio de sesión de una cuenta desde un dispositivo, con un nombre opcional («portátil») para reconocerla. Dura 30 días desde que empieza; la política de sesiones permite renovarla con el uso, como mucho una vez al día. Su estado es activa, revocada o vencida. Solo su dueño la ve y la cierra. El token se entrega una vez al iniciar sesión y solo se guarda su hash. Cambiar la contraseña revoca las demás sesiones de la cuenta y deja activa la sesión desde la que se cambia; restablecerla (E1-6) también las revoca. Cada sesión guarda la versión de credencial con la que empezó y solo sirve mientras la cuenta siga en esa versión.
- **`PasswordReset`** — código de un solo uso para que una persona que olvidó su contraseña elija otra (E1-6). Lo genera el admin del servidor para otra cuenta, nunca para la suya, y se lo hace llegar a la persona; cuando exista el correo (E15-1), se enviará a su dirección. Sirve una vez, durante 24 horas, y solo mientras la cuenta no cambie de contraseña: guarda la versión de credencial con la que se generó. Solo se guarda su hash. Generarlo no cambia nada más; usarlo fija la contraseña que elige la persona y cierra todas las sesiones de la cuenta.
- **`TeamCode`** — código de registro que el equipo comparte para que solo entre quien lo tiene. Se genera al crear la primera cuenta, que no lo necesita y queda como `Admin`. Son 12 caracteres en tres grupos (`K7QM-2XRD-9TFA`), sin letras ni cifras que se confundan. El `Admin` del servidor puede verlo siempre para copiarlo y compartirlo; por eso se guarda legible, no como hash. Regenerarlo invalida el anterior.
- **`ApiToken`** — pertenece a una cuenta (normalmente de servicio) y hereda como máximo sus permisos.

### projects

- **`Project`** — `key` única en la instancia, en mayúsculas. Al cambiarla, la anterior queda como alias permanente y no puede reutilizarla otro proyecto. Lleva el contador de numeración de tareas; los números nunca se reutilizan.
- **`Membership`** — una por cuenta y proyecto. Siempre queda al menos un `Admin` en el proyecto.
- **`ProjectTemplate`** — Scrum, Kanban o seguimiento de errores. Solo define la configuración inicial (tipos, estados, columnas, modo de tablero); después el proyecto se edita libremente.
- **`ProjectRules`** — ajustes que decide el admin del proyecto:

| Regla                                | Por defecto                                               | Alternativa            |
| ------------------------------------ | --------------------------------------------------------- | ---------------------- |
| Sprints activos en paralelo          | no (uno a la vez)                                         | permitir varios        |
| Borrar una tarea con subtareas       | borra también las subtareas, con aviso                    | impedir el borrado     |
| Publicar versión con tareas abiertas | preguntar: moverlas a otra versión o dejarlas sin versión | impedir la publicación |
| Avance de épicas y hoja de ruta      | por número de tareas                                      | por puntos             |

### workflow

- **`Workflow`** — uno por proyecto, con transiciones libres entre estados. Debe tener al menos un estado en cada categoría. Uno de los estados de categoría hecho es el **estado hecho por defecto** (lo usan `#done` y las reglas).
- **`Status`** — no se puede borrar mientras tenga tareas; hay que moverlas antes.
- **`Board`** — modo `Sprint` o `Kanban`. Cada `BoardColumn` agrupa uno o más estados y puede tener límite de tareas; superarlo no bloquea, solo se marca. Por defecto hay una columna por estado. Pasar de `Sprint` a `Kanban` exige cerrar antes el sprint activo.

### issues

- **`Issue`** — jerarquía: épica → historia, tarea o error → subtarea. Reglas:
  - una subtarea siempre tiene padre y este no puede ser épica ni otra subtarea;
  - una épica no tiene padre, sprint ni puntos;
  - una subtarea hereda el sprint de su padre;
  - el asignado debe ser miembro activo del proyecto con rol que permita escribir;
  - el estado pertenece al flujo del mismo proyecto;
  - cada cambio incrementa la revisión y emite un evento.
- **`Comment`** — Markdown; las menciones `@username` se resuelven contra miembros del proyecto.
- **`Worklog`** — duración positiva, con fecha de inicio y autor.
- **`Attachment`** — el contenido vive en el almacén de blobs; la tarea guarda la referencia.
- El borrado es lógico: la tarea deja de verse, pero su clave no se reutiliza y el historial se conserva.

### planning

- **`Sprint`** — `Planned → Active → Closed`. Iniciarlo exige fechas y, salvo que la regla lo permita, que no haya otro activo. Al cerrarlo, las tareas no terminadas van a otro sprint o al backlog, y se guarda una foto de lo comprometido y lo completado para la velocidad.
- **`Version`** — `Unreleased → Released`. Una tarea tiene como máximo una versión de entrega. Las notas se generan a partir de las tareas de la versión, agrupadas por tipo.
- **Backlog** — ordenado por `Rank`. La hoja de ruta es una vista de las épicas con sus fechas y avance.

### search

- **`Query`** — árbol canónico independiente del idioma. Se valida contra los campos existentes antes de ejecutarse y siempre se filtra por los proyectos visibles para quien consulta.
- **`SavedFilter`** — privado o compartido con el proyecto; incluye las columnas elegidas para la vista de lista.
- **Cambios en bloque** — aplican el mismo caso de uso que el cambio individual, tarea por tarea, y devuelven qué falló.
- **Importación CSV** — los valores se mapean a estados, tipos y cuentas existentes; crear estados nuevos durante la importación exige `Admin`.

### notifications

- Se avisa al asignado, a los mencionados y a los observadores. Quien hace la acción no recibe aviso de su propia acción. El creador, el asignado y quien comenta pasan a observar la tarea automáticamente.
- La campana es el canal propio. El correo es un canal que aporta un plugin y solo se usa si la cuenta tiene correo.

### insights

- La actividad del proyecto y el historial de la tarea son vistas del mismo flujo de `ChangeEvent`.
- Burndown, velocidad y distribución se calculan a partir de esos eventos; por eso todo cambio de estado, puntos y sprint se registra con su fecha.

### automation

- **`AutomationRule`** — pertenece a un proyecto; disparador, condiciones y acciones. Se desactiva sola si depende de un plugin desinstalado. Ver [arquitectura.md](arquitectura.md).

## Diagrama de clases

```mermaid
classDiagram
  direction TB
  class Account {
    +AccountId id
    +Username username
    +Email email
    +ServerRole serverRole
    +AccountKind kind
    +bool active
    +Timestamp createdAt
    +Timestamp updatedAt
    +changePassword()
    +deactivate()
  }
  class Session {
    +expiresAt
    +revoke()
  }
  class ApiToken {
    +scopes
    +revoke()
  }
  class Project {
    +ProjectId id
    +ProjectKey key
    +ProjectRules rules
    +rename()
    +changeKey()
    +nextIssueNumber()
  }
  class Membership {
    +Role role
    +can(action) bool
  }
  class Workflow {
    +StatusId defaultDone
    +addStatus()
    +removeStatus()
  }
  class Status {
    +name
    +StatusCategory category
  }
  class Board {
    +BoardMode mode
    +switchMode()
  }
  class BoardColumn {
    +name
    +Option~int~ wipLimit
    +isOverLimit(count) bool
  }
  class Issue {
    +IssueKey key
    +IssueType type
    +Priority priority
    +Option~int~ storyPoints
    +Rank rank
    +int revision
    +transitionTo(status)
    +assign(account)
    +moveToSprint(sprint)
    +setParent(issue)
    +delete()
  }
  class Comment {
    +Markdown body
    +mentions()
  }
  class Worklog {
    +Duration spent
    +startedAt
  }
  class Attachment {
    +filename
    +BlobKey blob
  }
  class Sprint {
    +SprintState state
    +start()
    +close(moveTo)
  }
  class Version {
    +VersionState state
    +release()
    +notes()
  }
  class ChangeEvent {
    +actor
    +kind
    +field
    +oldValue
    +newValue
    +occurredAt
  }
  class Notification {
    +reason
    +readAt
    +markRead()
  }
  class SavedFilter {
    +Query query
    +bool shared
  }
  class AutomationRule {
    +Trigger trigger
    +conditions
    +actions
    +bool enabled
  }
  class Plugin {
    <<interface>>
    +manifest()
    +install()
    +uninstall()
    +register(registry)
  }
  class Role {
    <<enumeration>>
    Admin
    Member
    ReadOnly
  }
  class StatusCategory {
    <<enumeration>>
    ToDo
    InProgress
    Done
  }
  class IssueType {
    <<enumeration>>
    Epic
    Story
    Task
    Bug
    Subtask
  }
  Account "1" --> "*" Session
  Account "1" --> "*" ApiToken
  Account "1" --> "*" Membership
  Project "1" *-- "1..*" Membership
  Project "1" *-- "1" Workflow
  Project "1" *-- "1" Board
  Workflow "1" *-- "3..*" Status
  Board "1" *-- "1..*" BoardColumn
  BoardColumn "1" --> "1..*" Status
  Project "1" --> "*" Issue
  Project "1" --> "*" Sprint
  Project "1" --> "*" Version
  Project "1" --> "*" AutomationRule
  Issue "*" --> "1" Status
  Issue "*" --> "0..1" Issue : parent
  Issue "*" --> "0..1" Sprint
  Issue "*" --> "0..1" Version
  Issue "1" *-- "*" Comment
  Issue "1" *-- "*" Worklog
  Issue "1" *-- "*" Attachment
  Issue "1" --> "*" ChangeEvent
  ChangeEvent "1" --> "*" Notification
  Account "1" --> "*" SavedFilter
  Membership --> Role
  Status --> StatusCategory
  Issue --> IssueType
```

## Eventos de dominio principales

`AccountRegistered`, `PasswordChanged`, `PasswordResetIssued`, `PasswordResetCompleted`, `AccountDeactivated`, `SessionStarted`, `SessionRenewed`, `SessionRevoked`, `ProjectCreated`, `ProjectKeyChanged`, `MemberAdded`, `MemberRoleChanged`, `IssueCreated`, `IssueFieldChanged`, `IssueTransitioned`, `IssueRanked`, `IssueDeleted`, `CommentAdded`, `WorklogAdded`, `AttachmentAdded`, `SprintStarted`, `SprintClosed`, `VersionReleased`.

Los eventos de proyecto llevan actor, proyecto, momento y, si aplica, la tarea. Los eventos de identidad se refieren a una cuenta: llevan `account_id` y momento, y no llevan proyecto. Los consumen notificaciones, actividad e informes, automatización, tiempo real y los plugins.

## Pendiente de definir

- Detalle de la gramática JQL y sus palabras clave en español.
- Alcances concretos de los tokens de API.
- Contrato de la API pública y de los webhooks salientes para la suite Ceiba y terceros (E16-2, E16-3).
