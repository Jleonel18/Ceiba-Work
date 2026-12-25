# language: es
@E1-12 @E14-7 @E13-3
Característica: Conectar un asistente por MCP
  Como miembro
  quiero conectar mi asistente de IA con un token personal
  para que trabaje en mis proyectos en mi nombre y con mis permisos.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-22T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "read_only"
    Y que "luis" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"

  Escenario: El token se ve una sola vez
    Cuando "luis" crea el token personal "Claude" con el acceso "write"
    Entonces el servidor responde 201
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae el token
    Cuando "luis" pide sus tokens personales
    Entonces el servidor responde 200
    Y la respuesta trae los tokens "Claude write active"
    Y la respuesta no trae el token "Claude"
    Cuando "sara" pide sus tokens personales
    Entonces la respuesta trae los tokens ""

  Esquema del escenario: Un token que no vale se rechaza con su código
    Cuando "luis" crea el token personal "<nombre>" con el acceso "<acceso>"
    Entonces el servidor responde 422 con el error "<error>"

    Ejemplos:
      | nombre | acceso | error                     |
      |        | read   | access_token_name_invalid |
      | Claude | todo   | access_level_unknown      |

  Escenario: Se sabe si la organización usa el plugin
    Cuando "luis" pide sus tokens personales
    Entonces la respuesta dice que no se puede conectar un asistente
    Dado que "ana" eligió los plugins "mcp"
    Cuando "luis" pide sus tokens personales
    Entonces la respuesta dice que se puede conectar un asistente

  Escenario: El asistente trabaja en nombre de la persona
    Dado que "ana" eligió los plugins "mcp"
    Y que "luis" creó el token personal "Claude" con el acceso "write"
    Cuando el asistente con el token "Claude" usa "create_issue" con {"project": "APP", "title": "Revisar el icono", "type": "bug"}
    Entonces el asistente recibe "APP-2"
    Cuando el asistente con el token "Claude" usa "edit_issue" con {"issue": "APP-2", "assignee": "luis", "priority": "high", "revision": 1, "labels": ["diseño"], "due_date": "2027-01-15", "points": 3}
    Entonces el asistente recibe "2027-01-15"
    Cuando el asistente con el token "Claude" usa "move_issue" con {"issue": "APP-2", "status": "en curso"}
    Entonces el asistente recibe "En curso"
    Cuando el asistente con el token "Claude" usa "comment_on_issue" con {"issue": "APP-2", "text": "Falta la versión oscura"}
    Y el asistente con el token "Claude" usa "view_issue" con {"issue": "APP-2"}
    Entonces el asistente recibe "Falta la versión oscura"
    Y el asistente recibe "Revisar el icono"
    Cuando el asistente con el token "Claude" usa "search_issues" con {"project": "APP", "assignee": "luis", "status": "En curso"}
    Entonces el asistente recibe "APP-2"
    Cuando el asistente con el token "Claude" usa "view_project" con {"project": "APP"}
    Entonces el asistente recibe "sara"

  Esquema del escenario: Lo que rompe una regla se le explica
    Dado que "ana" eligió los plugins "mcp"
    Y que "luis" creó el token personal "Claude" con el acceso "write"
    Cuando el asistente con el token "Claude" usa "<herramienta>" con <datos>
    Entonces el asistente recibe el fallo "<motivo>"

    Ejemplos:
      | herramienta  | datos                                             | motivo                    |
      | create_issue | {"project": "APP", "title": " "}                  | The title is empty        |
      | create_issue | {"project": "APP", "title": "a", "type": "x"}     | epic, story, task         |
      | create_issue | {"project": "APP", "title": "a", "type": "subtask"} | A subtask needs a parent |
      | edit_issue   | {"issue": "APP-1", "due_date": "mañana"}          | YYYY-MM-DD                |
      | edit_issue   | {"issue": "APP-1", "assignee": "sara"}            | may not work on the issues |
      | edit_issue   | {"issue": "APP-1", "priority": "urgente"}         | The priority must be      |

  Escenario: El asistente no puede más que la persona
    Dado que "ana" eligió los plugins "mcp"
    Y que "sara" creó el token personal "Claude de sara" con el acceso "write"
    Y que "ana" creó el token personal "Claude de ana" con el acceso "write"
    Cuando el asistente con el token "Claude de sara" usa "comment_on_issue" con {"issue": "APP-1", "text": "Hola"}
    Entonces el asistente recibe el fallo "may not do that"
    Cuando el asistente con el token "Claude de ana" usa "view_project" con {"project": "APP"}
    Entonces el asistente recibe el fallo "There is no project APP"

  Escenario: Un token de solo lectura no cambia nada
    Dado que "ana" eligió los plugins "mcp"
    Y que "luis" creó el token personal "Claude" con el acceso "read"
    Cuando el asistente con el token "Claude" usa "comment_on_issue" con {"issue": "APP-1", "text": "Hola"}
    Entonces el asistente recibe el fallo "only reads"

  Escenario: Al revocarlo deja de entrar enseguida
    Dado que "ana" eligió los plugins "mcp"
    Y que "luis" creó el token personal "Claude" con el acceso "write"
    Cuando "sara" revoca el token personal "Claude"
    Entonces el servidor responde 404 con el error "access_token_not_found"
    Cuando "luis" revoca el token personal "Claude"
    Entonces el servidor responde 204 sin cuerpo
    Cuando el asistente con el token "Claude" usa "list_projects" con {}
    Entonces el servidor responde 401 con el error "invalid_access_token"
    Y la respuesta pide un token de acceso
    Y se registra el evento de seguridad "access_token_refused" con la dirección del cliente

  Escenario: La sesión del navegador no sirve para entrar por MCP
    Dado que "ana" eligió los plugins "mcp"
    Cuando "luis" manda un mensaje de MCP desde su navegador
    Entonces el servidor responde 401 con el error "invalid_access_token"

  Escenario: El token personal no sirve para el resto de la API
    Dado que "luis" creó el token personal "Claude" con el acceso "write"
    Cuando el asistente con el token "Claude" pide "/me"
    Entonces el servidor responde 401 con el error "invalid_session"

  Escenario: Sin el plugin el token no abre nada
    Dado que "luis" creó el token personal "Claude" con el acceso "write"
    Cuando el asistente con el token "Claude" usa "list_projects" con {}
    Entonces el servidor responde 403 con el error "plugin_not_chosen"

  Escenario: Solo lo que cambia algo gasta escrituras
    Dado que "ana" eligió los plugins "mcp"
    Y que "luis" creó el token personal "Claude" con el acceso "write"
    Y que el servidor permite 1 escrituras por minuto por cuenta
    Y que pasan 60 segundos
    Cuando el asistente con el token "Claude" usa "comment_on_issue" con {"issue": "APP-1", "text": "Hola"}
    Y el asistente con el token "Claude" usa "view_issue" con {"issue": "APP-1"}
    Entonces el asistente recibe "Hola"
    Cuando el asistente con el token "Claude" usa "comment_on_issue" con {"issue": "APP-1", "text": "Otra vez"}
    Entonces el servidor responde 429 con el error "too_many_requests"

  Escenario: Lo que no se va a hacer no gasta las escrituras de la persona
    Dado que "luis" creó el token personal "Lector" con el acceso "read"
    Y que "luis" creó el token personal "Claude" con el acceso "write"
    Y que el servidor permite 1 escrituras por minuto por cuenta
    Y que pasan 60 segundos
    Cuando el asistente con el token "Claude" usa "comment_on_issue" con {"issue": "APP-1", "text": "Hola"}
    Y el asistente con el token "Claude" usa "comment_on_issue" con {"issue": "APP-1", "text": "Hola"}
    Entonces el servidor responde 403 con el error "plugin_not_chosen"
    Dado que "ana" eligió los plugins "mcp"
    Cuando el asistente con el token "Lector" usa "comment_on_issue" con {"issue": "APP-1", "text": "Hola"}
    Y el asistente con el token "Lector" usa "comment_on_issue" con {"issue": "APP-1", "text": "Hola"}
    Entonces el asistente recibe el fallo "only reads"
    Cuando el asistente con el token "Claude" usa "comment_on_issue" con {"issue": "APP-1", "text": "Hola"}
    Entonces el asistente recibe "APP-1"

  Escenario: Quien deja el proyecto sigue a la vista en sus tareas, que se siguen editando
    Dado que "ana" eligió los plugins "mcp"
    Y que "luis" añadió a "ana" al proyecto "APP" con el papel "member"
    Y que "luis" creó el token personal "Claude" con el acceso "write"
    Cuando el asistente con el token "Claude" usa "edit_issue" con {"issue": "APP-1", "assignee": "ana"}
    Y "luis" quita a "ana" del proyecto "APP"
    Y el asistente con el token "Claude" usa "view_issue" con {"issue": "APP-1"}
    Entonces el asistente recibe '"assignee":"ana"'
    Cuando el asistente con el token "Claude" usa "edit_issue" con {"issue": "APP-1", "priority": "high"}
    Entonces el asistente recibe '"priority":"high"'
    Y el asistente recibe '"assignee":"ana"'
    Cuando el asistente con el token "Claude" usa "edit_issue" con {"issue": "APP-1", "assignee": null}
    Y el asistente con el token "Claude" usa "edit_issue" con {"issue": "APP-1", "assignee": "ana"}
    Entonces el asistente recibe el fallo "There is no member ana"

  Escenario: No hay nada que escuchar
    Cuando el asistente abre el canal de escucha
    Entonces el servidor responde 405 con el error "method_not_allowed"
