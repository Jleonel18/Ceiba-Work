[English](user-stories.md) · Español

# Historias de usuario

Copia de trabajo de las historias de usuario. **La fuente de verdad es Notion**: página [Historias de Usuario](https://app.notion.com/p/4104345fddd98036971fda297db1437b), dentro de «Jira Open Source». Si las dos difieren, manda Notion: actualiza este archivo en el mismo cambio que lo note.

Última sincronización con Notion: 24 de diciembre de 2026.

- Cita siempre el ID de la historia (`E4-3`) en ramas, commits, pull requests y escenarios.
- La columna «Hecha» marca las historias fusionadas en `develop` con todos sus escenarios en verde.
- Cómo se trabaja cada historia (BDD, ramas, commits): [CONTRIBUTING.es.md](../CONTRIBUTING.es.md) y decisión D16 de [decisions.es.md](decisions.es.md).
- La columna «Sprint» dice en qué sprint del MVP se hace cada historia (decisión D23). «parcial» significa que en ese sprint solo entra una parte, y el resto queda para después del MVP. «—» quiere decir que la historia no entra en el MVP.

## MVP y sprints

El MVP incluye el recorrido completo de un equipo en el servidor desde el navegador (S1–S6) y el modo local de escritorio (S7). Cada sprint tiene un objetivo y dura una semana; si se termina antes, se empieza el siguiente.

| Sprint | Objetivo               | Historias                                                                          | Tareas técnicas y partes que quedan fuera                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| ------ | ---------------------- | ---------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1     | Cuentas y organización | E1-1 a E1-7 (hechas)                                                               | —                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| S2     | Proyectos y permisos   | E1-8, E2-1, E2-2, E3-1, E3-2, E3-3 (hechas)                                        | Módulo `projects`. En E2-1, solo la plantilla Scrum; sus estados por defecto los crea `workflow` a partir de ella en S4 (D24). Kanban y seguimiento de errores llegan después del MVP.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| S3     | Servidor y web base    | E13-3 (inicio; partes 1, 2 y 3 hechas), E3-5 (hecha), E13-5 (hecha), E1-11 (hecha) | E13-3 se hace en tres partes (D27): **1)** servidor con PostgreSQL y API de cuentas (E1), con los límites de inicio de sesión (E1-11, D28); **2)** bus de eventos del kernel, entrega duradera de los eventos, API de proyectos (E2, E3) y sacar una vez de sus proyectos a quien ya estaba expulsado (D25); **3)** interfaz web con las pantallas de E1 y E2, cerrada con D36. E3-5 (entrar en un proyecto con su código) va antes de la parte 3, porque el estado vacío de Mis proyectos la ofrece (D33). Después, E13-5: español e inglés. La biblioteca de interfaz es Leptos en modo CSR (D31). Los módulos que usen `CheckProjectPermission` (S4) deciden cómo ligan a ella su guardado (D26); el adaptador HTTP no la usa (D27). |
| S4     | Tareas y estados       | E5-1, E4-1, E4-2, E4-3, E4-8 (hechas)                                              | Módulos `issues` y `workflow`, con sus pantallas. En E4-2 se editan todos los campos menos el sprint, que llega en S5, y la versión, que queda fuera del MVP.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| S5     | Colaboración y sprints | E4-4, E4-7, E6-1, E6-2, E6-3 (hechas)                                              | Módulo `planning`, con el campo sprint de E4-2. En E4-4 entran los comentarios con formato. Las menciones llegan con los avisos (E9).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| S6     | Tablero y backlog      | E5-4, E6-4, E13-3 (cierre) (hechas)                                                | En E6-4 entra ordenar el backlog. El panel de épicas llegó en el S19 (D95). Al cerrar este sprint, el MVP del servidor está completo. E13-3 se cierra con el recorrido del MVP probado de punta a punta, en la API y en el navegador (D58).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| S7     | Modo local             | E13-1 (hecha)                                                                        | Escritorio con Tauri 2 sobre SQLite, con las mismas pantallas. El escritorio ejecuta dentro la API del servidor, alcanzada por un protocolo propio de Tauri, con una cuenta local que no inicia sesión (D63). Seis partes: la cuenta local, el modo local del adaptador HTTP, el cableado compartido, `apps/desktop`, la interfaz en modo local y el cierre con el recorrido y las mediciones. Se cierra con el recorrido a mano en macOS; los de Linux y Windows quedan pendientes antes de distribuir, junto con medir el arranque en frío después de reiniciar el sistema (D63). La página de diagnóstico del protocolo (`apps/desktop/probe`) se quitó al cerrar E13-1. El escritorio conectado (E13-2) y subir un proyecto local (E2-5) quedan fuera del MVP.                          |

