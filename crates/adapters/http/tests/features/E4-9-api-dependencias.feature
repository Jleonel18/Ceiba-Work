# language: es
@E4-9
Característica: Decir qué tareas bloquean a otra mediante la API
  Como miembro del proyecto
  quiero decir por HTTP qué tareas hay que terminar antes que otra.

  Es un campo más del `PUT` de una tarea (D78): `blocked_by` con los
  identificadores de todas las que la bloquean; un cuerpo sin él deja las que
  tenga. La tarea de la API lleva su `blocked_by`.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-30T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Diseñar"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar"

  Escenario: Un miembro lo dice, y la lista y el historial lo cuentan
    Dado que el reloj avanza un segundo
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Publicar", "blocked_by": ["<APP-1>"]}
    Entonces el servidor responde 200
    Y a la tarea de la respuesta la bloquean "APP-1"
    Y la tarea de la respuesta está en la revisión 2
    Cuando "sara" consulta las tareas del proyecto "APP"
    Entonces a la tarea "APP-2" de la lista la bloquean "APP-1"
    Y a la tarea "APP-1" de la lista no la bloquea ninguna
    Cuando "sara" consulta el historial del proyecto "APP" de la tarea "APP-2"
    Entonces la última entrada del historial cambia "blocked_by" a la tarea "APP-1"

  Escenario: Un cuerpo que no lo dice lo deja como estaba, y una lista vacía lo quita
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Publicar", "blocked_by": ["<APP-1>"]}
    Y "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 2, "title": "Publicar la app"}
    Entonces a la tarea de la respuesta la bloquean "APP-1"
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 3, "title": "Publicar la app", "blocked_by": []}
    Entonces a la tarea de la respuesta no la bloquea ninguna

  Escenario: Una tarea no se espera a sí misma
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Publicar", "blocked_by": ["<APP-2>"]}
    Entonces el servidor responde 422 con el error "blocked_by_itself"
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Publicar", "blocked_by": ["<APP-1>"]}
    Y "sara" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 1, "title": "Diseñar", "blocked_by": ["<APP-2>"]}
    Entonces el servidor responde 422 con el error "blocked_in_circle"

  Esquema del escenario: Una tarea que no es del proyecto no se encuentra
    Cuando "sara" edita en el proyecto "APP" la tarea "APP-2" con el cuerpo {"revision": 1, "title": "Publicar", "blocked_by": ["<tarea>"]}
    Entonces el servidor responde 404 con el error "blocker_not_found"

    Ejemplos:
      | tarea                                |
      | no-es-un-uuid                        |
      | 0193a9a0-0000-7000-8000-0000000000ff |
