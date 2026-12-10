# language: es
@E4-7 @E13-3
Característica: Observar una tarea y consultar su historial por HTTP
  Como miembro del proyecto
  quiero observar una tarea y ver quién la observa y qué cambios tuvo.

  Las rutas bajo la tarea son `GET /watchers`, `PUT /watchers/me`,
  `DELETE /watchers/me` y `GET /history` (D50). Todas responden con
  `Cache-Control: no-store`; `me` es siempre la cuenta autenticada. El
  historial se pagina con `?after=<event_id>&limit=<n>` y responde `next`.
  Cada cuenta puede mandar un número limitado de escrituras por minuto
  (D51); al pasarse recibe 429 `too_many_requests` con `Retry-After`. Las cuatro
  acciones piden `ViewProject`: ningún papel del proyecto recibe 403
  `not_allowed` por su papel; quien fue expulsado de la organización sí recibe
  403 `not_allowed`. Quien no es miembro obtiene 404 `project_not_found`. Una
  tarea eliminada o de otro proyecto, y un identificador que no sea UUID,
  responden 404 `issue_not_found`.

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

  Escenario: Observar una tarea responde 204 sin cuerpo
    Cuando "sara" observa en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 204 sin cuerpo
    Y la respuesta no se puede guardar en caché

  Escenario: Listar observadores devuelve la cuenta y cuándo empezó
    Dado que "sara" observa en el proyecto "APP" la tarea "APP-1"
    Cuando "luis" consulta los observadores del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae estos observadores:
      | cuenta | desde                |
      | sara   | 2026-11-24T15:00:00Z |
    Y cada observador tiene los campos "account_id" y "since"

  Escenario: Observar de nuevo conserva una sola fila y también responde 204
    Cuando "sara" observa en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 204 sin cuerpo
    Y la respuesta no se puede guardar en caché
    Cuando "sara" observa en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 204 sin cuerpo
    Y la respuesta no se puede guardar en caché
    Cuando "luis" consulta los observadores del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae un solo observador "sara"

  Escenario: Dejar de observar responde 204 incluso si ya no observaba
    Cuando "sara" deja de observar en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 204 sin cuerpo
    Y la respuesta no se puede guardar en caché

  Escenario: Quien solo lee también puede observar y ver los observadores
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" observa en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 204 sin cuerpo
    Y la respuesta no se puede guardar en caché
    Cuando "sara" consulta los observadores del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché

  Escenario: El historial devuelve las cuatro formas de entrada
    Dado que el reloj avanza un segundo
    Cuando "luis" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 1, "title": "Publicar la versión"}
    Entonces el servidor responde 200
    Dado que el reloj avanza un segundo
    Cuando "luis" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 2, "title": "Publicar la versión", "description": "Descripción privada"}
    Entonces el servidor responde 200
    Dado que el reloj avanza un segundo
    Cuando "luis" mueve en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "En curso"
    Entonces el servidor responde 200
    Dado que el reloj avanza un segundo
    Cuando "luis" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Lista para revisar"
    Entonces el servidor responde 201
    Cuando "sara" consulta el historial del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae estas entradas del historial:
      | tipo           | campos adicionales                                                                 |
      | created        | title, issue_type, status_id, status_name                                          |
      | field_changed  | field, old_value, new_value                                                        |
      | field_changed  | field, old_value, new_value                                                        |
      | transitioned   | from_status_id, from_status_name, to_status_id, to_status_name                    |
      | commented      | comment_id                                                                         |
    Y el cuerpo de la respuesta contiene la propiedad "entries"
    Y cada entrada lleva event_id, actor_id y occurred_at en RFC 3339 y UTC
    Y los valores anterior y nuevo del cambio de descripción son nulos

  Escenario: El historial se lee por páginas
    Cuando "luis" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Primera nota"
    Entonces el servidor responde 201
    Cuando "luis" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Segunda nota"
    Entonces el servidor responde 201
    Cuando "sara" consulta el historial del proyecto "APP" de la tarea "APP-1" de 2 en 2
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae 2 entradas del historial y una página más
    Cuando "sara" pide la siguiente página del historial del proyecto "APP" de la tarea "APP-1" de 2 en 2
    Entonces el servidor responde 200
    Y la respuesta trae 1 entradas del historial y ninguna página más
    Y las páginas leídas traen 3 entradas distintas

  Esquema del escenario: Una página mal pedida es malformed_request
    Cuando "sara" consulta el historial del proyecto "APP" de la tarea "APP-1" con la consulta "<consulta>"
    Entonces el servidor responde 400 con el error "malformed_request"
    Y la respuesta no se puede guardar en caché

    Ejemplos:
      | consulta         |
      | after=no-es-uuid |
      | limit=muchas     |

  Escenario: Cada cuenta tiene un límite de escrituras por minuto
    Dado que el servidor permite 3 escrituras por minuto por cuenta
    # Una ventana nueva: las escrituras de los antecedentes ya cuentan.
    Y que pasan 60 segundos
    Cuando "sara" observa en el proyecto "APP" la tarea "APP-1"
    Y "sara" deja de observar en el proyecto "APP" la tarea "APP-1"
    Y "sara" observa en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 204 sin cuerpo
    Cuando "sara" deja de observar en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 429 con el error "too_many_requests"
    Y la respuesta pide reintentar en 60 segundos
    Y la respuesta no se puede guardar en caché
    Cuando "sara" consulta los observadores del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 200
    Y la respuesta trae un solo observador "sara"
    Cuando "luis" observa en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 204 sin cuerpo
    Dado que pasan 60 segundos
    Cuando "sara" deja de observar en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 204 sin cuerpo

  Escenario: El límite de escrituras se comparte entre instancias del servidor
    Dado que el servidor permite 2 escrituras por minuto por cuenta
    Y que pasan 60 segundos
    Cuando "sara" observa en el proyecto "APP" la tarea "APP-1"
    Y "sara" deja de observar en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 204 sin cuerpo
    Dado que otra instancia del servidor atiende las siguientes peticiones
    Cuando "sara" observa en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 429 con el error "too_many_requests"

  Escenario: Quien no es miembro recibe project_not_found al observar
    Cuando "ana" observa en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 404 con el error "project_not_found"
    Y la respuesta no se puede guardar en caché

  Escenario: Quien no es miembro recibe project_not_found al listar observadores
    Cuando "ana" consulta los observadores del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 404 con el error "project_not_found"
    Y la respuesta no se puede guardar en caché

  Escenario: Quien no es miembro recibe project_not_found al dejar de observar
    Cuando "ana" deja de observar en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 404 con el error "project_not_found"
    Y la respuesta no se puede guardar en caché

  Escenario: Quien no es miembro recibe project_not_found al ver el historial
    Cuando "ana" consulta el historial del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 404 con el error "project_not_found"
    Y la respuesta no se puede guardar en caché

  Escenario: Quien fue expulsado de la organización recibe not_allowed en las cuatro rutas
    Dado que "ana" expulsó a "luis" de "Ceiba"
    Cuando "luis" observa en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 403 con el error "not_allowed"
    Y la respuesta no se puede guardar en caché
    Cuando "luis" consulta el historial del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 403 con el error "not_allowed"
    Y la respuesta no se puede guardar en caché
    Cuando "luis" deja de observar en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 403 con el error "not_allowed"
    Y la respuesta no se puede guardar en caché
    Cuando "luis" consulta los observadores del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 403 con el error "not_allowed"
    Y la respuesta no se puede guardar en caché

  Esquema del escenario: Una tarea eliminada no se encuentra en ninguna ruta
    Dado que "sara" eliminó en el proyecto "APP" la tarea "APP-1"
    Cuando "sara" envía "<método>" a "<recurso>" para la tarea "APP-1" del proyecto "APP"
    Entonces el servidor responde 404 con el error "issue_not_found"
    Y la respuesta no se puede guardar en caché

    Ejemplos:
      | método | recurso      |
      | GET    | /watchers    |
      | PUT    | /watchers/me |
      | DELETE | /watchers/me |
      | GET    | /history     |

  Esquema del escenario: Una ruta no acepta una tarea que no sea UUID
    Cuando "sara" envía "<método>" a "<recurso>" con el identificador "no-es-uuid" en el proyecto "APP"
    Entonces el servidor responde 404 con el error "issue_not_found"
    Y la respuesta no se puede guardar en caché

    Ejemplos:
      | método | recurso      |
      | GET    | /watchers    |
      | PUT    | /watchers/me |
      | DELETE | /watchers/me |
      | GET    | /history     |

  Escenario: Una tarea de otro proyecto no se encuentra
    Dado que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que el flujo del proyecto "WEB" ya está preparado
    Y que "luis" creó en el proyecto "WEB" una tarea de tipo "task" con el título "Montar el sitio"
    Cuando "sara" consulta el historial del proyecto "APP" de la tarea "WEB-1"
    Entonces el servidor responde 404 con el error "issue_not_found"
    Y la respuesta no se puede guardar en caché