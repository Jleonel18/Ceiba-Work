# language: es
@E5-3
Característica: Ordenar el backlog del tablero continuo
  Como equipo que trabaja sin sprints
  quiero ordenar el backlog como una sola lista
  aunque haya tareas en sprints planificados.

  En la lista única dos vecinas pueden estar en distintos sprints
  planificados (D100). La petición puede decir en qué sprint ve la vecina
  quien la suelta, o en ninguno; si no lo dice, es el de la tarea (D57). La
  tarea no cambia de sprint ni de estado.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que el proyecto "PC" tiene los sprints "PC Sprint 1" y "PC Sprint 2"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Entrar con contraseña"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo error con el título "El menú no abre"
    Y que "luis" planificó la tarea "PC-2" en el sprint "PC Sprint 1"
    Y que "luis" planificó la tarea "PC-3" en el sprint "PC Sprint 2"

  Escenario: Ordenar junto a una tarea de otro sprint
    Cuando "luis" ordena en la lista única la tarea "PC-1" después de "PC-2", que ve en el sprint "PC Sprint 1"
    Entonces la lista única del proyecto "PC" tiene las tareas "PC-2", "PC-1" y "PC-3"
    Y la tarea "PC-1" no tiene sprint
    Y la tarea "PC-1" está en la revisión 1
    Y se emite el evento "IssueRanked" por "luis" para la tarea "PC-1"

  Escenario: Ordenar una tarea de un sprint junto a una sin sprint
    Cuando "luis" ordena en la lista única la tarea "PC-3" antes de "PC-1", que ve en ningún sprint
    Entonces la lista única del proyecto "PC" tiene las tareas "PC-3", "PC-1" y "PC-2"
    Y la tarea "PC-3" está en el sprint "PC Sprint 2"

  Escenario: Ordenar entre dos sprints distintos
    Cuando "luis" ordena en la lista única la tarea "PC-3" antes de "PC-2", que ve en el sprint "PC Sprint 1"
    Entonces la lista única del proyecto "PC" tiene las tareas "PC-1", "PC-3" y "PC-2"
    Y la tarea "PC-3" está en el sprint "PC Sprint 2"

  Esquema del escenario: La vecina ya no está donde se veía
    Cuando "luis" ordena en la lista única la tarea "PC-1" después de "PC-2", que ve en <sitio>
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y la lista única del proyecto "PC" tiene las tareas "PC-1", "PC-2" y "PC-3"
    Y no se emite el evento "IssueRanked"

    Ejemplos:
      | sitio                   |
      | ningún sprint           |
      | el sprint "PC Sprint 2" |

  Escenario: Sin decir dónde se ve la vecina, es el sprint de la tarea
    Cuando "luis" ordena en el backlog la tarea "PC-1" después de "PC-2"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y no se emite el evento "IssueRanked"

  Escenario: Quien solo lee no ordena la lista única
    Cuando "sara" ordena en la lista única la tarea "PC-1" después de "PC-2", que ve en el sprint "PC Sprint 1"
    Entonces la operación se rechaza porque no tiene permiso
    Y no se emite el evento "IssueRanked"
