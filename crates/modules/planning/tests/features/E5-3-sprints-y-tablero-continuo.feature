# language: es
@E5-3
Característica: Los sprints con el tablero continuo
  Como equipo que trabaja sin sprints
  quiero que no se inicie ninguno mientras el tablero es continuo
  sin perder los que estaban planificados.

  Con el tablero continuo no se inicia ningún sprint (D100). Los planificados
  se conservan y, al volver a los sprints, se inician como antes. Cerrar un
  sprint se puede siempre.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" un sprint con nombre "Sprint 1", inicio "2026-12-01" y fin "2026-12-14"

  Escenario: No se inicia un sprint con el tablero continuo
    Dado que el tablero del proyecto "PC" es continuo
    Cuando "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque el tablero no usa sprints
    Y el sprint sigue en estado "Planned"
    Y no se emite el evento "SprintStarted"

  Escenario: Al volver a los sprints, el planificado se inicia
    Dado que el tablero del proyecto "PC" es continuo
    Y que el tablero del proyecto "PC" vuelve a ser por sprints
    Cuando "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces el sprint está en estado "Active" y revisión 2

  Escenario: Quien no puede planificar no llega a saber cómo es el tablero
    Dado que el tablero del proyecto "PC" es continuo
    Cuando "sara" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: Una revisión vieja se responde antes que el tablero
    Dado que el tablero del proyecto "PC" es continuo
    Cuando "luis" inicia el sprint actual en el proyecto "PC" con revisión 7
    Entonces la operación se rechaza porque el sprint cambió mientras tanto

  Escenario: Un sprint activo se cierra con el tablero continuo
    Dado que el proyecto "PC" tiene el sprint activo "Sprint 0" con fechas
    Y que el tablero del proyecto "PC" es continuo
    Cuando "luis" cierra el sprint "Sprint 0" del proyecto "PC" con revisión 1 y lleva lo pendiente al backlog
    Entonces el sprint "Sprint 0" está cerrado en la revisión 2
