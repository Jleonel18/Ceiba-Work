[English](domain.md) · Español

# Dominio de Ceiba Work

Modelo de dominio derivado de las historias de usuario (Notion, página «Historias de Usuario»). Los nombres en código van en inglés; entre paréntesis, el término en español que usan las historias.

## Lenguaje ubicuo

| Término (código)                          | En las historias                        | Significado                                                                                                                          |
| ----------------------------------------- | --------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `Account`                                 | cuenta, usuario                         | Identidad global en un servidor: nombre de usuario, correo, contraseña y sesiones. No tiene rol. Puede ser de persona o de servicio. |
| `Organization`                            | organización                            | Donde vive el trabajo: nombre, código del equipo y exactamente un `Owner`.                                                           |
| `OrganizationMember` / `OrganizationRole` | miembro de la organización              | Vínculo cuenta-organización con rol `Owner`, `Admin` o `Member`.                                                                     |
| `OwnershipTransfer`                       | transferencia de la propiedad           | La propiedad de una organización, que su `Owner` ofrece a otro miembro, que la acepta o la rechaza (E18-5, D102).                    |
| `KnownDevice`                             | dispositivo conocido                    | Navegador o aplicación desde el que una cuenta ya entró bien. Tiene su propia cuenta de fallos de inicio de sesión (E1-11, D28). |
| `TeamCode`                                | código del equipo                       | Invitación de una organización para registrarse y entrar en ella.                                                                    |
| `Project`                                 | proyecto                                | Contenedor de tareas de una organización, con clave única en ella (`APP`).                                                           |
| `ProjectCode`                             | código del proyecto                     | Invitación de un proyecto: los miembros de su organización entran con él como `Member` (E3-5).                                       |
| `Membership` / `Role`                     | miembro, papel                          | Vínculo cuenta-proyecto con rol `Admin`, `Member` o `ReadOnly`.                                                                      |
| `OrganizationStanding`                    | situación en la organización            | Copia en `projects` de si una cuenta puede trabajar en una organización, con la revisión y la admisión de su membresía (D25).      |
| `Issue`                                   | tarea, incidencia                       | Unidad de trabajo. Su clave es `APP-12`.                                                                                             |
| `IssueType`                               | épica, historia, tarea, error, subtarea | Tipo de la tarea.                                                                                                                    |
| `Status` / `StatusCategory`               | estado, grupo                           | Estado del flujo; su categoría es por hacer, en curso o hecho.                                                                       |
| `BoardColumn`                             | columna                                 | Columna del tablero; agrupa uno o más estados.                                                                                       |
| `Sprint`                                  | sprint                                  | Iteración planificada de un proyecto, con objetivo y fechas opcionales; puede pasar a activa y cerrarse.                              |
| `Version`                                 | versión                                 | Entrega; al publicarse genera notas.                                                                                                 |
| `Rank`                                    | orden                                   | Posición de la tarea en backlog y tablero.                                                                                           |
| `Worklog`                                 | tiempo trabajado                        | Registro de tiempo sobre una tarea.                                                                                                  |
| `Watcher`                                 | observar                                | Preferencia de una cuenta para observar una tarea; el permiso necesario es verla.                                                     |
| `ChangeEvent`                             | historial, actividad                    | Hecho ocurrido sobre una tarea o proyecto; el historial es una vista filtrada de estos eventos.                                      |
| `Notification`                            | aviso                                   | Un `ChangeEvent` dirigido a una cuenta.                                                                                              |
| `SavedFilter`                             | filtro guardado                         | Consulta JQL con nombre, privada o compartida.                                                                                       |
| `AutomationRule`                          | regla                                   | Disparador, condiciones y acciones.                                                                                                  |

Tres palabras con un sentido preciso:

- **Servidor:** donde está alojado el sistema. No tiene roles en la aplicación; lo que es de alojamiento conserva la palabra (PostgreSQL en el servidor, el navegador como cliente del servidor, nombre de usuario único en el servidor).
- **Desactivar:** lo hace la persona con su propia cuenta; vale en todo el servidor.
- **Expulsar:** lo hace el owner o un admin con un miembro de su organización.

## Roles y permisos

Tres niveles independientes:

- **Servidor:** sin roles en la aplicación. HTTPS, copias, instalar plug-ins y el servicio de correo los hace quien opera el servidor.
- **Organización:** `Owner`, `Admin` y `Member`. Los permisos están en un único sitio, `OrganizationRole::allows(acción)`, y cada caso de uso autoriza con el rol del actor en la organización sobre la que actúa:

| Acción                                                      | Owner | Admin              | Member       |
| ----------------------------------------------------------- | ----- | ------------------ | ------------ |
| Ver quién pertenece a la organización                       | sí    | sí                 | sí           |
| Ver el correo de los miembros                               | sí    | sí                 | solo el suyo |
| Crear proyectos                                             | sí    | sí                 | sí           |
| Ver y abrir los proyectos de los que es miembro             | sí    | sí                 | sí           |
| Ver y regenerar el código del equipo                        | sí    | sí                 | no           |
| Cambiar el nombre de la organización (E18-8)                | sí    | sí                 | no           |
| Generar un código para restablecer la contraseña de alguien | sí    | sí                 | no           |
| Expulsar y readmitir miembros                               | sí    | sí, menos al Owner | no           |
| Nombrar y quitar admins                                     | sí    | sí                 | no           |
| Ver todos los proyectos y pasar a ser admin de cualquiera (E3-4) | sí    | sí                 | no           |
| Configurar la IA de la organización                         | sí    | sí                 | no           |
| Ver y elegir los plugins (E11-4), y borrar los datos de uno apagado (E11-2) | sí    | sí                 | no           |
| Salir de la organización por su cuenta (E18-9)              | no, antes la transfiere | sí | sí           |
| Transferir la propiedad y eliminar la organización          | sí    | no                 | no           |

Cada organización tiene exactamente un `Owner`, que no se puede expulsar ni perder el rol salvo transfiriendo la propiedad (D22, D102). La persona a quien se la ofrece, sea cual sea su rol, la acepta o la rechaza. Además del dominio, el guardado lo comprueba en su misma operación atómica: rechaza un segundo `Owner` y dar otro rol al que hay (D26).

- **Proyecto:**

