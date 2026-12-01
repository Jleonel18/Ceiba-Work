# language: es
@E6-3 @E13-3
Característica: Cerrar un sprint mediante la API
  Como miembro del proyecto
  quiero cerrar el sprint activo por HTTP y elegir a dónde va lo que quedó
  sin terminar.

  `POST /organizations/{org}/projects/{project}/sprints/{sprint}/close` lleva
  la revisión leída y `move_to`: un sprint planificado del proyecto, o `null`
  para el backlog (D56). Responde el sprint cerrado. Las tareas sin terminar
  las mueve issues en reacción a `SprintClosed`; aquí se entrega al momento.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-30T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que el proyecto "APP" tiene el sprint activo "Sprint 1" con fechas
    Y que el proyecto "APP" tiene un sprint planificado llamado "Sprint 2" con inicio "2026-12-15" y fin "2026-12-28"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Revisar textos"
    Y que "sara" planificó la tarea "APP-1" del proyecto "APP" en el sprint "Sprint 1"
    Y que "sara" planificó la tarea "APP-2" del proyecto "APP" en el sprint "Sprint 1"
    Y que "sara" movió en el proyecto "APP" la tarea "APP-2" de "Por hacer" a "Hecho"

  Escenario: Cerrar responde el sprint cerrado y lleva lo pendiente al sprint elegido
    Cuando "sara" cierra en el proyecto "APP" el sprint "Sprint 1" con revisión 1 llevando lo pendiente a "Sprint 2"
    Entonces el servidor responde 200
    Y el sprint de la respuesta tiene el estado "closed" y revisión 2
    Y la respuesta no se puede guardar en caché
    Y la tarea "APP-1" del proyecto "APP" está en el sprint "Sprint 2"
    Y la tarea "APP-2" del proyecto "APP" está en el sprint "Sprint 1"

  Escenario: Lo pendiente puede volver al backlog
    Cuando "sara" cierra en el proyecto "APP" el sprint "Sprint 1" con revisión 1 llevando lo pendiente al backlog
    Entonces el servidor responde 200
    Y la tarea "APP-1" del proyecto "APP" no tiene sprint

  Escenario: Cerrado el sprint, ya se puede iniciar el siguiente
    Dado que "sara" cerró en el proyecto "APP" el sprint "Sprint 1" llevando lo pendiente a "Sprint 2"
    Cuando "sara" inicia el sprint "Sprint 2" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 200

  Escenario: Un sprint planificado no se cierra
    Cuando "sara" cierra en el proyecto "APP" el sprint "Sprint 2" con revisión 1 llevando lo pendiente al backlog
    Entonces el servidor responde 409 con el error "sprint_not_active"

  Escenario: Un sprint cerrado no se cierra otra vez
    Dado que "sara" cerró en el proyecto "APP" el sprint "Sprint 1" llevando lo pendiente a "Sprint 2"
    Cuando "sara" cierra en el proyecto "APP" el sprint "Sprint 1" con revisión 2 llevando lo pendiente al backlog
    Entonces el servidor responde 409 con el error "sprint_closed"

  Escenario: Una revisión antigua responde cambió mientras tanto
    Cuando "sara" cierra en el proyecto "APP" el sprint "Sprint 1" con revisión 5 llevando lo pendiente al backlog
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Esquema del escenario: El destino tiene que ser un sprint planificado del proyecto
    Cuando "sara" cierra en el proyecto "APP" el sprint "Sprint 1" con el cuerpo {"revision": 1, "move_to": "<destino>"}
    Entonces el servidor responde 422 con el error "destination_not_planned"

    Ejemplos:
      | destino           |
      | <sprint Sprint 1> |
      | <otro uuid>       |
      | no-es-un-uuid     |

  Escenario: Quien solo lee no cierra
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" cierra en el proyecto "APP" el sprint "Sprint 1" con revisión 1 llevando lo pendiente al backlog
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" cierra en el proyecto "APP" el sprint "Sprint 1" con revisión 1 llevando lo pendiente al backlog
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Falta la revisión en el cuerpo
    Cuando "sara" cierra en el proyecto "APP" el sprint "Sprint 1" con el cuerpo {"move_to": null}
    Entonces el servidor responde 400 con el error "malformed_request"
