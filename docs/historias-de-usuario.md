# Historias de usuario

Copia de trabajo de las historias de usuario. **La fuente de verdad es Notion**: página [Historias de Usuario](https://app.notion.com/p/4104345fddd98036971fda297db1437b), dentro de «Jira Open Source». Si las dos difieren, manda Notion: actualiza este archivo en el mismo cambio que lo note.

Última sincronización con Notion: 12 de noviembre de 2026.

- Cita siempre el ID de la historia (`E4-3`) en ramas, commits, pull requests y escenarios.
- La columna «Hecha» marca las historias fusionadas en `develop` con todos sus escenarios en verde.
- Cómo se trabaja cada historia (BDD, ramas, commits): [CONTRIBUTING.md](../CONTRIBUTING.md) y decisión D16 de [decisiones.md](decisiones.md).

Roles: **admin del servidor** y **usuario** a nivel de servidor; **admin del proyecto**, **miembro** y **solo lectura** a nivel de proyecto. «Sistema» se usa para reglas automáticas.

## Núcleo

### E1 · Cuentas

| ID   | Historia                                                                                                                                                                                                                                                                                                            | Hecha |
| ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E1-1 | Como **primera persona** en un servidor nuevo, quiero crear mi cuenta con nombre de usuario, correo y contraseña, y quedar como admin del servidor.                                                                                                                                                                 | ✅     |
| E1-2 | Como **persona del equipo**, quiero registrarme con el código del equipo y mi correo para que no entre cualquiera; el admin del servidor puede ver el código para compartirlo.                                                                                                                                      | ✅     |
| E1-3 | Como **usuario**, quiero iniciar sesión con mi nombre de usuario, que la sesión dure 30 días, y ver y cerrar mis sesiones en cada dispositivo.                                                                                                                                                                      | ✅     |
| E1-4 | Como **usuario**, quiero cambiar mi contraseña escribiendo la actual, y que se cierren mis demás sesiones.                                                                                                                                                                                                          | ✅     |
| E1-5 | Como **usuario**, quiero ver quién tiene cuenta en el servidor; el correo de cada persona solo lo ven ella y el admin del servidor.                                                                                                                                                                                 | ✅     |
| E1-6 | Como **admin del servidor**, quiero generar un código de un solo uso para que un usuario que olvidó su contraseña elija una nueva, sin que yo llegue a conocerla.                                                                                                                                                   | ✅     |
| E1-7 | Como **admin del servidor**, quiero desactivar y reactivar cuentas sin borrar su historial.                                                                                                                                                                                                                         |       |
| E1-8 | Como **admin del servidor**, quiero regenerar el código del equipo.                                                                                                                                                                                                                                                 |       |
| E1-9 | (Última de E1, cuando exista la API pública) Como **admin del servidor**, quiero crear cuentas de servicio con tokens de API para que agentes y aplicaciones externas entren con permisos limitados. Es del núcleo porque es autenticación; los agentes y aplicaciones que usan el token son plug-ins (E14-5, E16). |       |

### E2 · Proyectos

| ID   | Historia                                                                                                                                                                                         | Hecha |
| ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----- |
| E2-1 | Como **usuario**, quiero crear un proyecto desde una plantilla (Scrum, Kanban o seguimiento de errores) y quedar como su admin.                                                                  |       |
| E2-2 | Como **usuario**, quiero ver mis proyectos y cambiar de uno a otro.                                                                                                                              |       |
| E2-3 | Como **admin del proyecto**, quiero borrar un proyecto.                                                                                                                                          |       |
| E2-4 | Como **admin del proyecto**, quiero cambiar el nombre, la clave y la descripción del proyecto, y que las claves antiguas sigan funcionando como alias.                                           |       |
| E2-5 | Como **usuario**, quiero subir al servidor un proyecto que tenía en modo local y quedar como su admin.                                                                                           |       |
| E2-6 | Como **admin del proyecto**, quiero decidir las reglas del proyecto: sprints en paralelo, qué pasa con las subtareas al borrar una tarea y si se puede publicar una versión con tareas abiertas. |       |

### E3 · Miembros y permisos

| ID   | Historia                                                                                                                                                   | Hecha |
| ---- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E3-1 | Como **admin del proyecto**, quiero añadir y quitar miembros del proyecto.                                                                                 |       |
| E3-2 | Como **admin del proyecto**, quiero dar a cada persona un papel (admin, miembro o solo lectura).                                                           |       |
| E3-3 | Como **sistema**, quiero rechazar las acciones que el papel de alguien no permite y que siempre quede al menos un admin en cada proyecto y en el servidor. |       |
| E3-4 | Como **admin del servidor**, quiero poder administrar cualquier proyecto para rescatar los que se queden sin admin.                                        |       |

### E4 · Tareas (incidencias)

| ID   | Historia                                                                                                                          | Hecha |
| ---- | --------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E4-1 | Como **miembro**, quiero crear épicas, historias, tareas, errores y subtareas.                                                    |       |
| E4-2 | Como **miembro**, quiero editar los campos de una tarea: asignado, prioridad, puntos, sprint, épica, versión, etiquetas y fechas. |       |
| E4-3 | Como **miembro**, quiero cambiar el estado de una tarea.                                                                          |       |
| E4-4 | Como **miembro**, quiero comentar con formato y mencionar con @nombre.                                                            |       |
| E4-5 | Como **miembro**, quiero registrar tiempo trabajado.                                                                              |       |
| E4-6 | Como **miembro**, quiero adjuntar archivos y ver una vista previa de las imágenes.                                                |       |
| E4-7 | Como **miembro**, quiero observar una tarea y ver su historial de cambios.                                                        |       |
| E4-8 | Como **miembro**, quiero eliminar una tarea.                                                                                      |       |

### E5 · Flujo de trabajo y tablero

| ID   | Historia                                                                                                                                                               | Hecha |
| ---- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E5-1 | Como **admin del proyecto**, quiero definir los estados del flujo, cada uno con su grupo (por hacer, en curso, hecho), y marcar cuál es el estado «hecho» por defecto. |       |
| E5-2 | Como **admin del proyecto**, quiero poner un límite de tareas por columna y que se marque en rojo al pasarse.                                                          |       |
| E5-3 | Como **admin del proyecto**, quiero elegir entre tablero por sprint y Kanban continuo.                                                                                 |       |
| E5-4 | Como **miembro**, quiero arrastrar tarjetas para cambiar su estado y su orden.                                                                                         |       |
| E5-5 | Como **admin del proyecto**, quiero configurar las columnas del tablero y qué estados caen en cada una.                                                                |       |

### E6 · Backlog y sprints

| ID   | Historia                                                                                        | Hecha |
| ---- | ----------------------------------------------------------------------------------------------- | ----- |
| E6-1 | Como **miembro**, quiero crear y editar sprints.                                                |       |
| E6-2 | Como **miembro**, quiero iniciar un sprint.                                                     |       |
| E6-3 | Como **miembro**, quiero cerrar un sprint y mover lo pendiente a otro.                          |       |
| E6-4 | Como **miembro**, quiero ordenar el backlog arrastrando y ver el panel de épicas con su avance. |       |

### E7 · Versiones y hoja de ruta

| ID   | Historia                                                                   | Hecha |
| ---- | -------------------------------------------------------------------------- | ----- |
| E7-1 | Como **miembro**, quiero crear, editar y publicar versiones.               |       |
| E7-2 | Como **miembro**, quiero que las notas de versión se generen solas.        |       |
| E7-3 | Como **miembro**, quiero ver las épicas en una hoja de ruta con su avance. |       |

### E8 · Búsqueda, listas y datos en bloque

| ID   | Historia                                                                                                                                      | Hecha |
| ---- | --------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E8-1 | Como **usuario**, quiero buscar con un lenguaje tipo JQL, en español o en inglés, con ORDER BY.                                               |       |
| E8-2 | Como **usuario**, quiero guardar filtros y compartirlos con el equipo.                                                                        |       |
| E8-3 | Como **usuario**, quiero una vista de lista en la que pueda elegir las columnas.                                                              |       |
| E8-4 | Como **miembro**, quiero cambiar o borrar muchas tareas a la vez.                                                                             |       |
| E8-5 | Como **miembro**, quiero exportar e importar CSV, también los de Jira; los estados que no existan solo los puede crear un admin del proyecto. |       |

### E9 · Avisos

| ID   | Historia                                                                                                                        | Hecha |
| ---- | ------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E9-1 | Como **miembro**, quiero un aviso cuando me asignan, me mencionan o comentan, cambian el estado o adjuntan algo en lo que sigo. |       |
| E9-2 | Como **usuario**, quiero ver la campana con los avisos no leídos y marcarlos como leídos.                                       |       |

### E10 · Informes y actividad

| ID    | Historia                                                                            | Hecha |
| ----- | ----------------------------------------------------------------------------------- | ----- |
| E10-1 | Como **miembro**, quiero ver el burndown, la velocidad y la distribución de tareas. |       |
| E10-2 | Como **miembro**, quiero un registro de la actividad del proyecto.                  |       |

### E13 · Plataforma

| ID    | Historia                                                                                                                                                     | Hecha |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----- |
| E13-1 | Como **usuario sin servidor**, quiero trabajar en modo local, con los datos guardados en una base SQLite en mi equipo.                                       |       |
| E13-2 | Como **usuario del escritorio**, quiero conectarme al servidor del equipo y ver los cambios al instante, también los míos antes de que el servidor confirme. |       |
| E13-3 | Como **usuario**, quiero usar el sistema desde el navegador, conectado al servidor.                                                                          |       |
| E13-4 | Como **admin del servidor**, quiero HTTPS, copias diarias automáticas y poder lanzar una copia manual.                                                       |       |
| E13-5 | Como **usuario**, quiero la interfaz en español o en inglés.                                                                                                 |       |

### E17 · Automatización

| ID    | Historia                                                                                                                                                           | Hecha |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----- |
| E17-1 | Como **admin del proyecto**, quiero crear reglas del tipo «cuando pasa X, si se cumple Y, hacer Z», con disparadores del propio sistema y de los plug-ins activos. |       |

## Integraciones (plug-ins)

### E11 · Plug-ins

| ID    | Historia                                                                                                                                                                         | Hecha |
| ----- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E11-1 | Como **admin del servidor** (o usuario en modo local), quiero administrar qué plug-ins tendré instalados en mi sistema para no instalar plug-ins que no necesito y que no usaré. |       |
| E11-2 | Como **admin del servidor** (o usuario en modo local), quiero ser capaz de desinstalar cualquier plug-in si ya no lo veo necesario para el alcance del uso de la aplicación.     |       |
| E11-3 | Como **admin del proyecto**, quiero activar y configurar en mi proyecto los plug-ins instalados.                                                                                 |       |

### E12 · Integración con GitHub

| ID    | Historia                                                                                                                                            | Hecha |
| ----- | --------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E12-1 | Como **admin del proyecto**, quiero conectar y desconectar repositorios.                                                                            |       |
| E12-2 | Como **miembro**, quiero ver las ramas, commits y PR (con CI y aprobaciones) vinculados a una tarea por su clave (`APP-12`).                        |       |
| E12-3 | Como **sistema**, quiero sincronizar con GitHub cada N minutos.                                                                                     |       |
| E12-4 | Como **sistema**, quiero recibir webhooks firmados y aplicarlos.                                                                                    |       |
| E12-5 | Como **miembro**, quiero usar commits inteligentes (`#done #comment #time`); `#done` mueve la tarea al estado «hecho» por defecto del proyecto.     |       |
| E12-6 | Como **admin del proyecto**, quiero reglas de automatización del tipo «PR fusionado → mover a Hecho», creadas con el motor de automatización (E17). |       |
| E12-7 | Como **miembro**, quiero crear una rama o un issue desde una tarea, importar issues y vincular un issue existente.                                  |       |
| E12-8 | Como **usuario**, quiero vincular mi usuario de GitHub con mi cuenta para que mis commits inteligentes queden a mi nombre y respeten mis permisos.  |       |

### E14 · Inteligencia artificial

| ID    | Historia                                                                                                                                              | Hecha |
| ----- | ----------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E14-1 | Como **miembro**, quiero usar la Inteligencia Artificial Generativa para generar historias de usuario de forma más interactiva.                       |       |
| E14-2 | Como **admin del servidor**, quiero conectar un proveedor de inteligencia artificial con mi propia API Key para integrarlo a mi sistema de tareas.    |       |
| E14-3 | Como **miembro**, quiero que el modelo conectado haga resúmenes de los proyectos y dé ideas para generar historias de usuario.                        |       |
| E14-4 | Como **miembro**, quiero un chat integrado en la aplicación, conectado al modelo de IA, para preguntar cosas referentes al proyecto.                  |       |
| E14-5 | Como **agente de IA externo**, quiero entrar con el token de una cuenta de servicio (E1-9) para tener observabilidad solo de los proyectos asignados. |       |
| E14-6 | (Futuro) Como **admin del servidor**, quiero contratar el servicio de IA de Ceiba en lugar de traer mi propia API Key.                                |       |

### E15 · Correo

| ID    | Historia                                                                                                                                           | Hecha |
| ----- | -------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E15-1 | Como **admin del servidor**, quiero poder conectar un servicio de correo para poder comunicar a los usuarios sobre los estados de sus actividades. |       |
| E15-2 | Como **usuario**, quiero recibir en mi correo las notificaciones de mis actividades en el programa.                                                |       |
| E15-3 | Como **usuario**, quiero poder no recibir avisos por correo, porque no los veo necesarios para trabajar en la aplicación.                          |       |

### E16 · Plug-ins futuros

| ID    | Historia                                                                                                                                                                                                                                                 | Hecha |
| ----- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- |
| E16-1 | Como **desarrollador del sistema**, quiero poder tener un sistema lo suficientemente desacoplado para poder añadir plug-ins conforme el negocio quiera.                                                                                                  |       |
| E16-2 | Como **desarrollador del sistema**, quiero poder integrar fácilmente esta app con las demás aplicaciones de la suite Ceiba (herramientas para desarrolladores que se crearán en el futuro, al estilo de la suite de Atlassian) para tener control total. |       |
| E16-3 | Como **desarrollador del sistema**, quiero poder integrarlo con aplicaciones externas no listadas en estas historias de usuario para poder tener la posibilidad de escalar el sistema más fácil.                                                         |       |