| Acción                                                              | `ProjectAction`      | Admin | Member | ReadOnly |
| ------------------------------------------------------------------- | -------------------- | ----- | ------ | -------- |
| Ver proyecto, tareas, informes, buscar                              | `ViewProject`        | sí    | sí     | sí       |
| Crear, editar, mover, comentar, adjuntar, registrar tiempo          | `WriteIssues`        | sí    | sí     | no       |
| Borrar tareas y cambios en bloque                                   | `DeleteIssues`       | sí    | sí     | no       |
| Gestionar sprints y versiones                                       | `ManagePlanning`     | sí    | sí     | no       |
| Exportar CSV                                                        | `ExportData`         | sí    | sí     | sí       |
| Importar CSV (crear los estados que falten pide `ConfigureProject`) | `ImportData`         | sí    | sí     | no       |
| Configurar flujo, tablero, automatización                           | `ConfigureProject`   | sí    | no     | no       |
| Gestionar miembros y sus papeles; ver y regenerar el código (E3-1, E3-2, E3-5) | `ManageMembers` | sí | no | no |
| Gestionar plugins del proyecto y repositorios                       | `ManageIntegrations` | sí    | no     | no       |
| Renombrar o borrar el proyecto, cambiar sus reglas                  | `AdministerProject`  | sí    | no     | no       |

Esta tabla está en un único sitio, `Role::allows(ProjectAction)`, con una fila por acción y una columna por papel: añadir una acción o un papel no compila hasta decidir su fila o su columna (D26). Cada caso de uso que actúa sobre un proyecto del que el actor ya es miembro autoriza con ella en la capa de aplicación, y los demás módulos (tareas, flujo, sprints) preguntan lo mismo con la consulta `CheckProjectPermission`, que responde «puede» (con el papel), «no tiene permiso» o «no se encuentra». Quien no es miembro del proyecto, o cuya membresía ya no cuenta, recibe «no se encuentra»; el owner de la organización tampoco tiene permisos en un proyecto del que no es miembro: él y los admins de la organización entran antes como `Admin` con `BecomeProjectAdmin` (E3-4, D104). Quien crea un proyecto queda como su `Admin`. La excepción es entrar con el código del proyecto (`JoinProjectWithCode`, E3-5): no pide ser miembro, sino poder trabajar en la organización del proyecto y tener su código. Quien entra así por primera vez queda como `Member`; quien ya es miembro recibe «ya es miembro del proyecto» (`AlreadyMember`) y conserva su papel, y a quien quitó del proyecto un admin que no era él mismo el código no le deja volver hasta que un admin lo añada otra vez; quien se quitó a sí mismo, aunque sea admin, puede volver con el código (D33). Crear proyectos es un permiso de la organización, no del proyecto: lo tiene cualquier miembro activo de ella (D24). En modo local hay un único usuario, Owner de su única organización, con todos los permisos.

## Agregados e invariantes

### identity

- **`Account`** — identidad global en el servidor, sin rol. `username` único e inmutable como identificador de inicio de sesión (el repositorio rechaza guardar una segunda cuenta con el mismo, también si llegan a la vez); `email` obligatorio y único en el servidor (D8), guardado sin espacios y en minúsculas; no sirve para iniciar sesión. La excepción es la cuenta local del modo local (`Account::local`, D63): solo nombre de usuario, sin email ni contraseña; nunca inicia sesión y no tiene sesiones, y se crea con su organización, como Owner, con `OpenLocalWorkspace`. Su `active` lo decide la propia persona: una cuenta desactivada no puede iniciar sesión ni recibir asignaciones nuevas en ninguna organización, pero conserva su historial, y se reactiva con su nombre de usuario y su contraseña (E1-10, D103). Desactivar y reactivar también suben la versión de credencial, así que nada de lo abierto antes vuelve a servir, y no pueden desactivarse ni el Owner de una organización ni la cuenta local. Para cambiar su contraseña la persona escribe la actual, y la nueva tiene que ser distinta; el evento `PasswordChanged` no lleva la contraseña ni su hash. Cada cambio de contraseña sube en uno la versión de credencial de la cuenta; una copia de la cuenta leída antes de un cambio no puede guardarse encima de él. Quien olvidó su contraseña la restablece con un código de un solo uso que le da el owner o un admin de su organización (E1-6), que nunca conocen la contraseña nueva.
- **`Organization`** — donde vive el trabajo. Tiene un nombre (de 1 a 80 caracteres, sin espacios a los lados), su propio `TeamCode`, único en el servidor, y exactamente un `Owner`. Se funda con `Organization::found`, que devuelve la organización, su miembro `Owner` y los eventos; nunca nace sin Owner. La primera persona de un servidor nuevo la funda al crear su cuenta (E1-1). El owner o un admin regenera su código con `regenerate_team_code` (E1-8): desde entonces solo el nuevo admite a nadie, y quienes ya pertenecían siguen dentro. También cambian su nombre con `rename` (E18-8): el owner siempre, y un admin solo si sigue teniendo el nombre que veía (D108). Cada cambio sube en uno su revisión, y un guardado hecho con una copia vieja se rechaza. Solo el Owner la elimina.
- **`OrganizationMember`** — uno por cuenta y organización, con rol `Owner`, `Admin` o `Member`. Solo nace dentro de una organización: al fundarla (`Owner`) o al entrar con su código (`Organization::admit_with_code`, siempre `Member`); `restore` solo sirve para leerlo de la base. A `Admin` se llega por un cambio de rol (`change_role`, E18-4, D101) y a `Owner` por una transferencia (`OwnershipTransfer`). Al Owner no se le expulsa ni se le quita el rol; deja de serlo cuando otro miembro activo acepta la propiedad, y queda como Admin. Una expulsión conserva el historial, impide volver a entrar con el código y se revierte readmitiendo (E1-7): `expel` y `readmit` son métodos del miembro, nadie se expulsa a sí mismo, `OrganizationRole::can_be_expelled` dice que el Owner nunca, y quien vuelve, vuelve como `Member`. Cualquiera menos el Owner sale por su cuenta con `leave` (E18-9, D109, `OrganizationRole::may_leave`) y vuelve con el código (`Organization::take_back_with_code`) como `Member`; `expel` también vale para quien salió, para impedir que vuelva. Quien está fuera (`absence`: expulsado o porque salió) no puede hacer nada en la organización. Cada cambio sube en uno su revisión, y un guardado hecho con una copia vieja se rechaza. Su revisión de admisión (`admission_revision`) es la revisión en que empezó su periodo actual en la organización: 1 al entrar, y la nueva revisión al ser readmitido o volver; cambiar de papel no la cambia. Otros módulos la guardan con lo que conceden al miembro, para que lo concedido antes de una readmisión deje de valer (D25).
- **`OwnershipTransfer`** — la propiedad de una organización que su Owner ofrece a otro miembro (E18-5, D102). El destino es de la misma organización, no está expulsado ni ha salido, y no es el Owner. Dura 7 días y solo vale durante el periodo del destino en que se ofreció (`admission_revision`) y mientras no cambie su contraseña (`credential_version`). El destino la acepta (`accept` lo deja como Owner y al anterior como Admin) o la rechaza, y el Owner puede cancelarla. Hay como máximo una por organización.
- **`Username`** — de 3 a 32 caracteres; solo letras minúsculas sin acento (`a`–`z`), dígitos, punto, guion bajo y guion. Empieza por una letra y termina en letra o dígito, sin dos caracteres especiales seguidos. No se normaliza: un nombre con mayúsculas se rechaza.
- **`Password`** — al menos 8 caracteres, una letra mayúscula, una minúscula y un símbolo especial (cualquier carácter que no sea letra, dígito ni espacio). Solo se guarda su hash, con Argon2id (D20). La política se aplica al elegir la contraseña, no al usarla.
- **`Session`** — inicio de sesión de una cuenta desde un dispositivo, con un nombre opcional («portátil») para reconocerla. Dura 30 días desde que empieza; la política de sesiones permite renovarla con el uso, como mucho una vez al día. Su estado es activa, revocada o vencida. Solo su dueño la ve y la cierra. El token se entrega una vez al iniciar sesión y solo se guarda su hash. Cambiar la contraseña revoca las demás sesiones de la cuenta y deja activa la sesión desde la que se cambia; restablecerla (E1-6) también las revoca. Cada sesión guarda la versión de credencial con la que empezó y solo sirve mientras la cuenta siga en esa versión.
- **`PasswordReset`** — código de un solo uso para que una persona que olvidó su contraseña elija otra (E1-6). Lo genera el owner o un admin de una organización para un miembro de ella que no pertenezca a otra organización ni sea owner de ninguna, nunca para sí mismo, y se lo hace llegar a la persona; cuando exista el correo (E15-1), se enviará a su dirección. Sirve una vez, durante 24 horas, y solo mientras la cuenta no cambie de contraseña: guarda la versión de credencial con la que se generó. También deja de servir cuando quien lo generó ya no puede generar códigos en una organización de la persona (D101), o en cuanto la persona se une a otra (E18-2, D105). Solo se guarda su hash. Generarlo no cambia nada más; usarlo fija la contraseña que elige la persona y cierra todas las sesiones de la cuenta.
- **`LoginAttempts`** — fallos seguidos de inicio de sesión de un nombre de usuario, tenga o no cuenta (E1-11). Cada intento se cuenta antes de comprobar la contraseña; tras 5 hay que esperar 1 minuto, el doble con cada fallo más, hasta 15 minutos; entrar bien o una hora sin intentos lo pone a cero. Nunca es permanente y no emite eventos (D28).
- **`KnownDevice`** — dispositivo desde el que una cuenta entró bien (E1-11). Recibe una marca secreta de la que solo se guarda el hash. Los intentos que la traen, si es de esa misma cuenta y no ha vencido, se cuentan en el contador propio del dispositivo con las mismas reglas que `LoginAttempts`, así que los fallos anónimos no lo hacen esperar. La marca nunca sirve para entrar sin contraseña. Vence tras un año sin usarse; cada cuenta guarda como mucho 20 y sale el usado hace más tiempo. Cambiar la contraseña olvida los de la cuenta menos aquel desde el que se cambia, y elegir una con un código de un solo uso los olvida todos (D28).
- **`TeamCode`** — código de registro de una organización, que su equipo comparte para que solo entre quien lo tiene. Se genera al fundar la organización; quien entra con él lo hace como `Member`. Es único en el servidor y solo vale en el servidor que lo generó. Son 12 caracteres en tres grupos (`K7QM-2XRD-9TFA`), sin letras ni cifras que se confundan. El owner y los admins pueden verlo siempre para copiarlo y compartirlo; por eso se guarda legible, no como hash. Regenerarlo invalida el anterior.
- **`AccessToken`** — token personal con el que una aplicación actúa como una persona en una organización (E1-12, D73). Tiene un nombre (de 1 a 60 caracteres, en una línea) y un `AccessLevel`: `Read` o `Write`; nunca permite más que la persona. Dura un año y deja de valer al revocarlo, al cambiar la contraseña y mientras la persona esté expulsada. Solo se guarda su hash.
- **`ApiToken`** — token de una cuenta de servicio (E1-9, previsto); hereda como máximo sus permisos.

