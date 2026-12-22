# language: es
@E4-2 @E13-3
Característica: Editar los campos de una tarea desde el navegador
  Como miembro del proyecto
  quiero editar el asignado, la prioridad, los puntos, la épica, las etiquetas
  y las fechas de una tarea desde el navegador.

  La ruta cuelga del proyecto: `PUT /organizations/{org}/projects/{project}/issues/{issue}`
  (E4-2). Pide poder escribir en el proyecto y la tarea tiene que ser de ese
  proyecto, o responde «no se encuentra». El cuerpo lleva todos los campos y
  la revisión desde la que se edita; si la tarea cambió mientras tanto,
  responde 409 `changed_meanwhile`. Las reglas viven en el dominio; aquí se
  comprueba que cada una tiene su código y que la respuesta trae la tarea
  guardada.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-20T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "epic" con el título "Acceso"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"

  Escenario: Un miembro edita todos los campos y recibe la tarea guardada
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Publicar la versión", "description": "Con **datos**", "parent_id": "<APP-1>", "priority": "high", "points": 5, "labels": ["backend", "urgente"], "start_date": "2026-12-01", "due_date": "2026-12-31"}
    Entonces el servidor responde 200
    Y la tarea de la respuesta está en la revisión 2
    Y la tarea de la respuesta tiene prioridad "high" y 5 puntos
    Y la tarea de la respuesta tiene la épica "APP-1"
    Y la tarea de la respuesta tiene las etiquetas "backend" y "urgente"
    Y la tarea de la respuesta tiene las fechas "2026-12-01" y "2026-12-31"
    Y la respuesta no se puede guardar en caché

  Escenario: Un miembro asigna la tarea a otra persona
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Publicar la aplicación", "assignee_id": "<luis>"}
    Entonces el servidor responde 200
    Y la tarea de la respuesta está asignada a "luis"

  Escenario: Una épica no lleva puntos
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 1, "title": "Acceso", "points": 3}
    Entonces el servidor responde 422 con el error "epic_with_points"

  Esquema del escenario: Cada regla de la edición tiene su código
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo <cuerpo>
    Entonces el servidor responde <estado> con el error "<código>"

    Ejemplos:
      | cuerpo                                                                 | estado | código              |
      | {"revision": 1, "title": "   "}                                        | 422    | issue_title_missing |
      | {"revision": 1, "title": "Algo", "priority": "urgent"}                 | 422    | unknown_priority    |
      | {"revision": 1, "title": "Algo", "labels": ["a", "A"]}                 | 422    | label_repeated      |
      | {"revision": 1, "title": "Algo", "labels": ["a,b"]}                    | 422    | label_invalid_character |
      | {"revision": 1, "title": "Algo", "labels": ["<33 letras>"]}            | 422    | label_too_long      |
      | {"revision": 1, "title": "Algo", "start_date": "31/12/2026"}           | 422    | invalid_date        |
      | {"revision": 1, "title": "Algo", "due_date": "+026-+1-+5"}             | 422    | invalid_date        |
      | {"revision": 1, "title": "Algo", "labels": ["a\\u0000b"]}               | 422    | label_invalid_character |
      | {"revision": 1, "title": "Algo", "description": "a\\u0000b"}            | 422    | issue_description_invalid_character |
      | {"revision": 1, "title": "Algo", "start_date": "2026-12-31", "due_date": "2026-12-01"} | 422 | start_after_due |
      | {"revision": 1, "title": "Algo", "assignee_id": "<ana>"}               | 422    | assignee_not_allowed |
      | {"revision": 9, "title": "Algo"}                                       | 409    | changed_meanwhile   |
      | {"revision": 1, "title": "Algo", "parent_id": "no-es-uuid"}            | 404    | parent_not_found    |

  Escenario: Una edición rechazada no cambia la tarea
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "", "priority": "high"}
    Entonces el servidor responde 422 con el error "issue_title_missing"
    Y la tarea "APP-2" del proyecto "APP" es una tarea de tipo "task" con el título "Publicar la aplicación" y la revisión 1

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Otra cosa"}
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Quien solo lee no edita
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Otra cosa"}
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: La tarea de otro proyecto no se encuentra
    Dado que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que el flujo del proyecto "WEB" ya está preparado
    Cuando "luis" edita en el proyecto "WEB" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Otra cosa"}
    Entonces el servidor responde 404 con el error "issue_not_found"

  Escenario: Una tarea que no es un identificador no se encuentra
    Cuando "sara" edita en el proyecto "APP" la tarea con el identificador "no-es-uuid" y el cuerpo {"revision": 1, "title": "Otra cosa"}
    Entonces el servidor responde 404 con el error "issue_not_found"
