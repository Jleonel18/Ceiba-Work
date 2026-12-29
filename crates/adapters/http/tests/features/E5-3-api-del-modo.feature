# language: es
@E5-3 @E13-3
Característica: Elegir el modo del tablero desde el navegador
  Como admin del proyecto
  quiero elegir desde el navegador si el tablero va por sprints o es continuo.

  `PUT /organizations/{org}/projects/{project}/workflow/mode` recibe `mode`,
  `sprint` o `kanban`, y responde con el flujo como quedó guardado (D100).
  Con el tablero continuo no se inicia ningún sprint, y al ordenar el backlog
  `neighbour_sprint` dice en qué sprint se ve la vecina, o `null` si en
  ninguno.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-01T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"

  Escenario: El admin pasa el tablero a continuo y vuelve
    Cuando "luis" elige en el proyecto "APP" el tablero con el cuerpo {"mode": "kanban"}
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae un tablero "kanban" con las columnas "Por hacer", "En curso" y "Hecho"
    Cuando "sara" consulta el flujo del proyecto "APP"
    Entonces la respuesta trae un tablero "kanban" con las columnas "Por hacer", "En curso" y "Hecho"
    Cuando "luis" elige en el proyecto "APP" el tablero con el cuerpo {"mode": "sprint"}
    Entonces el servidor responde 200
    Y la respuesta trae un tablero "sprint" con las columnas "Por hacer", "En curso" y "Hecho"

  Esquema del escenario: Un cambio que no se puede hacer se rechaza con su código
    Cuando "<persona>" elige en el proyecto "APP" el tablero con el cuerpo <cuerpo>
    Entonces el servidor responde <estado> con el error "<error>"

    Ejemplos:
      | persona | cuerpo              | estado | error                |
      | luis    | {"mode": "sprint"}  | 409    | board_mode_unchanged |
      | luis    | {"mode": "scrumban"}| 422    | unknown_board_mode   |
      | luis    | {}                  | 400    | malformed_request    |
      | sara    | {"mode": "kanban"}  | 403    | not_allowed          |
      | ana     | {"mode": "kanban"}  | 404    | project_not_found    |

  Escenario: Con un sprint activo responde sprint_active
    Dado que el proyecto "APP" tiene el sprint activo "Sprint 1" con fechas
    Cuando "luis" elige en el proyecto "APP" el tablero con el cuerpo {"mode": "kanban"}
    Entonces el servidor responde 409 con el error "sprint_active"

  Escenario: Con el tablero continuo no se inicia un sprint
    Dado que el proyecto "APP" tiene un sprint planificado llamado "Sprint 1" con inicio "2026-12-07" y fin "2026-12-18"
    Y que "luis" eligió en el proyecto "APP" el tablero con el cuerpo {"mode": "kanban"}
    Cuando "sara" inicia el sprint "Sprint 1" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 409 con el error "board_without_sprints"

  Escenario: Se ordena junto a una vecina de un sprint planificado
    Dado que el proyecto "APP" tiene un sprint planificado llamado "Sprint 1" con inicio "2026-12-07" y fin "2026-12-18"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Preparar la versión"
    Y que "sara" planificó la tarea "APP-2" del proyecto "APP" en el sprint "Sprint 1"
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {"after": "<APP-2>", "neighbour_sprint": "<sprint Sprint 1>"}
    Entonces el servidor responde 200
    Y la tarea de la respuesta queda después de "APP-2"
    Y la tarea de la respuesta está en la revisión 1

  Escenario: Se ordena una tarea de un sprint junto a una sin sprint
    Dado que el proyecto "APP" tiene un sprint planificado llamado "Sprint 1" con inicio "2026-12-07" y fin "2026-12-18"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Preparar la versión"
    Y que "sara" planificó la tarea "APP-2" del proyecto "APP" en el sprint "Sprint 1"
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-2" con el cuerpo {"before": "<APP-1>", "neighbour_sprint": null}
    Entonces el servidor responde 200
    Y la tarea de la respuesta queda antes de "APP-1"
    Y la tarea de la respuesta está en el sprint "Sprint 1"

  Esquema del escenario: Una vecina que no está donde dice la petición
    Dado que el proyecto "APP" tiene un sprint planificado llamado "Sprint 1" con inicio "2026-12-07" y fin "2026-12-18"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Preparar la versión"
    Y que "sara" planificó la tarea "APP-2" del proyecto "APP" en el sprint "Sprint 1"
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo <cuerpo>
    Entonces el servidor responde 409 con el error "changed_meanwhile"

    Ejemplos:
      | cuerpo                                                 |
      | {"after": "<APP-2>"}                                   |
      | {"after": "<APP-2>", "neighbour_sprint": null}         |
      | {"after": "<APP-2>", "neighbour_sprint": "<otro uuid>"} |
      | {"after": "<APP-2>", "neighbour_sprint": "no-es-uuid"} |

  Escenario: Quien solo lee recibe not_allowed aunque el sprint no sea un UUID
    Dado que "luis" añadió a "ana" al proyecto "APP" con el papel "read_only"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Cuando "ana" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {"after": "<APP-1>", "neighbour_sprint": "no-es-uuid"}
    Entonces el servidor responde 403 con el error "not_allowed"