### projects

- **`Project`** — pertenece a una organización. Lo crea con `Project::create` cualquier miembro activo de ella (`OrganizationAction::CreateProjects`), que queda como su `Admin`: un proyecto nunca nace sin admin (E2-1). Tiene un nombre (de 1 a 80 caracteres, sin espacios a los lados) y una `key` (`ProjectKey`) única **dentro de su organización** (D24): de 2 a 10 caracteres, letras `A`–`Z` sin acentos y cifras, empezando por una letra, guardada en mayúsculas. Puede tener una descripción (texto simple, hasta 2000 caracteres). Sus admins cambian los tres con `edit` (E2-4, D68): al cambiar la clave, la anterior queda como alias permanente y no puede reutilizarla otro proyecto de la organización. También pueden borrarlo, para todos y para siempre (`delete`, E2-3): sus claves quedan libres y nadie llega a sus tareas, sus sprints ni su flujo. Guarda la plantilla con la que se creó. El contador de numeración de sus tareas no es suyo: lo lleva `issues` (D40). Cada cambio sube en uno su revisión. Tiene un `ProjectCode` desde que se crea, único en el servidor y con el formato del código del equipo; solo sus admins lo ven y lo regeneran (`regenerate_code`), y regenerarlo sube su revisión de miembros, como cualquier cambio de quién puede entrar (E3-5, D33).
- **`Membership`** — una por cuenta y proyecto, con `Role` `Admin`, `Member` o `ReadOnly` y la admisión de su cuenta en la organización cuando se concedió. Solo cuenta mientras la cuenta puede trabajar en la organización dentro de esa misma admisión (`is_valid_under`): ni tras una expulsión o una salida, ni tras volver de ellas. Nace con el proyecto para quien lo crea, como `Admin`, o cuando un admin del proyecto añade a alguien que puede trabajar en la organización, con el papel que elija (E3-1); `restore` solo sirve para leerla de la base. Un admin del proyecto le cambia después el papel (E3-2) solo mientras cuenta; la membresía conserva su admisión, así que un acceso que ya no vale hay que volver a concederlo. Quitar a alguien borra su membresía; su historial queda en los eventos (D25). Si lo quita un admin y no es él mismo (`MembershipChange::RemovedByAdmin`), el guardado lo recuerda y el código del proyecto no le deja volver hasta que un admin lo añada otra vez. Un miembro de la organización entra con el código del proyecto (`join_with_code`) como `Member`, con él mismo como autor de `MemberAdded`; quien ya es miembro recibe «ya es miembro del proyecto» (`AlreadyMember`) y conserva su papel (E3-5, D33). Quien administra la organización se hace `Admin` con `Project::become_admin`, como autor del evento, fuera o no miembro (E3-4, D104). Siempre queda al menos un `Admin` cuya membresía cuente; una membresía de admin que ya no cuenta no lo es. El proyecto nace con uno: el guardado rechaza crear un proyecto cuya membresía de creador no sea `Admin` (D26). Añadir, quitar o cambiar el papel de alguien pasa por el `Project` y sube en uno su revisión de miembros, que se comprueba al guardar. Quien es expulsado de la organización, o sale de ella, sale de todos sus proyectos en ella, y si era el único `Admin` de alguno, el Owner de la organización queda como `Admin`: se le sube el papel si su membresía cuenta y, si no la tiene o ya no cuenta, recibe una nueva (D25, D26). Cada cambio sube en uno su revisión.
- **`OrganizationStanding`** — copia que `projects` guarda de si una cuenta puede trabajar en una organización (cuenta activa, miembro, sin expulsar), con la revisión de su membresía en `identity` como versión y su revisión de admisión. Se refresca con cada cambio de esa membresía y solo se sustituye por una versión mayor. Guardar miembros la comprueba de forma atómica: no se añade una membresía que no contaría, y no se borra por limpieza una que sí cuenta (D25).
- **`ProjectTemplate`** — Scrum, Kanban o seguimiento de errores (E2-7, D83). Solo define la configuración inicial, que hoy son los estados y el modo del tablero; después el proyecto se edita libremente. El proyecto guarda la plantilla y `ProjectCreated` la lleva, y cada módulo prepara su parte a partir de ella (D24). Scrum trae los estados «Por hacer» (por hacer), «En curso» (en curso) y «Hecho» (hecho, el estado hecho por defecto), con los nombres en el idioma en que quien crea el proyecto usa la interfaz (D37), un tablero por sprints con una columna por estado y los tipos épica, historia, tarea, error y subtarea. Seguimiento de errores solo cambia los estados, y Kanban empieza además con el tablero continuo (E5-3, D100). Sus estados son «Pendiente», «Listo para empezar», «En curso», «En revisión» y «Hecho», y «Nuevo», «Confirmado», «En curso», «Por verificar», «Resuelto» (el estado hecho por defecto) y «Descartado».
- **`ProjectRules`** — ajustes que decide el admin del proyecto. Los tres primeros existen (E2-6, D86); el último espera a la vista que muestre ese avance:

