# language: es
@E6-3
Característica: Cerrar un sprint
  Como miembro del proyecto
  quiero cerrar el sprint activo y decidir a dónde va lo que quedó sin
  terminar: a un sprint planificado o al backlog.

  Cerrar pide `ManagePlanning`, como crear, editar e iniciar (D52, D53).
  Solo se cierra un sprint activo; queda `Closed` con una revisión nueva y
  emite `SprintClosed`, que dice a dónde van las tareas sin terminar. Las
  tareas no las toca planning: las mueve issues en reacción al evento (D56).
  El destino tiene que ser un sprint planificado del mismo proyecto, o
  ninguno para el backlog, y se mira al guardar: con sprints en paralelo
  (D86), otra persona puede iniciarlo mientras se cierra este.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "ana" no es miembro del proyecto "PC"
    Y que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Y que el proyecto "PC" tiene el sprint planificado "Sprint 2"

  Escenario: Cerrar el sprint activo llevando lo pendiente al backlog
    Cuando "luis" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 1 y lleva lo pendiente al backlog
    Entonces el sprint "Sprint 1" está cerrado en la revisión 2
    Y se emite "SprintClosed" que lleva lo pendiente al backlog
    Y se avisa a los demás del evento "SprintClosed"

  Escenario: Cerrar el sprint activo llevando lo pendiente a un sprint planificado
    Cuando "luis" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 1 y lleva lo pendiente a "Sprint 2"
    Entonces el sprint "Sprint 1" está cerrado en la revisión 2
    Y se emite "SprintClosed" que lleva lo pendiente a "Sprint 2"

  Escenario: Un admin también cierra un sprint
    Cuando "marta" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 1 y lleva lo pendiente al backlog
    Entonces el sprint "Sprint 1" está cerrado en la revisión 2

  Escenario: Quien solo lee no cierra un sprint
    Cuando "sara" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 1 y lleva lo pendiente al backlog
    Entonces la operación se rechaza porque no tiene permiso
    Y el sprint "Sprint 1" sigue activo

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 1 y lleva lo pendiente al backlog
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Un sprint planificado no se cierra
    Cuando "luis" cierra el sprint "Sprint 2" del proyecto "PC" con revisión 1 y lleva lo pendiente al backlog
    Entonces la operación se rechaza porque el sprint no está activo

  Escenario: Un sprint cerrado no se cierra otra vez
    Dado que "luis" cerró el sprint "Sprint 1" del proyecto "PC" llevando lo pendiente al backlog
    Cuando "luis" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 2 y lleva lo pendiente al backlog
    Entonces la operación se rechaza porque el sprint ya está cerrado
    Y no se emite otro "SprintClosed"

  Escenario: Una revisión antigua se rechaza
    Cuando "luis" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 7 y lleva lo pendiente al backlog
    Entonces la operación se rechaza porque el sprint cambió mientras tanto
    Y el sprint "Sprint 1" sigue activo

  Escenario: El destino no puede ser el mismo sprint
    Cuando "luis" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 1 y lleva lo pendiente a "Sprint 1"
    Entonces la operación se rechaza porque el sprint de destino no está planificado
    Y el sprint "Sprint 1" sigue activo

  Escenario: El destino tiene que ser un sprint planificado
    Dado que el proyecto "PC" tiene un sprint cerrado llamado "Sprint 0"
    Cuando "luis" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 1 y lleva lo pendiente a "Sprint 0"
    Entonces la operación se rechaza porque el sprint de destino no está planificado

  Escenario: El destino que otra persona inicia mientras se cierra no recibe lo pendiente
    Dado que el proyecto "PC" permite sprints en paralelo
    Y que el sprint "Sprint 2" tiene fechas
    Y que "marta" inicia el sprint "Sprint 2" justo antes de que se guarde el cierre
    Cuando "luis" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 1 y lleva lo pendiente a "Sprint 2"
    Entonces la operación se rechaza porque el sprint de destino no está planificado
    Y el sprint "Sprint 1" sigue activo
    Y no se emite ningún "SprintClosed"

  Escenario: El destino tiene que ser del mismo proyecto
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que el proyecto "WEB" tiene el sprint planificado "Sprint WEB"
    Cuando "luis" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 1 y lleva lo pendiente a "Sprint WEB"
    Entonces la operación se rechaza porque el sprint de destino no está planificado

  Escenario: Un destino que no existe se rechaza
    Cuando "luis" cierra el sprint "Sprint 1" del proyecto "PC" con revisión 1 y lleva lo pendiente a un sprint que no existe
    Entonces la operación se rechaza porque el sprint de destino no está planificado

  Escenario: Un sprint de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "WEB"
    Y que el proyecto "WEB" tiene el sprint activo "Sprint WEB" con fechas
    Cuando "luis" cierra el sprint "Sprint WEB" del proyecto "PC" con revisión 1 y lleva lo pendiente al backlog
    Entonces la operación se rechaza porque el sprint no se encuentra

  Escenario: Cerrado el sprint, se puede iniciar el siguiente
    Dado que "luis" cerró el sprint "Sprint 1" del proyecto "PC" llevando lo pendiente a "Sprint 2"
    Y que el sprint "Sprint 2" tiene fechas
    Cuando "luis" inicia el sprint "Sprint 2" del proyecto "PC"
    Entonces el sprint "Sprint 2" está activo
