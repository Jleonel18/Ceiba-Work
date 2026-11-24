# language: es
@E4-4 @E13-3
Característica: Comentar una tarea desde el navegador
  Como miembro del proyecto
  quiero comentar una tarea desde el navegador.

  Las rutas cuelgan de la tarea: `POST /organizations/{org}/projects/{project}/issues/{issue}/comments`
  con `{"body": "..."}` y `GET` sobre la misma dirección (D49). Comentar pide
  poder escribir en el proyecto (`WriteIssues`); leer los comentarios pide
  poder verlo (`ViewProject`), que también tiene quien solo lee. Una tarea
  eliminada (D48) o de otro proyecto responde 404 `issue_not_found`. El
  cuerpo es Markdown tal como se escribió; uno vacío responde 422
  `comment_body_missing` y uno de más de 10 000 caracteres, 422
  `comment_body_too_long`. Comentar no cambia la revisión de la tarea.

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

  Escenario: Un miembro comenta y recibe el comentario guardado
    Cuando "sara" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Listo para revisar"
    Entonces el servidor responde 201
    Y el comentario de la respuesta es de "sara" con el cuerpo "Listo para revisar"
    Y el comentario de la respuesta lleva la fecha "2026-11-24T15:00:00Z"
    Y la respuesta no se puede guardar en caché
    Y la tarea "APP-1" del proyecto "APP" es una tarea de tipo "task" con el título "Publicar la aplicación" y la revisión 1

  Escenario: El Markdown se guarda tal como se escribió
    Cuando "sara" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "**Negrita** y `código`"
    Entonces el servidor responde 201
    Y el comentario de la respuesta es de "sara" con el cuerpo "**Negrita** y `código`"

  Escenario: Los comentarios se leen del más viejo al más nuevo
    Dado que "sara" comentó en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Primero"
    Y que el reloj avanza un segundo
    Y que "luis" comentó en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Segundo"
    Cuando "luis" consulta los comentarios del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae estos comentarios:
      | autor | cuerpo  |
      | sara  | Primero |
      | luis  | Segundo |

  Escenario: Un comentario vacío se rechaza
    Cuando "sara" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "   "
    Entonces el servidor responde 422 con el error "comment_body_missing"

  Escenario: Un comentario de más de 10 000 caracteres se rechaza
    Cuando "sara" comenta en el proyecto "APP" en la tarea "APP-1" con un cuerpo de 10001 caracteres
    Entonces el servidor responde 422 con el error "comment_body_too_long"

  Esquema del escenario: Un cuerpo mal formado se rechaza
    Cuando "sara" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo <cuerpo>
    Entonces el servidor responde <estado> con el error "<código>"

    Ejemplos:
      | cuerpo                     | estado | código           |
      | {"texto": "Listo"}         | 400    | malformed_request |
      | {"body": 7}                | 400    | malformed_request |

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Listo para revisar"
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Quien solo lee ve los comentarios
    Dado que "sara" comentó en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Listo para revisar"
    Y que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" consulta los comentarios del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 200
    Y la respuesta trae estos comentarios:
      | autor | cuerpo             |
      | sara  | Listo para revisar |

  Escenario: Quien solo lee no comenta
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Yo también"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Una tarea eliminada no admite comentarios
    Dado que "sara" eliminó en el proyecto "APP" la tarea "APP-1"
    Cuando "sara" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Listo para revisar"
    Entonces el servidor responde 404 con el error "issue_not_found"

  Escenario: Los comentarios de una tarea eliminada no se leen
    Dado que "sara" comentó en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Listo para revisar"
    Y que "sara" eliminó en el proyecto "APP" la tarea "APP-1"
    Cuando "luis" consulta los comentarios del proyecto "APP" de la tarea "APP-1"
    Entonces el servidor responde 404 con el error "issue_not_found"

  Escenario: La tarea de otro proyecto no se encuentra
    Dado que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que el flujo del proyecto "WEB" ya está preparado
    Y que "luis" creó en el proyecto "WEB" una tarea de tipo "task" con el título "Montar el sitio"
    Cuando "luis" comenta en el proyecto "WEB" en la tarea "APP-1" con el cuerpo "Listo para revisar"
    Entonces el servidor responde 404 con el error "issue_not_found"

  Escenario: Una tarea que no es un identificador no se encuentra
    Cuando "sara" comenta en el proyecto "APP" en la tarea con el identificador "no-es-uuid" con el cuerpo "Listo para revisar"
    Entonces el servidor responde 404 con el error "issue_not_found"
