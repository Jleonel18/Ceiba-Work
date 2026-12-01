# language: es
@E6-3
Característica: Las tareas sin terminar de un sprint que se cierra
  Como miembro del proyecto
  quiero que, al cerrar el sprint, lo que quedó sin terminar pase al sprint
  que elijo o al backlog, y que lo terminado se quede en el sprint cerrado.

  Planning cierra el sprint y emite `SprintClosed`, que dice a dónde van las
  tareas sin terminar; issues las mueve en reacción a ese evento (D56).
  «Sin terminar» es estar en un estado que no es del grupo hecho, como lo
  responde workflow. Cada tarea que se mueve sube su revisión y emite su
  `IssueFieldChanged` del sprint, hecho por quien cerró el sprint. Las
  subtareas no se mueven: están donde está su padre (D55).

  issues registra además que el sprint está cerrado, en la misma
  transacción: desde entonces ninguna tarea entra en él, aunque planning
  hubiera respondido antes que estaba abierto. Repetir la reacción no
  cambia nada.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que el proyecto "PC" tiene los sprints "Sprint 1" y "Sprint 2"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Entrar con contraseña"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo error con el título "Botón roto"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Formulario" y como padre la tarea "PC-1"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Revisar textos"
    Y que "luis" planificó la tarea "PC-1" en el sprint "Sprint 1"
    Y que "luis" planificó la tarea "PC-2" en el sprint "Sprint 1"
    Y que "luis" planificó la tarea "PC-3" en el sprint "Sprint 1"
    Y "luis" mueve la tarea "PC-2" de "Por hacer" a "Hecho"
    Y "luis" mueve la tarea "PC-3" de "Por hacer" a "En curso"

  Escenario: Lo pendiente pasa al sprint elegido y lo terminado se queda
    Cuando "marta" cierra el sprint "Sprint 1" del proyecto "PC" llevando lo pendiente a "Sprint 2"
    Entonces la tarea "PC-1" está en el sprint "Sprint 2"
    Y la tarea "PC-3" está en el sprint "Sprint 2"
    Y la tarea "PC-2" está en el sprint "Sprint 1"
    Y la tarea "PC-5" no tiene sprint
    Y la tarea "PC-4" no tiene sprint
    Y se mueven 2 tareas con su "IssueFieldChanged" del sprint hecho por "marta"

  Escenario: Lo pendiente puede volver al backlog
    Cuando "marta" cierra el sprint "Sprint 1" del proyecto "PC" llevando lo pendiente al backlog
    Entonces la tarea "PC-1" no tiene sprint
    Y la tarea "PC-3" no tiene sprint
    Y la tarea "PC-2" está en el sprint "Sprint 1"

  Escenario: Mover una tarea sube su revisión
    Dado que la tarea "PC-1" está en la revisión 2
    Cuando "marta" cierra el sprint "Sprint 1" del proyecto "PC" llevando lo pendiente al backlog
    Entonces la tarea "PC-1" está en la revisión 3

  Escenario: Repetir la reacción no mueve nada otra vez
    Dado que "marta" cerró el sprint "Sprint 1" del proyecto "PC" llevando lo pendiente a "Sprint 2"
    Y "luis" mueve la tarea "PC-2" de "Hecho" a "Por hacer"
    Cuando issues recibe otra vez el cierre del sprint "Sprint 1"
    Entonces no se mueve ninguna tarea más
    Y la tarea "PC-2" está en el sprint "Sprint 1"

  Escenario: Una tarea eliminada no se mueve
    Dado "luis" elimina la tarea "PC-3"
    Cuando "marta" cierra el sprint "Sprint 1" del proyecto "PC" llevando lo pendiente a "Sprint 2"
    Entonces se mueven 1 tareas con su "IssueFieldChanged" del sprint hecho por "marta"

  Escenario: A un sprint cerrado no entra ninguna tarea aunque planning tarde en saberlo
    Dado que issues registró el cierre del sprint "Sprint 1" que hizo "marta" en el proyecto "PC" llevando lo pendiente a "Sprint 2" mientras planning aún lo da por abierto
    Cuando "luis" planifica la tarea "PC-5" en el sprint "Sprint 1"
    Entonces la operación se rechaza porque el sprint está cerrado
    Y la tarea "PC-5" no tiene sprint

  Escenario: Una tarea terminada se queda en el sprint cerrado aunque se edite
    Dado que "marta" cerró el sprint "Sprint 1" del proyecto "PC" llevando lo pendiente a "Sprint 2"
    Cuando "luis" edita la tarea "PC-2" y le pone 3 puntos
    Entonces la tarea "PC-2" tiene 3 puntos
    Y la tarea "PC-2" está en el sprint "Sprint 1"

  Escenario: Si el sprint elegido ya se cerró, lo pendiente va al backlog
    Dado que "marta" cerró el sprint "Sprint 2" del proyecto "PC" llevando lo pendiente al backlog
    Cuando "marta" cierra el sprint "Sprint 1" del proyecto "PC" llevando lo pendiente a "Sprint 2"
    Entonces la tarea "PC-1" no tiene sprint
    Y la tarea "PC-3" no tiene sprint
    Y la tarea "PC-2" está en el sprint "Sprint 1"