| Regla                                | Por defecto                                               | Alternativa            |
| ------------------------------------ | --------------------------------------------------------- | ---------------------- |
| Sprints activos en paralelo          | no (uno a la vez)                                         | permitir varios        |
| Borrar una tarea con subtareas       | borra también las subtareas, con aviso                    | impedir el borrado     |
| Publicar versión con tareas abiertas | preguntar: moverlas a otra versión o dejarlas sin versión | impedir la publicación |
| Avance de épicas y hoja de ruta      | por número de tareas                                      | por puntos             |

### workflow

- **`Workflow`** — uno por proyecto, con transiciones libres entre estados. Debe tener al menos un estado en cada categoría. Uno de los estados de categoría hecho es el **estado hecho por defecto** (lo usan `#done` y las reglas). Nace de la plantilla al recibir `ProjectCreated` y emite `WorkflowCreated`, con quien creó el proyecto como actor (D37).
- **`Status`** — su nombre tiene de 1 a 40 caracteres, sin espacios a los lados, y no se repite en el flujo sin distinguir mayúsculas. El estado hecho por defecto no se quita ni cambia de grupo. No se puede borrar mientras tenga tareas que se vean (no cuentan las eliminadas); hay que moverlas antes. Quitarlo tiene tres pasos (D42): primero se marca **retirándose** (`StatusRetiring`), y desde entonces no es el estado inicial de ninguna tarea nueva ni se renombra, cambia de grupo o pasa a ser el hecho por defecto; después `workflow` pide a `issues`, por un puerto propio y sin importar su dominio, que lo retire para esa marca, e `issues` cuenta las tareas y decide en la misma operación, una vez por marca; con «retirado» se quita (`StatusRemoved`) y con «tiene tareas» vuelve al flujo (`StatusRetirementCancelled`). Un estado que se queda retirándose lo termina solo la reacción a `StatusRetiring`, o un admin volviéndolo a quitar. Cada grupo conserva al menos un estado que no se retira, y el hecho por defecto no se retira (D37, D40, D42). Sus cambios emiten `StatusAdded`, `StatusRenamed`, `StatusCategoryChanged`, `StatusesReordered`, `StatusRetiring`, `StatusRetirementCancelled`, `StatusRemoved` y `DefaultDoneStatusChanged`.
- **`Board`** — modo `Sprint` o `Kanban`: por sprints, o continuo, en el que no se inicia ningún sprint y los planificados se conservan sin verse. Lo elige el admin del proyecto, lo que emite `BoardModeChanged` (E5-3, D100). Cada `BoardColumn` agrupa uno o más estados seguidos: cada estado está en una sola columna y ninguna está vacía. Una columna de un solo estado se llama como él; una de varios tiene nombre propio, de 1 a 40 caracteres. El admin del proyecto las configura todas a la vez, lo que emite `BoardColumnsConfigured` (E5-5, D98). Puede tener límite de tareas, un número entero de 1 a 999 que es de la columna y se configura con ella; superarlo no bloquea, solo se marca (E5-2, D99). Por defecto hay una columna por estado. Pasar de `Sprint` a `Kanban` exige cerrar antes los sprints activos; volver se puede siempre.

### issues

