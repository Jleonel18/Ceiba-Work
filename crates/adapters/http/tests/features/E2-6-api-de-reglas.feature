# language: es
@E2-6 @E13-3
Característica: Las reglas de un proyecto por la API
  Como admin de un proyecto
  quiero decidir sus reglas y que la API las cumpla.

  `PUT /organizations/{org}/projects/{project}/rules` cambia las tres a la
  vez y pide la revisión del proyecto que se leyó. El proyecto las trae en
  `rules`. Eliminar una tarea con subtareas pide `?subtasks=N`, cuántas se
  acepta perder: sin él responde como antes, 409 `issue_has_children` (D86).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-24T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"

  Escenario: El proyecto trae sus reglas y el admin las cambia
    Cuando "luis" abre el proyecto por la clave "APP"
    Entonces la respuesta trae las reglas {"parallel_sprints":false,"delete_with_subtasks":true,"release_with_open_issues":true}
    Cuando "luis" cambia las reglas del proyecto "APP" con el cuerpo {"parallel_sprints":true,"delete_with_subtasks":false,"release_with_open_issues":false,"revision":1}
    Entonces el servidor responde 200
    Y la respuesta trae las reglas {"parallel_sprints":true,"delete_with_subtasks":false,"release_with_open_issues":false}
    Y la respuesta no se puede guardar en caché

  Escenario: Un miembro no cambia las reglas
    Cuando "sara" cambia las reglas del proyecto "APP" con el cuerpo {"parallel_sprints":true,"delete_with_subtasks":true,"release_with_open_issues":true,"revision":1}
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" cambia las reglas del proyecto "APP" con el cuerpo {"parallel_sprints":true,"delete_with_subtasks":true,"release_with_open_issues":true,"revision":1}
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Una revisión antigua se rechaza
    Cuando "luis" cambia las reglas del proyecto "APP" con el cuerpo {"parallel_sprints":true,"delete_with_subtasks":true,"release_with_open_issues":true,"revision":7}
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: Falta una regla
    Cuando "luis" cambia las reglas del proyecto "APP" con el cuerpo {"parallel_sprints":true,"revision":1}
    Entonces el servidor responde 400 con el error "malformed_request"

  Escenario: Eliminar con subtareas pide decir cuántas
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "sara" creó en el proyecto "APP" una subtarea con el título "Firmar el paquete" bajo la tarea "APP-1"
    Cuando "sara" elimina en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 409 con el error "issue_has_children"
    Cuando "sara" elimina en el proyecto "APP" la tarea "APP-1" con la consulta "?subtasks=muchas"
    Entonces el servidor responde 400 con el error "malformed_request"
    Cuando "sara" elimina en el proyecto "APP" la tarea "APP-1" con la consulta "?subtasks=1"
    Entonces el servidor responde 204
    Y el proyecto "APP" ya no tiene la tarea "APP-1"
    Y el proyecto "APP" ya no tiene la tarea "APP-2"

  Escenario: Si las reglas lo impiden, la tarea no se elimina con sus subtareas
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "sara" creó en el proyecto "APP" una subtarea con el título "Firmar el paquete" bajo la tarea "APP-1"
    Y que "luis" ya cambió las reglas del proyecto "APP" con el cuerpo {"parallel_sprints":false,"delete_with_subtasks":false,"release_with_open_issues":true,"revision":1}
    Cuando "sara" elimina en el proyecto "APP" la tarea "APP-1" con la consulta "?subtasks=1"
    Entonces el servidor responde 409 con el error "issue_has_children"

  Escenario: Si las reglas lo impiden, una versión con tareas abiertas no se publica
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "luis" creó en el proyecto "APP" la versión "1.0"
    Y que "sara" puso la tarea "APP-1" del proyecto "APP" en la versión "1.0"
    Y que "luis" ya cambió las reglas del proyecto "APP" con el cuerpo {"parallel_sprints":false,"delete_with_subtasks":true,"release_with_open_issues":false,"revision":1}
    Cuando "luis" publica en el proyecto "APP" la versión "1.0" con el cuerpo {"revision":1}
    Entonces el servidor responde 409 con el error "version_has_open_issues"
