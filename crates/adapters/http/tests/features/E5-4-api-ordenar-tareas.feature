# language: es
@E5-4 @E13-3
Característica: Ordenar tareas del proyecto desde la API
  Como miembro del proyecto
  quiero cambiar el orden de las tareas desde el navegador.

  La ruta de movimiento acepta `from`, `to` y la vecina `after` o `before`
  (D54); el servidor calcula el rango. Cada tarea de la respuesta incluye
  `rank` como texto opaco.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-24T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"

  Escenario: El movimiento responde 200 con el rango de la tarea
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Preparar la versión"
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" con el cuerpo {"from": "<Por hacer>", "to": "<Por hacer>", "after": "<APP-2>"}
    Entonces el servidor responde 200
    Y la tarea de la respuesta incluye el campo "rank"
    Y la respuesta no se puede guardar en caché

  Escenario: Enviar after y before a la vez es malformed_request
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Preparar la versión"
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" con el cuerpo {"from": "<Por hacer>", "to": "<Por hacer>", "after": "<APP-2>", "before": "<APP-1>"}
    Entonces el servidor responde 400 con el error "malformed_request"

  Escenario: Una vecina que no es un UUID responde changed_meanwhile
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" con el cuerpo {"from": "<Por hacer>", "to": "<En curso>", "after": "no-es-uuid"}
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: La lista de tareas incluye el rango de cada tarea
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Preparar la versión"
    Cuando "sara" consulta las tareas del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae las tareas "APP-1" y "APP-2"
    Y las tareas de la respuesta incluyen el campo "rank"

  Escenario: El selector del panel, con solo from y to, conserva el rango
    Dado que se anota el rango de la tarea "APP-1"
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" con el cuerpo {"from": "<Por hacer>", "to": "<En curso>"}
    Entonces el servidor responde 200
    Y la tarea "APP-1" conserva el rango que tenía

  Escenario: Un hueco agotado responde rank_exhausted
    Dado que en el estado "Por hacer" del proyecto "APP" las tareas "APP-100" y "APP-101" no dejan hueco entre ellas
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" con el cuerpo {"from": "<Por hacer>", "to": "<Por hacer>", "after": "<APP-100>"}
    Entonces el servidor responde 409 con el error "rank_exhausted"

  Escenario: Quien solo lee recibe not_allowed aunque la vecina no sea un UUID
    Dado que "luis" añadió a "ana" al proyecto "APP" con el papel "read_only"
    Cuando "ana" mueve en el proyecto "APP" la tarea "APP-1" con el cuerpo {"from": "<Por hacer>", "to": "<En curso>", "after": "no-es-uuid"}
    Entonces el servidor responde 403 con el error "not_allowed"