- **`Issue`** — jerarquía: épica → historia, tarea o error → subtarea. Se crea con `Issue::create` cualquier miembro del proyecto que pueda escribir en él (`WriteIssues`: admin y miembro, no solo lectura), y nace sin asignado, prioridad, puntos, sprint, etiquetas ni fechas (E4-1, D40). Reglas:
  - su clave es `<clave del proyecto>-<número>` (`PC-1`): el número empieza en 1 en cada proyecto, sube de uno en uno y nunca se reutiliza, tampoco tras un borrado; el contador es de `issues`, una fila por proyecto que se avanza en la misma transacción que el guardado, y una creación rechazada no gasta número. La clave se compone al leer, con la clave actual del proyecto;
  - su título es obligatorio, se guarda sin espacios a los lados y tiene de 1 a 255 caracteres; su descripción es opcional, en Markdown, y se guarda tal como se escribió;
  - nace en el primer estado del grupo «por hacer» del flujo según su orden (D37), también una subtarea, sin heredar el de su padre; si el flujo todavía no está preparado, no se crea («todavía no está preparado»);
  - nace con quien la crea como informante, las fechas de creación y de última actualización en UTC (la misma) y la revisión 1, y emite `IssueCreated`; `Issue::create` devuelve un borrador sin número (`IssueDraft`) y el repositorio lo numera con `IssueDraft::numbered` en la misma transacción que lo guarda (D40);
  - una subtarea siempre tiene padre y este no puede ser épica ni otra subtarea; una historia, una tarea o un error pueden tener como padre una épica y solo una épica; el padre existe y es del mismo proyecto (uno de otro proyecto se comporta como uno que no existe);
  - una épica no tiene padre, sprint ni puntos;
  - una subtarea hereda el sprint de su padre: no tiene sprint propio y está donde esté su padre (D55);
  - el asignado debe ser miembro activo del proyecto con rol que permita escribir;
  - el estado pertenece al flujo del mismo proyecto;
  - cada cambio de campos o de estado incrementa la revisión y emite un evento; cambiar solo el orden no sube la revisión ni cambia `updated_at`.
  - **Orden (E5-4, D54):** `Rank` es la posición de la tarea en todo el proyecto, compartida por el tablero y el backlog. Es un texto fraccionario de 1 a 64 caracteres del alfabeto `0-9a-z` que no termina en `0`, comparado byte a byte; cada columna muestra sus tareas por rango. Reordenar emite `IssueRanked`, que no entra en el historial; si también cambia el estado, se emite `IssueTransitioned`. Una tarea nueva va al final del proyecto. **Backlog (E6-4, D57):** la vista del backlog ordena con el mismo `Rank`; solo ordena historias, tareas y errores (`IssueType::is_planned`; una épica o una subtarea responde `NotInPlan`). `Issue::reorder_in_plan` planifica el cambio con alcance `NeighbourScope::Plan`, en el que la vecina tiene que ser una historia, una tarea o un error en el mismo sprint que la tarea (o, como ella, en ninguno) en cualquier estado, mientras que en el tablero (`NeighbourScope::Column`) tiene que estar en el estado de destino. Ordenar en el backlog no cambia el estado ni la revisión y emite `IssueRanked`.
  - **Sprint (E6-2, D55):** una historia, una tarea o un error pueden estar en un sprint planificado o activo de su proyecto, o en ninguno (el backlog). `issues` guarda solo su `SprintId` y pregunta a `planning` por el puerto `PlanningSprint` si el sprint al que va es del proyecto y no está cerrado. Una épica no lleva sprint (`EpicWithSprint`) y una subtarea no tiene uno propio (`SubtaskWithSprint`); `Issue::check_sprint` lo comprueba antes de preguntar a `planning`. Cambiarlo emite `IssueFieldChanged` con el campo `sprint`.
  - **Editar (E4-2):** `Issue::edit` cambia el título, la descripción, el asignado, la prioridad, los puntos, la épica, el sprint (D55), las etiquetas y las fechas de inicio y vencimiento, comprobando otra vez las reglas de la jerarquía y del título. Un asignado nuevo debe poder escribir en el proyecto, y el que ya tenía se conserva; una épica no lleva puntos; las etiquetas son hasta 10, de 1 a 32 caracteres, sin comas ni repetidas sin distinguir mayúsculas, y se guardan ordenadas; el inicio no puede ser posterior al vencimiento. Una edición que no cambia nada no sube la revisión ni emite eventos; una edición que cambia algo sube la revisión una sola vez, cambie los campos que cambie, y cada campo que cambia emite un `IssueFieldChanged` con sus valores antes y después, salvo la descripción, cuyo evento dice que cambió sin llevar el texto (D45). El guardado exige la revisión desde la que se editó y rechaza la de quien llegue tarde («cambió mientras tanto»). Crear y editar miran además, en su transacción, la copia que `issues` guarda de quién puede escribir en cada proyecto, y rechazan a quien actúa o al asignado si ya sabe que no pueden (D46).
  - **Bloqueos (E4-9, D78):** una tarea puede estar bloqueada por otras de su proyecto (`Blockers`), hasta 20, nunca por sí misma ni en círculo (`waits_in_circle`). Es un campo más de la edición, `blocked_by`, y solo informa: no impide cambiar de estado. Eliminar una tarea quita sus bloqueos en las dos direcciones.
- **`Comment`** — lo escribe un miembro del proyecto en una tarea (E4-4, D49). Su cuerpo es Markdown y se guarda tal como se escribió, sin recortarlo; uno con solo espacios o saltos de línea cuenta como vacío y no se guarda, y su longitud máxima es de 10 000 caracteres (caracteres, no bytes). El autor es quien comenta (`AccountId`) y no se elige; el identificador es un UUID v7 generado por la aplicación y la fecha de creación va en UTC. Comentar no cambia la tarea: ni su revisión ni su última actualización. `@nombre` se guarda y se muestra como texto; a quién menciona lo resuelve el plugin de avisos (D72). Los comentarios no se editan ni se borran. Los comenta quien puede escribir en el proyecto (`WriteIssues`) y los ve quien puede verlo (`ViewProject`), también quien solo lee. Se leen del más viejo al más nuevo.
- **`Watcher`** — preferencia de una cuenta por observar una tarea (E4-7, D50), con un `since` UTC. Hay como máximo uno por par tarea-cuenta; observar y dejar de observar piden `ViewProject`, también permitido a quien solo lee. Las operaciones son idempotentes y no cambian la revisión ni la última actualización de `Issue`; un cambio real emite `IssueWatched` o `IssueUnwatched`. La observación automática al crear, asignarse o comentar pertenece al plugin de avisos (D72), no a E4-7.
- **`Worklog`** — duración positiva, con fecha de inicio y autor.
- **`Attachment`** — un archivo de la tarea (E4-6, D82): quién lo adjuntó, su nombre, qué es, su tamaño y cuándo. Qué es lo dice su contenido (`FileKind`: una de las cuatro imágenes con vista previa, u otro). Un archivo pesa como mucho 10 MiB y nunca está vacío, su nombre tiene como mucho 255 caracteres y ninguno que lo oculte o le dé la vuelta, y una tarea tiene como mucho 20; los de una organización pesan juntos como mucho lo que deja el servidor. Su contenido se guarda y se lee aparte.
- El borrado es lógico: la tarea deja de verse, pero su clave no se reutiliza y el historial se conserva. Sus subtareas se van con ella, cada una con su `IssueDeleted`, si las reglas del proyecto lo permiten y no son más de las que aceptó perder quien borra (E2-6, D86); las hijas de una épica impiden borrarla.

### planning

