# language: es
@E4-3 @E13-3
Característica: Cambiar el estado de una tarea desde el navegador
  Como miembro del proyecto
  quiero cambiar el estado de una tarea desde el navegador.

  La ruta cuelga de la tarea: `PUT /organizations/{org}/projects/{project}/issues/{issue}/status`
  con `{"from": <estado>, "to": <estado>}` (D47). Pide poder escribir en el
  proyecto y la tarea tiene que ser de ese proyecto. Si la tarea ya no está
  en el estado de origen, responde 409 `changed_meanwhile`. Un destino que no
  es del flujo del proyecto, o que no es un UUID, es 404 `status_not_found`;
  uno que se está retirando, 409 `status_retiring`. Las reglas viven en el
  caso de uso; aquí se comprueba que cada una tiene su código y que la
  respuesta trae la tarea guardada.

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

  Escenario: Un miembro mueve la tarea y recibe la tarea guardada
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "En curso"
    Entonces el servidor responde 200
    Y la tarea de la respuesta está en el estado "En curso" del proyecto "APP"
    Y la tarea de la respuesta está en la revisión 2
    Y la respuesta no se puede guardar en caché

  Escenario: Mover la tarea al estado en el que ya está no cambia la revisión
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "Por hacer"
    Entonces el servidor responde 200
    Y la tarea de la respuesta está en la revisión 1

  Escenario: Si otra persona la movió entretanto, el segundo movimiento choca
    Dado que "luis" movió en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "Hecho"
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "En curso"
    Entonces el servidor responde 409 con el error "changed_meanwhile"
    Y la tarea "APP-1" del proyecto "APP" está en el estado "Hecho"

  Escenario: Un estado de otro proyecto no se encuentra
    Dado que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que el flujo del proyecto "WEB" ya está preparado
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" de "Por hacer" al estado "Hecho" del proyecto "WEB"
    Entonces el servidor responde 404 con el error "status_not_found"

  Escenario: No se mueve una tarea a un estado que se está retirando
    Dado que "luis" añadió al flujo del proyecto "APP" el estado "En revisión" en el grupo "in_progress"
    Y que el estado "En revisión" del proyecto "APP" se quedó retirándose
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "En revisión"
    Entonces el servidor responde 409 con el error "status_retiring"

  Esquema del escenario: Cada error del cuerpo tiene su código
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" con el cuerpo <cuerpo>
    Entonces el servidor responde <estado> con el error "<código>"

    Ejemplos:
      | cuerpo                                         | estado | código            |
      | {"from": "<Por hacer>", "to": "no-es-uuid"}        | 404    | status_not_found  |
      | {"from": "<Por hacer>", "to": "<otro uuid>"}       | 404    | status_not_found  |
      | {"from": "no-es-uuid", "to": "<En curso>"}  | 409    | changed_meanwhile |

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" mueve en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "En curso"
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Quien solo lee no mueve
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "En curso"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: La tarea de otro proyecto no se encuentra
    Dado que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que el flujo del proyecto "WEB" ya está preparado
    Cuando "luis" mueve en el proyecto "WEB" la tarea "APP-1" de "Por hacer" a "En curso"
    Entonces el servidor responde 404 con el error "issue_not_found"

  Escenario: Una tarea que no es un identificador no se encuentra
    Cuando "sara" mueve en el proyecto "APP" la tarea con el identificador "no-es-uuid" de "Por hacer" a "En curso"
    Entonces el servidor responde 404 con el error "issue_not_found"
