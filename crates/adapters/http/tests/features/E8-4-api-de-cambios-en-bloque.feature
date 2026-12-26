# language: es
@E8-4 @E13-3
Característica: Cambiar o eliminar muchas tareas desde el navegador
  Como miembro del proyecto
  quiero cambiar o eliminar varias tareas de una vez desde el navegador.

  `POST /organizations/{org}/projects/{project}/issues/changes` con
  `{"issue_ids": [...], "change": {...}}` responde las tareas cambiadas, como
  en la lista, y las rechazadas con su código. Un campo que falta no cambia y
  `null` lo vacía; `status_id` no se vacía. `.../issues/deletions` con
  `{"issue_ids": [...]}` responde los identificadores eliminados. Las reglas
  viven en los casos de uso; aquí se comprueba la forma de lo que entra y
  sale y que cada rechazo tiene el mismo código que la tarea sola.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-24T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "epic" con el título "Acceso"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Escribir la guía"
    Y que "luis" creó en el proyecto "APP" el sprint "Sprint 1"
    Y que "luis" creó en el proyecto "APP" la versión "1.0"

  Escenario: Cambiar varias tareas y recibirlas como en la lista
    Cuando "sara" cambia en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-3>", "<APP-2>"], "change": {"status_id": "<estado En curso>", "assignee_id": "<luis>", "priority": "high", "sprint_id": "<sprint Sprint 1>", "version_id": "<versión 1.0>", "add_labels": ["web"]}}
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae cambiadas las tareas "APP-3" y "APP-2"
    Y la respuesta no rechaza ninguna tarea
    Y cada tarea cambiada es como en la lista del proyecto "APP"
    Y la tarea "APP-2" de la respuesta tiene {"priority": "high", "labels": ["web"], "revision": 3}
    Y la tarea "APP-2" del proyecto "APP" está en el estado "En curso"

  Escenario: Lo que falta no cambia y null lo vacía
    Dado que "sara" ya cambió en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-2>"], "change": {"assignee_id": "<luis>", "priority": "high", "sprint_id": "<sprint Sprint 1>", "version_id": "<versión 1.0>", "add_labels": ["web"]}}
    Cuando "sara" cambia en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-2>"], "change": {"priority": "low"}}
    Entonces la tarea "APP-2" de la respuesta tiene {"priority": "low", "assignee_id": "<luis>", "sprint_id": "<sprint Sprint 1>", "version_id": "<versión 1.0>", "labels": ["web"]}
    Cuando "sara" cambia en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-2>"], "change": {"assignee_id": null, "priority": null, "sprint_id": null, "version_id": null, "remove_labels": ["WEB"]}}
    Entonces la tarea "APP-2" de la respuesta tiene {"priority": null, "assignee_id": null, "sprint_id": null, "version_id": null, "labels": []}

  Escenario: Cada tarea rechazada trae el código que tendría sola
    Cuando "sara" cambia en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-1>", "<otro uuid>", "no-es-uuid", "<APP-2>", "tampoco"], "change": {"sprint_id": "<sprint Sprint 1>"}}
    Entonces el servidor responde 200
    Y la respuesta trae cambiadas las tareas "APP-2"
    Y la respuesta rechaza en orden:
      | tarea       | código          |
      | APP-1       | epic_with_sprint |
      | otro uuid   | issue_not_found |
      | no-es-uuid  | issue_not_found |
      | tampoco     | issue_not_found |

  Esquema del escenario: Un valor que no existe rechaza cada tarea
    Cuando "sara" cambia en bloque en el proyecto "APP" con el cuerpo <cuerpo>
    Entonces el servidor responde 200
    Y la respuesta rechaza en orden:
      | tarea | código   |
      | APP-2 | <código> |

    Ejemplos:
      | cuerpo | código |
      | {"issue_ids": ["<APP-2>"], "change": {"status_id": "no-es-uuid"}} | status_not_found |
      | {"issue_ids": ["<APP-2>"], "change": {"assignee_id": "<ana>"}} | assignee_not_allowed |
      | {"issue_ids": ["<APP-2>"], "change": {"sprint_id": "no-es-uuid"}} | sprint_not_found |
      | {"issue_ids": ["<APP-2>"], "change": {"version_id": "no-es-uuid"}} | version_not_found |
      | {"issue_ids": ["<APP-2>"], "change": {"add_labels": ["a,b"]}} | label_invalid_character |

  Esquema del escenario: Lo que impide todo el cambio tiene su código
    Cuando "sara" cambia en bloque en el proyecto "APP" con el cuerpo <cuerpo>
    Entonces el servidor responde <estado> con el error "<código>"

    Ejemplos:
      | cuerpo                                                                      | estado | código            |
      | {"issue_ids": [], "change": {"priority": "low"}}                            | 422    | no_issues         |
      | {"issue_ids": ["<APP-2>"], "change": {}}                                    | 422    | no_change         |
      | {"issue_ids": ["<APP-2>"], "change": {"add_labels": []}}                    | 422    | no_change         |
      | {"issue_ids": ["<APP-2>"], "change": {"priority": "urgent"}}                | 422    | unknown_priority  |
      | {"issue_ids": ["<APP-2>"], "change": {"status_id": null}}                   | 400    | malformed_request |
      | {"issue_ids": ["<APP-2>"]}                                                  | 400    | malformed_request |
      | {"change": {"priority": "low"}}                                             | 400    | malformed_request |
      | {"issue_ids": "<APP-2>", "change": {"priority": "low"}}                     | 400    | malformed_request |

  Escenario: Caben 200 tareas en el cuerpo, y 201 son demasiadas
    Cuando "sara" cambia en bloque 200 tareas que no existen del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta rechaza 200 tareas
    Cuando "sara" cambia en bloque 201 tareas que no existen del proyecto "APP"
    Entonces el servidor responde 422 con el error "too_many_issues"
    Cuando "sara" elimina en bloque 200 tareas que no existen del proyecto "APP"
    Entonces el servidor responde 200
    Cuando "sara" elimina en bloque 201 tareas que no existen del proyecto "APP"
    Entonces el servidor responde 422 con el error "too_many_issues"

  Esquema del escenario: Un cambio en bloque gasta una escritura por cada 10 tareas
    Si gastara una sola, una cuenta podría llenar el historial saltándose el
    límite de escrituras por minuto (D51).

    Dado que el servidor permite 3 escrituras por minuto por cuenta
    # Una ventana nueva: las escrituras de los antecedentes ya cuentan.
    Y que el reloj del servidor marca "2026-12-24T16:00:00Z"
    Cuando "sara" <verbo> en bloque 30 tareas que no existen del proyecto "APP"
    Entonces el servidor responde 200
    Dado que el reloj del servidor marca "2026-12-24T17:00:00Z"
    Cuando "sara" <verbo> en bloque 31 tareas que no existen del proyecto "APP"
    Entonces el servidor responde 429 con el error "too_many_requests"

    Ejemplos:
      | verbo   |
      | cambia  |
      | elimina |

  Escenario: Eliminar varias tareas
    Cuando "sara" elimina en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-3>", "no-es-uuid", "<APP-2>"]}
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae eliminadas las tareas "APP-3" y "APP-2"
    Y la respuesta rechaza en orden:
      | tarea      | código          |
      | no-es-uuid | issue_not_found |
    Y la lista del proyecto "APP" trae solo las tareas "APP-1"

  Escenario: Una tarea con hijas no elegidas no se elimina
    Dado que "sara" creó en el proyecto "APP" una historia de la épica "APP-1" con el título "Iniciar sesión"
    Cuando "sara" elimina en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-1>"]}
    Entonces el servidor responde 200
    Y la respuesta rechaza en orden:
      | tarea | código             |
      | APP-1 | issue_has_children |

  Escenario: Eliminar sin tareas
    Cuando "sara" elimina en bloque en el proyecto "APP" con el cuerpo {"issue_ids": []}
    Entonces el servidor responde 422 con el error "no_issues"

  Escenario: Sin sesión no se cambia ni se elimina nada
    Cuando un navegador sin sesión cambia en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-2>"], "change": {"priority": "low"}}
    Entonces el servidor responde 401 con el error "invalid_session"
    Cuando un navegador sin sesión elimina en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-2>"]}
    Entonces el servidor responde 401 con el error "invalid_session"

  Escenario: Quien solo lee no cambia ni elimina en bloque
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" cambia en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-2>"], "change": {"priority": "low"}}
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "sara" elimina en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-2>"]}
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" cambia en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["no-es-uuid"], "change": {"priority": "low"}}
    Entonces el servidor responde 404 con el error "project_not_found"
    Cuando "ana" elimina en bloque en el proyecto "APP" con el cuerpo {"issue_ids": ["<APP-2>"]}
    Entonces el servidor responde 404 con el error "project_not_found"