- **`Sprint` (E6-1, E6-2, E6-3)** — pertenece a una organización y un proyecto; tiene `SprintId` (UUID v7), nombre, objetivo opcional, fechas civiles opcionales de inicio y fin, estado, revisión y marcas UTC de creación y actualización. Se crea como `Planned`; el nombre se recorta y exige de 1 a 64 caracteres, el objetivo se recorta (vacío equivale a `None`) y admite hasta 1000 caracteres, y si hay dos fechas el inicio no puede ser posterior al fin. El nombre no es único en el proyecto. Crear, editar e iniciar requieren `ManagePlanning`; listar requiere `ViewProject`, también permitido a `ReadOnly`. Editar reemplaza nombre, objetivo y fechas, exige la revisión leída y no cambia la revisión ni emite evento si no cambia ningún campo; un sprint `Active` no puede quedarse sin ninguna de sus dos fechas. Un sprint `Closed` no se edita ni se inicia. `Sprint::start` solo admite `Planned`, exige inicio y fin, incrementa la revisión y lo pasa a `Active`, sin comparar las fechas con el día actual. Solo puede haber un sprint activo por proyecto, salvo que sus reglas permitan varios (`ProjectRules`, E2-6, D86): `planning` las pregunta en cada inicio, y quitar la regla no cierra ninguno. `SprintCreated` y `SprintEdited` llevan `event_id`, `organization_id`, `project_id`, `sprint_id`, `account_id` y `occurred_at`, además del nombre y las fechas; `SprintEdited` incluye la revisión resultante. `SprintStarted` lleva también la revisión, el nombre y ambas fechas. Ninguno incluye el objetivo. **Cerrar (E6-3, D56):** `Sprint::close` solo admite `Active` (`SprintNotActive`, `SprintClosed`), incrementa la revisión, lo pasa a `Closed` y emite `SprintClosed` con `move_to`: el sprint planificado del mismo proyecto al que van las tareas sin terminar, o ninguno para el backlog. `planning` no toca tareas: `issues` reacciona a `SprintClosed`, registra el sprint como cerrado y, en la misma transacción, mueve las tareas que están en él y no están en un estado del grupo hecho (las terminadas se quedan); desde entonces ninguna tarea entra en ese sprint. Si el destino ya estaba registrado como cerrado, lo pendiente va al backlog. Lo que comprometió y lo que terminó, para la velocidad, lo calculan los informes (E10-1, D97); el sprint no lo guarda.
- **`Version` (E7-1, D84)** — pertenece a una organización y un proyecto; tiene `VersionId` (UUID v7), un nombre de 1 a 64 caracteres, único en el proyecto sin distinguir mayúsculas y minúsculas, una descripción opcional de hasta 1000 caracteres, una fecha prevista opcional, estado, revisión, el momento en que se publicó si se publicó, y marcas UTC de creación y actualización. `Unreleased → Released`, y una publicada ni se edita ni se publica otra vez. Crear, editar y publicar piden `ManagePlanning`; listar pide `ViewProject`. Si las reglas del proyecto impiden publicar con tareas abiertas, `planning` pregunta a `issues` si la versión tiene alguna (E2-6, D86). Una tarea tiene como mucho una versión; una subtarea no tiene la suya: va en la de su padre. `VersionReleased` lleva `move_to`, otra versión sin publicar del proyecto o ninguna: `issues` reacciona registrando la versión como publicada y moviendo allí, en la misma transacción, las tareas que no están en un estado de la categoría hecho. Las notas se generan de las tareas de la versión, agrupadas por tipo (E7-2).
- **Backlog** — ordenado por `Rank`. La hoja de ruta es una vista de las épicas con sus fechas y avance: el cronograma (E7-3, D77), que también muestra sus tareas y los sprints. No guarda nada propio: una tarea sin fechas se dibuja en las de su sprint y, si no las hay, en los días que ocupan sus hijas, y mover su barra le da fechas propias como cualquier edición.

### search

- **`Query`** — una condición y un orden sobre las tareas de un proyecto, como árbol canónico independiente del idioma (D87). Al leerla se comprueban sus campos, operadores y límites; al ejecutarla, los nombres del proyecto. La ejecuta quien tiene `ViewProject`.

  | Campo (español / inglés)                                                             | Admite                              |
  | ------------------------------------------------------------------------------------ | ----------------------------------- |
  | `clave` / `key`, `tipo` / `type`, `estado` / `status`, `grupo` / `group`, `creador` / `reporter` | `=` `!=` `EN`, ordenar              |
  | `asignado` / `assignee`, `sprint`, `versión` / `version`, `padre` / `parent`         | lo mismo y `ESTÁ VACÍO`             |
  | `etiqueta` / `label`                                                                 | `=` `!=` `EN`, `ESTÁ VACÍO`         |
  | `prioridad` / `priority`, `puntos` / `points`, `inicio` / `start`, `vencimiento` / `due` | `=` `!=` `EN`, `>` `>=` `<` `<=`, `ESTÁ VACÍO`, ordenar |
  | `creada` / `created`, `actualizada` / `updated`                                      | lo mismo sin `ESTÁ VACÍO`           |
  | `título` / `title`                                                                   | `=` `!=` `EN`, `~` `!~`, ordenar    |
  | `descripción` / `description`                                                        | `~` `!~`, `ESTÁ VACÍO`, ordenar     |
  | `texto` / `text` (título o descripción)                                              | `~` `!~`                            |
  | `orden` / `rank`                                                                     | ordenar                             |

  Las condiciones se unen con `Y` / `AND`, `O` / `OR`, `NO` / `NOT` y paréntesis, `Y` antes que `O`; el orden es `ORDENAR POR` / `ORDER BY`, con `DESC` donde haga falta. `EN` / `IN` lleva una lista entre paréntesis y `ESTÁ VACÍO` / `IS EMPTY` se niega con `NO ESTÁ VACÍO` / `IS NOT EMPTY`. Las funciones son `yo()` / `currentUser()`, `sprintActivo()` / `activeSprint()` y `hoy()` / `today()`, con `+ 7d` o `- 2s` (`2w` en inglés). Un valor con espacios va entre comillas.
- **`SavedFilter`** — una consulta con nombre y las columnas de la lista, privada o compartida con el proyecto. Una privada solo existe para su dueño. Como mucho 100 por persona y proyecto.
- **Cambios en bloque** — son de `issues`: aplican el mismo caso de uso que el cambio individual, tarea por tarea, y devuelven qué falló (D88).
- **CSV** — se exportan las tareas de una consulta; importar un archivo solo crea tareas, por los casos de uso de `issues`. Los valores se mapean a estados, tipos, cuentas, sprints sin cerrar y versiones sin publicar que existen, y lo que no tiene correspondencia se queda fuera y se dice; crear estados nuevos durante la importación exige `ConfigureProject` (D89).

### plugins

- **`PluginChoice`** — una por organización: para qué usa Ceiba (`WorkspaceUse`: `Personal` o `Team`) y los plugins que eligió (`Selection`), con su revisión (E11-4, D71). Una organización que nunca respondió no tiene ninguna.
- **`Selection`** — un plugin que necesita otro solo se elige con él (el correo necesita los avisos), y los de equipo no se eligen para uso personal.
- **`InstalledPlugins`** — los que lleva la instalación, que decide quien opera el servidor (E11-1, D79). Uno que no está instalado no se puede elegir ni funciona para nadie, se haya elegido lo que se haya elegido.
- **`ProjectPlugin`** — un plugin de la organización en uno de sus proyectos, encendido o apagado (E11-3, D80). Todos empiezan encendidos; los cambia el admin del proyecto. El correo no va por proyecto.
- **Los datos de un plugin** sobreviven a apagarlo, y solo se borran si se pide y no está en uso (E11-2).
- **`Plugin`** — el catálogo: `Notifications`, `Email`, `GitHub`, `Mcp` y `Ai`. Si está listo depende de la versión, no de la elección.

