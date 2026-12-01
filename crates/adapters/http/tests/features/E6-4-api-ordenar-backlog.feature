# language: es
@E6-4 @E13-3
Característica: Ordenar el backlog desde la API
  Como miembro del proyecto
  quiero cambiar el orden de las tareas de un sprint o del backlog
  desde el navegador.

  `PUT …/issues/{issue}/rank` lleva exactamente una vecina, `after` o
  `before` (D57). La vecina tiene que estar en el mismo sprint que la tarea,
  o, como ella, en ninguno; su estado no importa. Ordenar no cambia el
  estado ni la revisión, y el rango es el mismo del tablero (D54).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-01T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que el proyecto "APP" tiene un sprint planificado llamado "Sprint 1" con inicio "2026-12-07" y fin "2026-12-18"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Preparar la versión"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Revisar los textos"

  Escenario: Ordenar después de una vecina del backlog en otro estado responde 200 con la tarea
    Dado que "sara" movió en el proyecto "APP" la tarea "APP-3" de "Por hacer" a "En curso"
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {"after": "<APP-3>"}
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la tarea de la respuesta queda después de "APP-3"
    Y la tarea de la respuesta está en el estado "Por hacer" del proyecto "APP"
    Y la tarea de la respuesta está en la revisión 1

  Escenario: Ordenar antes de una vecina del backlog en otro estado responde 200 con la tarea
    Dado que "sara" movió en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "En curso"
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-3" con el cuerpo {"before": "<APP-1>"}
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la tarea de la respuesta queda antes de "APP-1"
    Y la tarea de la respuesta está en el estado "Por hacer" del proyecto "APP"
    Y la tarea de la respuesta está en la revisión 1

  Escenario: Se ordena dentro de un sprint
    Dado que "sara" planificó la tarea "APP-1" del proyecto "APP" en el sprint "Sprint 1"
    Y que "sara" planificó la tarea "APP-2" del proyecto "APP" en el sprint "Sprint 1"
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {"after": "<APP-2>"}
    Entonces el servidor responde 200
    Y la tarea de la respuesta queda después de "APP-2"
    Y la tarea de la respuesta está en el sprint "Sprint 1"
    Y la tarea de la respuesta está en la revisión 2

  Escenario: Una vecina de un sprint para una tarea del backlog responde changed_meanwhile
    Dado que "sara" planificó la tarea "APP-2" del proyecto "APP" en el sprint "Sprint 1"
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {"after": "<APP-2>"}
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: Una vecina que no es un UUID responde changed_meanwhile
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {"before": "no-es-uuid"}
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: Un hueco agotado responde rank_exhausted
    Dado que en el estado "Por hacer" del proyecto "APP" las tareas "APP-100" y "APP-101" no dejan hueco entre ellas
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {"after": "<APP-100>"}
    Entonces el servidor responde 409 con el error "rank_exhausted"

  Escenario: Una épica no se ordena en el backlog
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "epic" con el título "Acceso"
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-4" con el cuerpo {"after": "<APP-1>"}
    Entonces el servidor responde 422 con el error "issue_not_in_backlog"

  Escenario: Una épica no es vecina en el backlog
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "epic" con el título "Acceso"
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {"after": "<APP-4>"}
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: Un cuerpo mal formado responde malformed_request antes del permiso
    Dado que "luis" añadió a "ana" al proyecto "APP" con el papel "read_only"
    Cuando "ana" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {}
    Entonces el servidor responde 400 con el error "malformed_request"

  Esquema del escenario: Sin vecina o con las dos es malformed_request
    Cuando "sara" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo <cuerpo>
    Entonces el servidor responde 400 con el error "malformed_request"

    Ejemplos:
      | cuerpo                                       |
      | {}                                           |
      | {"after": "<APP-2>", "before": "<APP-3>"}    |

  Escenario: Quien solo lee recibe not_allowed aunque la vecina no sea un UUID
    Dado que "luis" añadió a "ana" al proyecto "APP" con el papel "read_only"
    Cuando "ana" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {"after": "no-es-uuid"}
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" ordena en el proyecto "APP" la tarea "APP-1" con el cuerpo {"after": "<APP-2>"}
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Una tarea que no existe no se encuentra
    Cuando "sara" ordena en el proyecto "APP" la tarea con el identificador "<otro uuid>" con el cuerpo {"after": "<APP-2>"}
    Entonces el servidor responde 404 con el error "issue_not_found"
