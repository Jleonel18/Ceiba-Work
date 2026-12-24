# language: es
@E7-1 @E13-3
Característica: API de versiones
  Como miembro del proyecto
  quiero gestionar las versiones y la versión de cada tarea mediante la API.

  Las rutas cuelgan de `/organizations/{org}/projects/{project}/versions`.
  Crear, editar y publicar piden `ManagePlanning`; listar pide `ViewProject`.
  La tarea lleva su `version_id`; en su `PUT`, `null` la deja sin versión y un
  cuerpo sin el campo conserva la que tenga (D84).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-24T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "read_only"
    Y que "luis" creó en el proyecto "APP" la versión "1.0"
    Y que "luis" creó en el proyecto "APP" la versión "1.1"
    Y que "luis" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"

  Escenario: Crear una versión devuelve el objeto completo
    Cuando "luis" crea en el proyecto "APP" una versión con el cuerpo {"name":" 2.0 ","description":"Acceso","release_date":"2027-01-15"}
    Entonces el servidor responde 201
    Y la versión de la respuesta tiene {"name":"2.0","description":"Acceso","release_date":"2027-01-15","state":"unreleased","released_at":null,"revision":1}

  Escenario: Quien solo lee lista las versiones
    Cuando "sara" lista las versiones del proyecto "APP"
    Entonces el servidor responde 200
    Y la lista trae las versiones "1.0" y "1.1"

  Esquema del escenario: Un cuerpo que no vale
    Cuando "luis" crea en el proyecto "APP" una versión con el cuerpo <cuerpo>
    Entonces el servidor responde <estado> con el código "<código>"

    Ejemplos:
      | cuerpo                                      | estado | código                 |
      | {"name":"  "}                               | 422    | version_name_missing   |
      | {"name":"1.0"}                              | 409    | version_name_taken     |
      | {"name":"2.0","release_date":"15/01/2027"}  | 422    | version_date_malformed |

  Escenario: Quien solo lee no crea versiones
    Cuando "sara" crea en el proyecto "APP" una versión con el cuerpo {"name":"2.0"}
    Entonces el servidor responde 403 con el código "not_allowed"

  Escenario: Editar una versión
    Cuando "luis" edita en el proyecto "APP" la versión "1.0" con el cuerpo {"revision":1,"name":"1.0.1"}
    Entonces el servidor responde 200
    Y la versión de la respuesta tiene {"name":"1.0.1","description":null,"release_date":null,"revision":2}

  Escenario: Editar desde una revisión antigua
    Cuando "luis" edita en el proyecto "APP" la versión "1.0" con el cuerpo {"revision":7,"name":"1.0.1"}
    Entonces el servidor responde 409 con el código "changed_meanwhile"

  Escenario: Una versión con un identificador que no vale no se encuentra
    Cuando "luis" edita en el proyecto "APP" la versión con identificador "abc" con el cuerpo {"revision":1,"name":"X"}
    Entonces el servidor responde 404 con el código "version_not_found"

  Escenario: Poner una tarea en una versión y quitarla
    Cuando "luis" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 1, "title": "Publicar la aplicación", "version_id": "<versión 1.0>"}
    Entonces el servidor responde 200
    Y la tarea de la respuesta está en la versión "1.0"
    Cuando "luis" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 2, "title": "Publicar ya"}
    Entonces la tarea de la respuesta está en la versión "1.0"
    Cuando "luis" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 3, "title": "Publicar ya", "version_id": null}
    Entonces la tarea de la respuesta no tiene versión

  Escenario: Una versión que no existe no se encuentra
    Cuando "luis" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 1, "title": "Publicar la aplicación", "version_id": "abc"}
    Entonces el servidor responde 404 con el código "version_not_found"

  Escenario: Publicar lleva la tarea abierta a la versión elegida
    Dado que "luis" puso la tarea "APP-1" del proyecto "APP" en la versión "1.0"
    Cuando "luis" publica en el proyecto "APP" la versión "1.0" con el cuerpo {"revision":1,"move_to":"<versión 1.1>"}
    Entonces el servidor responde 200
    Y la versión de la respuesta tiene {"name":"1.0","state":"released","released_at":"2026-12-24T15:00:00Z","revision":2}
    Cuando "sara" consulta las tareas del proyecto "APP"
    Entonces la tarea "APP-1" de la lista está en la versión "1.1"

  Escenario: Una versión publicada no se edita, no se publica otra vez y no admite tareas
    Dado que "luis" publicó en el proyecto "APP" la versión "1.0"
    Cuando "luis" edita en el proyecto "APP" la versión "1.0" con el cuerpo {"revision":2,"name":"X"}
    Entonces el servidor responde 409 con el código "version_released"
    Cuando "luis" publica en el proyecto "APP" la versión "1.0" con el cuerpo {"revision":2}
    Entonces el servidor responde 409 con el código "version_released"
    Cuando "luis" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 1, "title": "Publicar la aplicación", "version_id": "<versión 1.0>"}
    Entonces el servidor responde 409 con el código "version_released"

  Escenario: El destino de lo abierto tiene que ser una versión sin publicar
    Cuando "luis" publica en el proyecto "APP" la versión "1.0" con el cuerpo {"revision":1,"move_to":"abc"}
    Entonces el servidor responde 422 con el código "destination_not_unreleased"
