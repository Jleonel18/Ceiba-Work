# language: es
@E6-2 @E13-3
Característica: Planificar una tarea en un sprint mediante la API
  Como miembro del proyecto
  quiero poner una tarea en un sprint o sacarla de él por HTTP.

  El sprint es un campo más del `PUT` de una tarea (D55): `sprint_id` con el
  identificador del sprint, o `null` para dejarla en el backlog; un cuerpo
  sin `sprint_id` deja la tarea en el sprint que tenga. La tarea de la API
  lleva su `sprint_id`.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-30T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que el proyecto "APP" tiene un sprint planificado llamado "Sprint 1" con inicio "2026-12-01" y fin "2026-12-14"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "epic" con el título "Acceso"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"

  Escenario: Un miembro planifica una tarea y la recibe con su sprint
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Publicar la aplicación", "sprint_id": "<sprint Sprint 1>"}
    Entonces el servidor responde 200
    Y la tarea de la respuesta está en el sprint "Sprint 1"
    Y la tarea de la respuesta está en la revisión 2

  Escenario: La lista de tareas lleva el sprint de cada una
    Dado que "sara" planificó la tarea "APP-2" del proyecto "APP" en el sprint "Sprint 1"
    Cuando "sara" consulta las tareas del proyecto "APP"
    Entonces la tarea "APP-2" de la lista está en el sprint "Sprint 1"
    Y la tarea "APP-1" de la lista no tiene sprint

  Escenario: Sin sprint la tarea vuelve al backlog
    Dado que "sara" planificó la tarea "APP-2" del proyecto "APP" en el sprint "Sprint 1"
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 2, "title": "Publicar la aplicación", "sprint_id": null}
    Entonces el servidor responde 200
    Y la tarea de la respuesta no tiene sprint

  Escenario: Una épica no se planifica en un sprint
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 1, "title": "Acceso", "sprint_id": "<sprint Sprint 1>"}
    Entonces el servidor responde 422 con el error "epic_with_sprint"

  Escenario: Una subtarea está en el sprint de su padre
    Dado que "sara" creó en el proyecto "APP" una subtarea con el título "Firmar" bajo la tarea "APP-2"
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-3" con el cuerpo {"revision": 1, "title": "Firmar", "parent_id": "<APP-2>", "sprint_id": "<sprint Sprint 1>"}
    Entonces el servidor responde 422 con el error "subtask_with_sprint"

  Esquema del escenario: Un sprint que no es del proyecto no se encuentra
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Publicar la aplicación", "sprint_id": "<sprint>"}
    Entonces el servidor responde 404 con el error "sprint_not_found"

    Ejemplos:
      | sprint        |
      | <otro uuid>   |
      | no-es-un-uuid |

  Escenario: A un sprint cerrado no va ninguna tarea
    Dado que el proyecto "APP" tiene un sprint cerrado llamado "Sprint 0"
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Publicar la aplicación", "sprint_id": "<sprint Sprint 0>"}
    Entonces el servidor responde 409 con el error "sprint_closed"

  Escenario: Un cuerpo sin sprint deja la tarea donde estaba
    Dado que "sara" planificó la tarea "APP-2" del proyecto "APP" en el sprint "Sprint 1"
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 2, "title": "Publicar la app"}
    Entonces el servidor responde 200
    Y la tarea de la respuesta está en el sprint "Sprint 1"

  Escenario: Una épica no se planifica ni en un sprint cerrado
    Dado que el proyecto "APP" tiene un sprint cerrado llamado "Sprint 0"
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 1, "title": "Acceso", "sprint_id": "<sprint Sprint 0>"}
    Entonces el servidor responde 422 con el error "epic_with_sprint"