### notifications

El primer plugin, en `crates/plugins/notifications`, no un módulo del núcleo (D69, D72). Solo funciona para la organización que lo eligió.

- **`Notification`** — avisa a una persona de un evento, con su `Reason`: `Assigned`, `Mentioned`, `Commented` o `StatusChanged`. Como mucho uno por persona y evento; una mención gana. Guarda el título de la tarea y el nombre de quien lo hizo tal como eran.
- **Destinatarios** — quienes observan, el asignado y los mencionados (`@usuario`), salvo quien lo hizo y quien no puede ver el proyecto.
- **Observar solo** — quien crea la tarea, el asignado y quien comenta pasan a observarla (E4-7); una mención no.
- Los avisos y marcarlos como leídos no emiten eventos de dominio: salen de uno, y leerlos es privado de cada persona.
- La campana es el canal propio. El correo es un canal que aporta un plugin y solo se usa si la cuenta tiene correo.

### mcp

El segundo plugin, en `crates/plugins/mcp` (E14-7, D73): la puerta por la que entra el asistente de una persona con un `AccessToken`. No guarda nada.

- **Herramienta** — algo que el asistente puede pedir, con su permiso: leer o cambiar. Cada una es un caso de uso de Ceiba con los permisos de la persona; ninguna borra.
- Con un token `Read` solo existen las herramientas de lectura.

### github

El tercer plugin, en `crates/plugins/github` (E12-1 a E12-3, D74). De GitHub solo lee.

- **`Repository`** — uno de GitHub conectado con un proyecto, por su `RepositoryName` (`dueño/nombre`). Como máximo 10 por proyecto. Guarda cuándo se sincronizó por última vez y, si falló, su `Problem`.
- **`Link`** — un pull request, una rama o un commit que nombra una tarea por su clave. Un pull request tiene su estado, sus comprobaciones y su revisión.

### email

El cuarto plugin, en `crates/plugins/email` (E15-1 a E15-3, D75): los avisos que nadie leyó a tiempo en la campana, por correo.

- **`News`** — uno de esos avisos, como lo cuenta un correo. **`Message`** — el correo con todos los de una persona en una organización.
- **`Preference`** — si una persona quiere los correos de una organización y en qué idioma. Al principio sí, en español. Cambiarla no emite ningún evento de dominio: es privada de la persona.

### ai

El quinto plugin, en `crates/plugins/ai` (E14-1 a E14-4, E14-8, D76, D81): preguntar a una inteligencia artificial sobre un proyecto.

- **`Connection`** — el proveedor con el que está conectada una organización: su clave sellada y el `Model` que contesta: el `Provider` (`claude`, `openai`, `gemini`, `deepseek`) y su `ModelTier` (`best`, `balanced`, `fast`). Una por organización como mucho. Conectarla, cambiarla y desconectarla emiten `AiConnected` y `AiDisconnected`.
- **`Conversation`** — lo que se ha dicho, que empieza y acaba con la persona. No se guarda.
- **`Idea`** — una tarea que propone el modelo, nunca una subtarea. No es una `Issue` hasta que una persona la crea.

### insights

- **`Activity`** (E10-2, D96) — una entrada de la actividad del proyecto: quién hizo qué y cuándo. Lo que pasó es un `Happening`, con los nombres que las cosas tenían entonces.
- La actividad del proyecto y el historial de la tarea son vistas del mismo flujo de `ChangeEvent`. El historial de E4-7 incluye solo `IssueCreated`, `IssueFieldChanged`, `IssueTransitioned` y `CommentAdded`; excluye `IssueRanked`, las preferencias `IssueWatched`/`IssueUnwatched` y `IssueDeleted` (una tarea eliminada no se ve). La actividad añade lo que pasó con el proyecto, sus miembros, su flujo, sus sprints y sus versiones; de una tarea eliminada solo cuenta que se eliminó, y deja fuera lo que solo pueden ver los admins.
- **`Reports`** (E10-1, D97) — cómo va un proyecto, calculado a partir de esos eventos y nunca guardado; por eso todo cambio de estado, puntos y sprint se registra con su fecha. Tiene el `Burndown` de un sprint (lo que queda de él cada vez que cambia), la `SprintVelocity` de los diez últimos sprints cerrados (lo que cada uno comprometió al empezar y lo que estaba hecho al cerrarlo) y la `Distribution` de las tareas por estado, por persona asignada y por tipo.
- En un sprint cuenta lo que se planifica en él (historias, tareas y errores), en tareas y en puntos. Una tarea está hecha si su estado es del grupo `Done` en ese momento.

### automation

- **`AutomationRule`** — pertenece a un proyecto; disparador, condiciones y acciones. Se desactiva sola si depende de un plugin desinstalado. Ver [architecture.es.md](architecture.es.md).

## Diagrama de clases

```mermaid
classDiagram
  direction TB
  class Account {
    +AccountId id
    +Username username
    +Email email
    +AccountKind kind
    +bool active
    +Timestamp createdAt
    +Timestamp updatedAt
    +changePassword()
    +deactivate()
    +reactivate()
  }
  class Organization {
    +OrganizationId id
    +OrganizationName name
    +TeamCode teamCode
    +found()$
    +admitWithCode()
  }
  class OrganizationMember {
    +OrganizationRole role
    +int revision
    +restore()$
  }
  class OwnershipTransfer {
    +AccountId offeredBy
    +AccountId recipient
    +Timestamp expiresAt
    +offer()$
    +accept()
    +reject()
    +cancel()
  }
  class OrganizationRole {
    <<enumeration>>
    Owner
    Admin
    Member
    +allows(action) bool
  }
  class Session {
    +expiresAt
    +revoke()
  }
  class KnownDevice {
    +lastUsedAt
    +registerAttempt()
  }
  class ApiToken {
    +scopes
    +revoke()
  }
  class Project {
    +ProjectId id
    +ProjectKey key
    +ProjectCode code
    +ProjectRules rules
    +rename()
    +changeKey()
    +changeRules()
    +regenerateCode()
    +joinWithCode()
  }
  class Membership {
    +Role role
    +can(action) bool
  }
  class Workflow {
    +StatusId defaultDone
    +addStatus()
    +beginRemoval()
    +completeRemoval()
    +cancelRemoval()
  }
  class Status {
    +name
    +StatusCategory category
    +Option~int~ retiringSince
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
    +CommentId id
    +AccountId author
    +Markdown body
    +Timestamp createdAt
    +write()$
  }
  class Watcher {
    +IssueId issueId
    +AccountId accountId
    +Timestamp since
    +watch()$
  }
  class Worklog {
    +Duration spent
    +startedAt
  }
  class Attachment {
    +fileName
    +FileKind kind
    +size
  }
  class Sprint {
    +SprintId id
    +OrganizationId organizationId
    +ProjectId projectId
    +SprintName name
    +Option~SprintGoal~ goal
    +Option~SprintDate~ startDate
    +Option~SprintDate~ endDate
    +SprintState state
    +int revision
    +Timestamp createdAt
    +Timestamp updatedAt
    +create()$
    +edit()
    +start()
    +close(moveTo)
  }
  class SprintState {
    <<enumeration>>
    Planned
    Active
    Closed
  }
  class SprintEvent {
    <<enumeration>>
    SprintCreated
    SprintEdited
    SprintStarted
    SprintClosed
  }
  class Version {
    +VersionId id
    +VersionName name
    +VersionDescription description
    +Date releaseDate
    +VersionState state
    +int revision
    +Timestamp releasedAt
    +create()$
    +edit()
    +release(moveTo)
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
  Account "1" --> "*" KnownDevice
  Account "1" --> "*" ApiToken
  Account "1" --> "*" Membership
  Organization "1" *-- "1..*" OrganizationMember
  Account "1" --> "*" OrganizationMember
  Organization "1" --> "0..1" OwnershipTransfer
  Organization "1" --> "*" Project
  OrganizationMember --> OrganizationRole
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
  Issue "*" --> "0..20" Issue : bloqueada por
  Issue "*" --> "0..1" Sprint
  Issue "*" --> "0..1" Version
  Issue "1" *-- "*" Comment
  Account "1" --> "*" Comment : escribe
  Issue "1" --> "*" Watcher
  Account "1" --> "*" Watcher : observa
  Issue "1" *-- "*" Worklog
  Issue "1" *-- "*" Attachment
  Issue "1" --> "*" ChangeEvent
  ChangeEvent "1" --> "*" Notification
  Account "1" --> "*" SavedFilter
  Membership --> Role
  Sprint --> SprintState
  Sprint --> SprintEvent : emite
  Status --> StatusCategory
  Issue --> IssueType
```