El MVP completo (S1–S7) se publicó como la versión [v0.1.0](https://github.com/Jleonel18/Ceiba-Work/releases/tag/v0.1.0) el 15 de diciembre de 2026, desplegada en el servidor desde `main`. El escritorio todavía no tiene instaladores publicados: GitHub Actions ya los genera y los prueba en los tres sistemas (E13-6, D92). Antes de distribuirlo faltan los recorridos a mano en Linux y Windows, firmar las aplicaciones de macOS y Windows y medir el arranque en frío después de reiniciar (D63).

Después del MVP: las historias marcadas «—», las partes que quedan fuera y la épica E19 (registros y errores).

**S8 · Registros y errores**, el primer sprint después del MVP (D64): E19-1, E19-2, E19-3 y E19-4 (hechas), con los errores en el formato de la RFC 9457 y los registros con `tracing`; E19-4 entró porque sobró tiempo (D65): registros en JSON, métricas y salud.

**S9 · Lo que pide el uso diario** (D68): E2-3, E2-4 y E13-4 (hechas): cambiar y borrar un proyecto, copias diarias que se pueden restaurar, y HTTPS con un servidor que vuelve a arrancar solo. El escritorio tiene sus propias copias (D70).

**S10 · Plugins, poco a poco** (D71): E11-4 (hecha): las preguntas al empezar y la página «Plugins». E9-1 y E9-2 (hechas): el plugin de avisos (D72), también de los archivos adjuntos. E1-12 y E14-7 (hechas): conectar un asistente de IA por MCP, con tokens personales (D73). E12-1, E12-2 y E12-3 (hechas): el plugin de GitHub (D74). E15-1, E15-2 y E15-3 (hechas): el plugin de correo (D75). E14-1 a E14-4 (hechas): el plugin de IA (D76). Después, los demás plugins, uno a uno.

**S11 · El proyecto en el tiempo** (D77): E7-3 (hecha): el cronograma, una pestaña del núcleo que no necesita ningún plugin, con las épicas, sus tareas y los sprints sobre los días. Y E4-9 (hecha, D78): qué tareas bloquean a otra, con flechas entre sus barras.

**S12 · Gestión de plugins** (D79): E11-1 y E11-2 (hechas): los plugins que lleva el servidor, y borrar lo que guardó uno apagado. Y E11-3 (hecha, D80): los plugins que usa cada proyecto. E14-8 (hecha, D81): elegir el proveedor de la IA.

**S13 · Lo que guarda una tarea**: E4-6 (hecha, D82): archivos adjuntos a una tarea, con vista previa de las imágenes.

**S14 · Empezar con lo que pide el trabajo**: E2-7 (hecha, D83): las plantillas Kanban y seguimiento de errores, además de Scrum.

**S15 · Lo que entrega cada versión**: E7-1 (hecha, D84): las versiones de un proyecto, la de cada tarea y su publicación. Y E7-2 (hecha, D85): las notas de cada versión, que salen de sus tareas.

**S16 · Las reglas de cada proyecto**: E2-6 (hecha, D86): varios sprints a la vez, qué pasa con las subtareas de una tarea borrada y si se publica con tareas abiertas.

**S17 · Encontrar y cambiar en bloque**: E8-1, E8-2 y E8-3 (hechas, D87): buscar con un lenguaje de consultas, los filtros guardados y la lista con sus columnas. E8-4 (hecha, D88): cambiar o borrar muchas tareas a la vez. Y E8-5 (hecha, D89): exportar e importar CSV.

**S18 · Instalar el escritorio y descargar sus plugins**: primero E13-6 (empezada, D92), que crea el sitio desde el que se descarga todo, y después E11-5 a E11-9 (hechas, D93). La aplicación de escritorio deja de llevar dentro los plugins que no se usan: se descargan desde la página «Plugins». El servidor sigue igual, y los plugins de otras personas quedan para más adelante.

**S19 · Ver cómo va el proyecto**: el panel de épicas que faltaba de E6-4 (hecho, D95), E10-2 (la actividad del proyecto; hecha, D96) y E10-1 (burndown, velocidad y distribución; hecha, D97).

**S20 · El tablero de cada equipo**: E5-5 (hecha, D98): varios estados en una columna, con nombre propio. Y E5-2 (hecha, D99): un límite de tareas por columna, que se marca al pasarse. Y E5-3 (hecha, D100): tablero por sprints o continuo.

**S21 · Quién administra la organización**: E18-4 (hecha, D101): el owner y los admins nombran y quitan admins. Y E18-5 (hecha, D102): el owner transfiere la propiedad a otro miembro, que la acepta. Y E1-10 (hecha, D103): cada persona desactiva y reactiva su propia cuenta. Y E3-4 (hecha, D104): el owner y los admins ven todos los proyectos y pasan a ser admins de cualquiera.

**S22 · Varias organizaciones**: E18-2 (hecha, D105): cada persona se une a otras organizaciones del servidor con su código del equipo. Y E18-3 (hecha, D106): cambia de una a otra en su menú, y un enlace lleva a la organización de su proyecto. Y E18-1 (hecha, D107): crea la suya. Y E18-8 (hecha, D108): el owner o un admin cambia su nombre. Y E18-9 (hecha, D109): cada persona sale de una por su cuenta. Y E9-3 (hecha, D110): su menú dice cuántos avisos sin leer tiene en cada una.

Roles: el **servidor** solo aloja el sistema y no tiene roles en la aplicación; lo que es de alojamiento (HTTPS, copias, plug-ins instalados, servicio de correo) lo hace **quien opera el servidor**. En cada organización hay **owner**, **admin** y **miembro de la organización**; en cada proyecto, **admin del proyecto**, **miembro** y **solo lectura**. «Usuario» es cualquier persona con cuenta. «Sistema» se usa para reglas automáticas.

## Núcleo

### E1 · Cuentas

| ID    | Sprint | Historia                                                                                                                                                                                                                                                                                                                                                                                                   | Hecha |
| ----- | ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E1-1  | S1     | Como **primera persona** en un servidor nuevo, quiero crear mi cuenta con nombre de usuario, correo y contraseña, y mi organización con su nombre, y quedar como su owner.                                                                                                                                                                                                                                 | ✅    |
| E1-2  | S1     | Como **persona del equipo**, quiero registrarme con el código del equipo de una organización y mi correo, y entrar en ella como miembro, para que no entre cualquiera; el owner y los admins pueden ver el código para compartirlo.                                                                                                                                                                        | ✅    |
| E1-3  | S1     | Como **usuario**, quiero iniciar sesión con mi nombre de usuario, que la sesión dure 30 días, y ver y cerrar mis sesiones en cada dispositivo.                                                                                                                                                                                                                                                             | ✅    |
| E1-4  | S1     | Como **usuario**, quiero cambiar mi contraseña escribiendo la actual, y que se cierren mis demás sesiones.                                                                                                                                                                                                                                                                                                 | ✅    |
| E1-5  | S1     | Como **miembro de la organización**, quiero ver quién pertenece a ella; el correo de cada persona solo lo ven ella, el owner y los admins.                                                                                                                                                                                                                                                                 | ✅    |
| E1-6  | S1     | Como **owner o admin de la organización**, quiero generar un código de un solo uso para que un miembro que olvidó su contraseña elija una nueva, sin que yo llegue a conocerla; solo si esa persona no pertenece a otra organización ni es owner de ninguna.                                                                                                                                               | ✅    |
| E1-7  | S1     | Como **owner o admin de la organización**, quiero expulsar a un miembro y poder readmitirlo, sin borrar su historial.                                                                                                                                                                                                                                                                                      | ✅    |
| E1-8  | S2     | Como **owner o admin de la organización**, quiero regenerar el código del equipo.                                                                                                                                                                                                                                                                                                                          | ✅    |
| E1-9  | —      | (Última de E1, cuando exista la API pública) Como **owner o admin de la organización**, quiero crear cuentas de servicio con tokens de API para que agentes y aplicaciones externas entren en mi organización con permisos limitados. Es del núcleo porque es autenticación; los agentes y aplicaciones que usan el token son plug-ins (E14-5, E16).                                                       |       |
| E1-10 | S21    | Como **usuario**, quiero desactivar mi propia cuenta en todo el servidor y poder reactivarla con mi nombre de usuario y mi contraseña; si soy owner de una organización, antes tengo que transferir la propiedad.                                                                                                                                                                                          | ✅    |
| E1-11 | S3     | Como **sistema**, quiero limitar los intentos de inicio de sesión —por cuenta, con esperas que crecen tras 5 fallos seguidos, y por dirección de origen— y cuántas contraseñas se comprueban a la vez, para que nadie adivine contraseñas a fuerza de probar ni tumbe el servidor; y que quien ya entró desde un dispositivo siga pudiendo entrar desde él aunque alguien falle a propósito con su nombre. | ✅    |
| E1-12 | S10    | Como **miembro**, quiero crear tokens personales que solo dejen ver o también cambiar, y revocarlos, para que una aplicación actúe como yo sin darle mi contraseña.                                                                                                                                                                                                                                        | ✅   |

### E2 · Proyectos

| ID   | Sprint       | Historia                                                                                                                                                                                         | Hecha |
| ---- | ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----- |
| E2-1 | S2 · parcial | Como **miembro de la organización**, quiero crear en ella un proyecto desde una plantilla (Scrum, Kanban o seguimiento de errores) y quedar como su admin.                                       | ✅    |
| E2-2 | S2           | Como **usuario**, quiero ver mis proyectos y cambiar de uno a otro.                                                                                                                              | ✅    |
| E2-3 | S9           | Como **admin del proyecto**, quiero borrar un proyecto.                                                                                                                                          | ✅    |
| E2-4 | S9           | Como **admin del proyecto**, quiero cambiar el nombre, la clave y la descripción del proyecto, y que las claves antiguas sigan funcionando como alias.                                           | ✅    |
| E2-5 | —            | Como **miembro de la organización**, quiero subir a ella un proyecto que tenía en modo local y quedar como su admin.                                                                             |       |
| E2-6 | S16          | Como **admin del proyecto**, quiero decidir las reglas del proyecto: sprints en paralelo, qué pasa con las subtareas al borrar una tarea y si se puede publicar una versión con tareas abiertas. | ✅   |
| E2-7 | S14          | Como **miembro de la organización**, quiero crear un proyecto desde las plantillas Kanban y seguimiento de errores, además de Scrum, para empezar con los estados que necesita ese trabajo. | ✅   |

### E3 · Miembros y permisos

| ID   | Sprint | Historia                                                                                                                                                                                              | Hecha |
| ---- | ------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E3-1 | S2     | Como **admin del proyecto**, quiero añadir y quitar miembros del proyecto.                                                                                                                            | ✅    |
| E3-2 | S2     | Como **admin del proyecto**, quiero dar a cada persona un papel (admin, miembro o solo lectura).                                                                                                      | ✅    |
| E3-3 | S2     | Como **sistema**, quiero rechazar las acciones que el rol de alguien no permite, y que siempre quede al menos un admin en cada proyecto y exactamente un owner en cada organización.                  | ✅    |
| E3-4 | S21    | Como **owner o admin de la organización**, quiero poder administrar cualquier proyecto de mi organización para rescatar los que se queden sin admin.                                                  | ✅    |
| E3-5 | S3     | Como **miembro de la organización**, quiero entrar en un proyecto de ella con el código del proyecto y quedar como miembro; el admin del proyecto puede ver el código para compartirlo y regenerarlo. | ✅    |

### E4 · Tareas (incidencias)

| ID   | Sprint       | Historia                                                                                                                          | Hecha |
| ---- | ------------ | --------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E4-1 | S4           | Como **miembro**, quiero crear épicas, historias, tareas, errores y subtareas.                                                    | ✅    |
| E4-2 | S4 · parcial | Como **miembro**, quiero editar los campos de una tarea: asignado, prioridad, puntos, sprint, épica, versión, etiquetas y fechas. | ✅    |
| E4-3 | S4           | Como **miembro**, quiero cambiar el estado de una tarea.                                                                          | ✅    |
| E4-4 | S5 · parcial | Como **miembro**, quiero comentar con formato y mencionar con @nombre.                                                            | ✅    |
| E4-5 | —            | Como **miembro**, quiero registrar tiempo trabajado.                                                                              |       |
| E4-6 | S13          | Como **miembro**, quiero adjuntar archivos y ver una vista previa de las imágenes.                                                | ✅    |
| E4-7 | S5           | Como **miembro**, quiero observar una tarea y ver su historial de cambios.                                                        | ✅    |
| E4-8 | S4           | Como **miembro**, quiero eliminar una tarea.                                                                                      | ✅    |
| E4-9 | S11          | Como **miembro**, quiero decir qué tareas bloquean a otra, y verlo en el tablero y en el cronograma.                              | ✅    |

### E5 · Flujo de trabajo y tablero

| ID   | Sprint | Historia                                                                                                                                                               | Hecha |
| ---- | ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E5-1 | S4     | Como **admin del proyecto**, quiero definir los estados del flujo, cada uno con su grupo (por hacer, en curso, hecho), y marcar cuál es el estado «hecho» por defecto. | ✅    |
| E5-2 | S20    | Como **admin del proyecto**, quiero poner un límite de tareas por columna y que se marque en rojo al pasarse.                                                          | ✅    |
| E5-3 | S20    | Como **admin del proyecto**, quiero elegir entre tablero por sprint y Kanban continuo.                                                                                 | ✅    |
| E5-4 | S6     | Como **miembro**, quiero arrastrar tarjetas para cambiar su estado y su orden.                                                                                         | ✅    |
| E5-5 | S20    | Como **admin del proyecto**, quiero configurar las columnas del tablero y qué estados caen en cada una.                                                                | ✅     |

### E6 · Backlog y sprints

| ID   | Sprint       | Historia                                                                                        | Hecha                                              |
| ---- | ------------ | ----------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| E6-1 | S5           | Como **miembro**, quiero crear y editar sprints.                                                | ✅                                                 |
| E6-2 | S5           | Como **miembro**, quiero iniciar un sprint.                                                     | ✅                                                 |
| E6-3 | S5           | Como **miembro**, quiero cerrar un sprint y mover lo pendiente a otro.                          | ✅                                                 |
| E6-4 | S6 · parcial | Como **miembro**, quiero ordenar el backlog arrastrando y ver el panel de épicas con su avance. | ✅                                                 |

### E7 · Versiones y hoja de ruta

| ID   | Sprint | Historia                                                                   | Hecha |
| ---- | ------ | -------------------------------------------------------------------------- | ----- |
| E7-1 | S15      | Como **miembro**, quiero crear, editar y publicar versiones, y decir en cada tarea a qué versión pertenece.               | ✅   |
| E7-2 | S15      | Como **miembro**, quiero que las notas de versión se generen solas.        | ✅   |
| E7-3 | S11    | Como **miembro**, quiero ver las épicas en una hoja de ruta con su avance. | ✅    |

### E8 · Búsqueda, listas y datos en bloque

| ID   | Sprint | Historia                                                                                                                                      | Hecha |
| ---- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E8-1 | S17    | Como **usuario**, quiero buscar con un lenguaje tipo JQL, en español o en inglés, con ORDER BY.                                               | ✅    |
| E8-2 | S17    | Como **usuario**, quiero guardar filtros y compartirlos con el equipo.                                                                        | ✅    |
| E8-3 | S17    | Como **usuario**, quiero una vista de lista en la que pueda elegir las columnas.                                                              | ✅    |
| E8-4 | S17    | Como **miembro**, quiero cambiar o borrar muchas tareas a la vez.                                                                             | ✅    |
| E8-5 | S17    | Como **miembro**, quiero exportar e importar CSV, también los de Jira; los estados que no existan solo los puede crear un admin del proyecto. | ✅    |

### E9 · Avisos

Serán el primer plugin, junto con lo mínimo de E11 (D69).

| ID   | Sprint | Historia                                                                                                                        | Hecha |
| ---- | ------ | ------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E9-1 | S10    | Como **miembro**, quiero un aviso cuando me asignan, me mencionan o comentan, cambian el estado o adjuntan algo en lo que sigo. | ✅    |
| E9-2 | S10    | Como **usuario**, quiero ver la campana con los avisos no leídos y marcarlos como leídos.                                       | ✅    |
| E9-3 | S22    | Como **usuario** que pertenece a varias organizaciones, quiero ver en mi menú cuántos avisos sin leer tengo en cada una, y un punto en mi avatar si los hay en otra, para enterarme sin cambiar de organización; la campana sigue mostrando solo los de la abierta. | ✅    |

### E10 · Informes y actividad

| ID    | Sprint | Historia                                                                            | Hecha |
| ----- | ------ | ----------------------------------------------------------------------------------- | ----- |
| E10-1 | S19    | Como **miembro**, quiero ver el burndown, la velocidad y la distribución de tareas. | ✅    |
| E10-2 | S19    | Como **miembro**, quiero un registro de la actividad del proyecto.                  | ✅    |

### E13 · Plataforma

| ID    | Sprint | Historia                                                                                                                                                     | Hecha |
| ----- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----- |
| E13-1 | S7     | Como **usuario sin servidor**, quiero trabajar en modo local, con los datos guardados en una base SQLite en mi equipo.                                       | ✅    |
| E13-2 | —      | Como **usuario del escritorio**, quiero conectarme al servidor del equipo y ver los cambios al instante, también los míos antes de que el servidor confirme. |       |
| E13-3 | S3–S6  | Como **usuario**, quiero usar el sistema desde el navegador, conectado al servidor.                                                                          | ✅    |
| E13-4 | S9     | Como **quien opera el servidor**, quiero HTTPS, copias diarias automáticas y poder lanzar una copia manual.                                                  | ✅    |
| E13-5 | S3     | Como **usuario**, quiero la interfaz en español o en inglés.                                                                                                 | ✅    |
| E13-6 | S18    | Como **usuario sin servidor**, quiero instalar la aplicación de escritorio en macOS, Windows o Linux con un instalador firmado, para usarla sin compilarla. |       |

### E17 · Automatización

| ID    | Sprint | Historia                                                                                                                                                           | Hecha |
| ----- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----- |
| E17-1 | —      | Como **admin del proyecto**, quiero crear reglas del tipo «cuando pasa X, si se cumple Y, hacer Z», con disparadores del propio sistema y de los plug-ins activos. |       |

### E18 · Organizaciones

| ID    | Sprint | Historia                                                                                                                                                                                                                                                                       | Hecha |
| ----- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----- |
| E18-1 | S22    | Como **usuario**, quiero crear mi propia organización y quedar como su owner.                                                                                                                                                                                                  | ✅     |
| E18-2 | S22    | Como **usuario**, quiero unirme a otra organización con su código del equipo y entrar en ella como miembro.                                                                                                                                                                    | ✅     |
| E18-3 | S22    | Como **usuario** que pertenece a varias organizaciones, quiero cambiar de una a otra.                                                                                                                                                                                          | ✅     |
| E18-4 | S21    | Como **owner o admin de la organización**, quiero nombrar y quitar admins.                                                                                                                                                                                                     | ✅    |
| E18-5 | S21    | Como **owner**, quiero transferir la propiedad de la organización a otro miembro activo, que debe aceptarla; hasta entonces sigo siendo owner, y después quedo como admin. Hay una transferencia a la vez, vence a los 7 días, puedo cancelarla y el destino puede rechazarla. | ✅    |
| E18-6 | —      | Como **owner**, quiero eliminar mi organización.                                                                                                                                                                                                                               |       |
| E18-7 | —      | Como **quien opera el servidor**, quiero activar el registro abierto, para que cualquiera pueda crear su cuenta y su organización.                                                                                                                                             |       |
| E18-8 | S22    | Como **owner o admin de la organización**, quiero cambiar su nombre.                                                                                                                                                                                                           | ✅     |
| E18-9 | S22    | Como **miembro de la organización**, quiero salir de ella por mi cuenta, conservando mi cuenta y el historial de lo que hice; si soy su owner, antes tengo que transferir la propiedad.                                                                                        | ✅     |
| E18-10 | —     | Como **usuario** que pertenece a varias organizaciones, quiero que cada organización tenga su propia clave, única en el servidor, y ver y abrir cada proyecto con ella (`NORTE/CEI`), para saber de qué organización es cuando dos tienen un proyecto con la misma clave.      |       |

### E19 · Registros y errores

| ID    | Sprint | Historia                                                                                                                                                                                                                                                                                       | Hecha |
| ----- | ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E19-1 | S8     | Como **quien opera el servidor**, quiero registros (logs) estructurados con niveles (error, warn, info, debug, trace), y poder cambiar el nivel general y el de cada módulo sin recompilar, para diagnosticar problemas. Los registros nunca incluyen contraseñas, tokens, códigos ni correos. | ✅    |
| E19-2 | S8     | Como **quien opera el servidor**, quiero que cada petición lleve un identificador que aparezca en todos sus registros y en la respuesta de error, para seguir un fallo de principio a fin.                                                                                                     | ✅    |
| E19-3 | S8     | Como **usuario**, quiero que un error me diga en mi idioma si puedo corregirlo yo (dato inválido, sin permiso, no existe, alguien lo cambió antes) o si es un fallo del sistema. Un fallo del sistema se muestra sin detalles internos y con un código para reportarlo.                        | ✅    |
| E19-4 | S8     | Como **quien opera el servidor**, quiero registros en JSON, métricas básicas (peticiones, tiempos de respuesta, errores) y un punto de salud, para conectarlos a mi herramienta de monitoreo y saber cuándo escalar.                                                                           | ✅    |

## Integraciones (plug-ins)

### E11 · Plug-ins

| ID    | Sprint | Historia                                                                                                                                                                                         | Hecha |
| ----- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----- |
| E11-1 | S12    | Como **quien opera el servidor** (o usuario en modo local), quiero administrar qué plug-ins tendré instalados en mi sistema para no instalar plug-ins que no necesito y que no usaré.            | ✅    |
| E11-2 | S12    | Como **quien opera el servidor** (o usuario en modo local), quiero ser capaz de desinstalar cualquier plug-in si ya no lo veo necesario para el alcance del uso de la aplicación.                | ✅    |
| E11-3 | S12    | Como **admin del proyecto**, quiero activar y configurar en mi proyecto los plug-ins instalados.                                                                                                 | ✅    |
| E11-4 | S10    | Como **quien instala o despliega Ceiba**, quiero que al empezar me pregunte si es para mí o para mi equipo y qué plug-ins quiero, y poder cambiarlo después, para llevar solo lo que voy a usar. | ✅    |
| E11-5 | S18    | Como **usuario del escritorio**, quiero descargar desde la página «Plugins» solo los plug-ins que voy a usar, para que la aplicación no lleve dentro los demás.                                  | ✅    |
| E11-6 | S18    | Como **usuario del escritorio**, quiero que solo se instalen plug-ins publicados por Ceiba y sin alterar, para que nadie meta otro programa en mi equipo.                                        | ✅    |
| E11-7 | S18    | Como **usuario del escritorio**, quiero quitar de mi equipo un plug-in descargado y decidir si conservo sus datos, para recuperar el espacio.                                                    | ✅    |
| E11-8 | S18    | Como **usuario del escritorio**, quiero que mis plug-ins sigan funcionando cuando actualizo la aplicación y que sin conexión todo lo demás funcione, para no quedarme a medias.                  | ✅    |
| E11-9 | S18    | Como **usuario del escritorio**, quiero que el asistente de IA también se descargue aparte, para no llevarlo si no lo uso.                                                                       | ✅    |

### E12 · Integración con GitHub

| ID    | Sprint | Historia                                                                                                                                            | Hecha |
| ----- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E12-1 | S10    | Como **admin del proyecto**, quiero conectar y desconectar repositorios.                                                                            | ✅    |
| E12-2 | S10    | Como **miembro**, quiero ver las ramas, commits y PR (con CI y aprobaciones) vinculados a una tarea por su clave (`APP-12`).                        | ✅    |
| E12-3 | S10    | Como **sistema**, quiero sincronizar con GitHub cada N minutos.                                                                                     | ✅    |
| E12-4 | —      | Como **sistema**, quiero recibir webhooks firmados y aplicarlos.                                                                                    |       |
| E12-5 | —      | Como **miembro**, quiero usar commits inteligentes (`#done #comment #time`); `#done` mueve la tarea al estado «hecho» por defecto del proyecto.     |       |
| E12-6 | —      | Como **admin del proyecto**, quiero reglas de automatización del tipo «PR fusionado → mover a Hecho», creadas con el motor de automatización (E17). |       |
| E12-7 | —      | Como **miembro**, quiero crear una rama o un issue desde una tarea, importar issues y vincular un issue existente.                                  |       |
| E12-8 | —      | Como **usuario**, quiero vincular mi usuario de GitHub con mi cuenta para que mis commits inteligentes queden a mi nombre y respeten mis permisos.  |       |

### E14 · Inteligencia artificial

| ID    | Sprint | Historia                                                                                                                                                                          | Hecha |
| ----- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E14-1 | S10    | Como **miembro**, quiero usar la Inteligencia Artificial Generativa para generar historias de usuario de forma más interactiva.                                                   | ✅     |
| E14-2 | S10    | Como **owner o admin de la organización**, quiero conectar un proveedor de inteligencia artificial con la API Key de mi organización para integrarlo a nuestro sistema de tareas. | ✅     |
| E14-3 | S10    | Como **miembro**, quiero que el modelo conectado haga resúmenes de los proyectos y dé ideas para generar historias de usuario.                                                    | ✅     |
| E14-4 | S10    | Como **miembro**, quiero un chat integrado en la aplicación, conectado al modelo de IA, para preguntar cosas referentes al proyecto.                                              | ✅     |
| E14-5 | —      | Como **agente de IA externo**, quiero entrar con el token de una cuenta de servicio (E1-9) para tener observabilidad solo de los proyectos asignados.                             |       |
| E14-6 | —      | (Futuro) Como **owner o admin de la organización**, quiero contratar el servicio de IA de Ceiba en lugar de traer nuestra propia API Key.                                         |       |
| E14-7 | S10    | Como **miembro**, quiero conectar mi asistente de IA (como Claude Code) por MCP para que lea, cree, edite, mueva y comente tareas con mis permisos.                               | ✅    |
| E14-8 | S12    | Como **owner o admin de la organización**, quiero elegir el proveedor del asistente de IA (Claude, OpenAI, Gemini o DeepSeek) y conectar la API Key que ya tengo en él, para usar el que mejor me convenga por precio o capacidad. | ✅    |
| E14-9 | —      | Como **miembro**, quiero que mi asistente de IA lea por MCP mis avisos de la organización de su token, cada uno con su tarea y su motivo, sin marcarlos como leídos, para preguntarle qué tengo pendiente.                         |      |

### E15 · Correo

| ID    | Sprint | Historia                                                                                                                                                | Hecha |
| ----- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E15-1 | S10    | Como **quien opera el servidor**, quiero poder conectar un servicio de correo para poder comunicar a los usuarios sobre los estados de sus actividades. | ✅     |
| E15-2 | S10    | Como **usuario**, quiero recibir en mi correo las notificaciones de mis actividades en el programa.                                                     | ✅     |
| E15-3 | S10    | Como **usuario**, quiero poder no recibir avisos por correo, porque no los veo necesarios para trabajar en la aplicación.                               | ✅     |

### E16 · Plug-ins futuros

| ID    | Sprint | Historia                                                                                                                                                                                                                                                 | Hecha |
| ----- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E16-1 | —      | Como **desarrollador del sistema**, quiero poder tener un sistema lo suficientemente desacoplado para poder añadir plug-ins conforme el negocio quiera.                                                                                                  |       |
| E16-2 | —      | Como **desarrollador del sistema**, quiero poder integrar fácilmente esta app con las demás aplicaciones de la suite Ceiba (herramientas para desarrolladores que se crearán en el futuro, al estilo de la suite de Atlassian) para tener control total. |       |
| E16-3 | —      | Como **desarrollador del sistema**, quiero poder integrarlo con aplicaciones externas no listadas en estas historias de usuario para poder tener la posibilidad de escalar el sistema más fácil.                                                         |       |
