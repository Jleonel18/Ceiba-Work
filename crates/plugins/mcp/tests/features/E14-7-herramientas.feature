# language: es
@E14-7
Característica: Las herramientas del asistente
  Como miembro
  quiero que mi asistente de IA vea mis proyectos y trabaje en sus tareas en mi nombre
  para pedirle en una conversación lo que haría en Ceiba.

  Antecedentes:
    Dado que la organización usa el plugin de MCP
    Y el proyecto "TIE" "Tienda" con los estados "Por hacer", "En curso" y "Hecho" y los miembros "ana" y "luis"
    Y la tarea 1 "Pagar con tarjeta" en "Por hacer"
    Y la tarea 2 "Arreglar el carrito" en "En curso" asignada a "luis"
    Y un asistente con el token de "ana" con el acceso "write"

  Escenario: Ve los proyectos de la persona
    Cuando el asistente usa "list_projects" con {}
    Entonces la respuesta contiene "TIE"
    Y la respuesta contiene "Tienda"

  Escenario: Ve cómo es un proyecto para saber qué puede pedir
    Cuando el asistente usa "view_project" con {"project": "tie"}
    Entonces la respuesta contiene "En curso"
    Y la respuesta contiene "luis"

  Esquema del escenario: Busca tareas
    Cuando el asistente usa "search_issues" con <filtro>
    Entonces encuentra las tareas "<tareas>"

    Ejemplos:
      | filtro                                          | tareas       |
      | {"project": "TIE"}                              | TIE-1, TIE-2 |
      | {"project": "TIE", "text": "CARRITO"}           | TIE-2        |
      | {"project": "TIE", "text": "tie-1"}             | TIE-1        |
      | {"project": "TIE", "status": "por hacer"}       | TIE-1        |
      | {"project": "TIE", "assignee": "luis"}          | TIE-2        |
      | {"project": "TIE", "assignee": null}            | TIE-1        |
      | {"project": "TIE", "type": "bug"}               |              |
      | {"project": "TIE", "type": "Task"}              | TIE-1, TIE-2 |
      | {"project": "TIE", "limit": 1}                  | TIE-1        |

  Escenario: El backlog no trae épicas ni subtareas
    Dado la tarea 3 "Validar" en "Por hacer" de tipo "subtask"
    Y la tarea 4 "Pagos" en "Por hacer" de tipo "epic"
    Cuando el asistente usa "search_issues" con {"project": "TIE", "sprint": null}
    Entonces encuentra las tareas "TIE-1, TIE-2"

  Escenario: Lo que está en un sprint cerrado no parece del backlog
    Dado que la tarea 1 está en un sprint ya cerrado
    Cuando el asistente usa "view_issue" con {"issue": "TIE-1"}
    Entonces la respuesta contiene '"in_closed_sprint":true'
    Cuando el asistente usa "view_issue" con {"issue": "TIE-2"}
    Entonces la respuesta contiene '"in_closed_sprint":false'

  Escenario: Dos sprints con el mismo nombre no se confunden
    Dado que el proyecto tiene dos sprints abiertos llamados "Sprint 5"
    Cuando el asistente usa "edit_issue" con {"issue": "TIE-1", "sprint": "Sprint 5"}
    Entonces la herramienta falla y explica "There are 2 open sprints called Sprint 5"
    Cuando el asistente pone la tarea 1 en el segundo sprint por su identificador
    Entonces la tarea 1 está en el segundo sprint

  Escenario: Se sabe quién tenía una tarea aunque ya no esté en el proyecto
    Dado que la tarea 1 está asignada a "marta", que ya no está en el proyecto
    Cuando el asistente usa "view_issue" con {"issue": "TIE-1"}
    Entonces la respuesta contiene '"assignee":"marta"'

  Escenario: Lee una tarea con sus comentarios
    Dado que "luis" comentó en la tarea 1 "Falta probar en móvil"
    Cuando el asistente usa "view_issue" con {"issue": "tie-1"}
    Entonces la respuesta contiene "Pagar con tarjeta"
    Y la respuesta contiene "Falta probar en móvil"

  Escenario: Crea una tarea
    Cuando el asistente usa "create_issue" con {"project": "TIE", "title": "Enviar recibo", "type": "bug", "description": "Por correo"}
    Entonces la respuesta contiene "TIE-3"
    Y la tarea 3 tiene el título "Enviar recibo" y el tipo "bug"

  Escenario: Una subtarea va dentro de otra tarea
    Cuando el asistente usa "create_issue" con {"project": "TIE", "title": "Validar", "type": "subtask", "parent": "TIE-1"}
    Entonces la respuesta contiene "TIE-1"
    Y la respuesta contiene "TIE-3"

  Escenario: Al editar cambia solo lo que se le dice
    Cuando el asistente usa "edit_issue" con {"issue": "TIE-2", "revision": 2, "priority": "high", "labels": ["web"]}
    Entonces la tarea 2 tiene la prioridad "high"
    Y la tarea 2 está asignada a "luis"
    Cuando el asistente usa "edit_issue" con {"issue": "TIE-2", "assignee": null}
    Entonces la tarea 2 no está asignada
    Y la tarea 2 tiene la prioridad "high"

  Escenario: No pisa lo que otra persona cambió después de leer la tarea
    Cuando el asistente usa "view_issue" con {"issue": "TIE-1"}
    Entonces la respuesta contiene '"revision":1'
    Dado que otra persona cambia la descripción de la tarea 1 a "Solo con Visa"
    Cuando el asistente usa "edit_issue" con {"issue": "TIE-1", "revision": 1, "description": "Con cualquiera"}
    Entonces la herramienta falla y explica "changed since that revision"
    Y la tarea 1 tiene la descripción "Solo con Visa"

  Escenario: Avisa de que editar puede reemplazar lo que había
    Entonces solo la herramienta "edit_issue" se anuncia como destructiva

  @E2-4
  Escenario: La clave anterior del proyecto también vale para la tarea madre
    Dado que el proyecto tuvo antes la clave "PC"
    Cuando el asistente usa "create_issue" con {"project": "PC", "title": "Validar", "type": "subtask", "parent": "PC-1"}
    Entonces la respuesta contiene '"parent":"TIE-1"'

  @E4-9
  Escenario: Dice qué tareas hay que terminar antes, y las dos lo cuentan
    Cuando el asistente usa "edit_issue" con {"issue": "TIE-2", "blocked_by": ["tie-1"]}
    Entonces a la tarea 2 la bloquea la tarea 1
    Cuando el asistente usa "view_issue" con {"issue": "TIE-2"}
    Entonces la respuesta contiene '"blocked_by":["TIE-1"]'
    Cuando el asistente usa "view_issue" con {"issue": "TIE-1"}
    Entonces la respuesta contiene '"blocks":["TIE-2"]'

  Escenario: Pasa una tarea a otro estado por su nombre
    Cuando el asistente usa "move_issue" con {"issue": "TIE-1", "status": "hecho"}
    Entonces la tarea 1 está en "Hecho"

  Escenario: Comenta en una tarea
    Cuando el asistente usa "comment_on_issue" con {"issue": "TIE-1", "text": "Lista para revisar"}
    Entonces la tarea 1 tiene el comentario "Lista para revisar"

  Esquema del escenario: Un error se explica para que el asistente lo corrija
    Cuando el asistente usa "<herramienta>" con <datos>
    Entonces la herramienta falla y explica "<motivo>"

    Ejemplos:
      | herramienta      | datos                                      | motivo                         |
      | view_project     | {"project": "OTRO"}                        | There is no project OTRO       |
      | view_project     | {}                                         | project is missing             |
      | view_project     | {"project": 7}                             | project must be text           |
      | view_issue       | {"issue": "TIE-99"}                        | There is no issue TIE-99       |
      | view_issue       | {"issue": "tarea"}                         | a key such as                  |
      | move_issue       | {"issue": "TIE-1", "status": "Pausa"}      | Por hacer, En curso, Hecho     |
      | edit_issue       | {"issue": "TIE-1", "assignee": "marta"}    | ana, luis                      |
      | edit_issue       | {"issue": "TIE-1", "asignee": "luis"}      | asignee is not a field         |
      | edit_issue       | {"issue": "TIE-1", "blocked_by": ["TIE-9"]} | There is no issue TIE-9   |
      | edit_issue       | {"issue": "TIE-1"}                         | Nothing to change              |
      | edit_issue       | {"issue": "TIE-1", "revision": 1}          | Nothing to change              |
      | edit_issue       | {"issue": "TIE-1", "description": null}    | revision is missing            |
      | edit_issue       | {"issue": "TIE-1", "labels": []}           | revision is missing            |
      | edit_issue       | {"issue": "TIE-1", "parent": "OTRO-2"}     | There is no issue OTRO-2       |
      | search_issues    | {"project": "TIE", "type": "error"}        | epic, story, task, bug, subtask |
      | edit_issue       | {"issue": "TIE-1", "title": null}          | title must be text             |
      | create_issue     | {"project": "TIE", "title": ""}            | rechazado por Ceiba            |

  Escenario: Con un token de solo lectura no hay herramientas que cambien nada
    Dado un asistente con el token de "ana" con el acceso "read"
    Entonces el asistente tiene las herramientas "list_projects, view_project, search_issues, view_issue"
    Cuando el asistente usa "comment_on_issue" con {"issue": "TIE-1", "text": "Hola"}
    Entonces la herramienta falla y explica "only reads"
    Y la tarea 1 no tiene comentarios

  Escenario: No existe ninguna herramienta para borrar
    Entonces el asistente tiene las herramientas "list_projects, view_project, search_issues, view_issue, create_issue, edit_issue, move_issue, comment_on_issue"

  Escenario: Sin el plugin no hay nada que usar
    Dado que la organización no usa el plugin de MCP
    Cuando el asistente usa "list_projects" con {}
    Entonces el plugin no responde porque está apagado

  @E11-3
  Escenario: Un proyecto que lo tiene apagado no está al alcance del asistente
    Dado que el proyecto "TIE" tiene apagado el plugin de MCP
    Cuando el asistente usa "list_projects" con {}
    Entonces la respuesta no contiene "TIE"

  @E11-3
  Esquema del escenario: Ninguna herramienta entra en un proyecto que lo tiene apagado
    Dado que el proyecto "TIE" tiene apagado el plugin de MCP
    Cuando el asistente usa "<herramienta>" con <datos>
    Entonces la herramienta se niega porque el proyecto lo tiene apagado
    Y no cambia nada

    Ejemplos:
      | herramienta      | datos                                                   |
      | view_project     | {"project": "TIE"}                                      |
      | search_issues    | {"project": "TIE"}                                      |
      | view_issue       | {"issue": "TIE-1"}                                      |
      | create_issue     | {"project": "TIE", "type": "task", "title": "Otra"}     |
      | edit_issue       | {"issue": "TIE-1", "title": "Otro"}                     |
      | move_issue       | {"issue": "TIE-1", "status": "Hecho"}                   |
      | comment_on_issue | {"issue": "TIE-1", "text": "Hola"}                      |