## Eventos de dominio principales

`AccountRegistered`, `OrganizationFounded`, `OrganizationRenamed`, `TeamCodeRegenerated`, `MemberJoinedOrganization`, `MemberExpelled`, `MemberReadmitted`, `MemberLeft`, `OrganizationRoleChanged`, `OwnershipTransferOffered`, `OwnershipTransferCancelled`, `OwnershipTransferRejected`, `OwnershipTransferred`, `PasswordChanged`, `PasswordResetIssued`, `PasswordResetCompleted`, `AccountDeactivated`, `AccountReactivated`, `SessionStarted`, `SessionRenewed`, `SessionRevoked`, `AccessTokenCreated`, `AccessTokenRevoked`, `KnownDeviceAdded`, `KnownDeviceForgotten`, `ProjectCreated`, `ProjectEdited`, `ProjectRulesChanged`, `ProjectDeleted`, `PluginsChosen`, `PluginDataErased`, `ProjectPluginTurned`, `GitHubRepositoryConnected`, `GitHubRepositoryDisconnected`, `AiConnected`, `AiDisconnected`, `MemberAdded`, `MemberRoleChanged`, `MemberRemoved`, `ProjectCodeRegenerated`, `IssueCreated`, `IssueFieldChanged`, `IssueTransitioned`, `IssueRanked`, `IssueDeleted`, `CommentAdded`, `AttachmentAdded`, `AttachmentRemoved`, `IssueWatched`, `IssueUnwatched`, `WorklogAdded`, `AttachmentAdded`, `SprintCreated`, `SprintEdited`, `SprintStarted`, `SprintClosed`, `VersionCreated`, `VersionEdited`, `VersionReleased`, `FilterSaved`, `FilterEdited`, `FilterDeleted`.

Los eventos de proyecto llevan actor, proyecto, momento y, si aplica, la tarea. `IssueCreated` lleva además la organización, el número y la clave de la tarea, su tipo, su título, el estado inicial y el padre si tiene, pero no la descripción (D40); su actor (`account_id`) es quien la creó y queda como informante. `ProjectCreated` lleva además la organización, la clave, el nombre, la plantilla y el idioma en que se creó (D37); su actor (`account_id`) es quien lo creó y queda como admin. `ProjectEdited` lleva la clave anterior y la clave, el nombre y la descripción nuevos, con el actor en `edited_by`; `ProjectDeleted`, la organización, la clave y el nombre que tenía, con el actor en `deleted_by` (D68). `ProjectRulesChanged` lleva las tres reglas como quedan, con el actor en `changed_by` (D86). En `MemberAdded`, `MemberRoleChanged` y `MemberRemoved`, `account_id` es la cuenta afectada y el actor va en `added_by`, `changed_by` o `removed_by`, como en `MemberExpelled`; los dos primeros llevan además el papel. `MemberRoleChanged` lo emite un admin que cambia el papel de un miembro (E3-2), o la sucesión del owner. Cuando los provoca una expulsión de la organización, su actor es quien expulsó (D25); si los provoca una salida, quien salió (D109). Los eventos de identidad se refieren a una cuenta: llevan `account_id` y momento, y no llevan proyecto; los que ocurren dentro de una organización (`OrganizationFounded`, `TeamCodeRegenerated`, `MemberJoinedOrganization`, `MemberExpelled`, `MemberReadmitted`, `MemberLeft`, `PasswordResetIssued`) llevan además `organization_id`. Ninguno lleva el código del equipo, ni el anterior ni el nuevo. En `TeamCodeRegenerated`, `account_id` es quien lo regeneró. `CommentAdded` lleva además el identificador del comentario, pero no su cuerpo (D49). `AttachmentAdded` y `AttachmentRemoved` llevan el identificador del archivo y su nombre (D82). `IssueWatched` y `IssueUnwatched` llevan la organización, el proyecto, la tarea y la cuenta que cambia su preferencia; esta no pertenece al historial de cambios de la tarea (D50). `SprintCreated` y `SprintEdited` llevan `event_id`, `organization_id`, `project_id`, `sprint_id`, `name`, `start_date`, `end_date`, `account_id` y `occurred_at`; `SprintEdited` lleva también `revision`. `SprintStarted` lleva esos campos y la revisión resultante. `SprintClosed` lleva además la revisión, el nombre y `move_to` (D56). `VersionCreated`, `VersionEdited` y `VersionReleased` llevan los mismos identificadores, el nombre y, las dos primeras, la fecha prevista; las dos últimas, la revisión, y `VersionReleased` su `move_to`; ninguna lleva la descripción (D84). Ninguno incluye el objetivo (E6-1, E6-2, E6-3, D52, D53, D56). Los consumen notificaciones, actividad e informes, automatización, tiempo real y los plugins.

## Pendiente de definir

- Alcances concretos de los tokens de las cuentas de servicio.
- Contrato de la API pública y de los webhooks salientes para la suite Ceiba y terceros (E16-2, E16-3).
