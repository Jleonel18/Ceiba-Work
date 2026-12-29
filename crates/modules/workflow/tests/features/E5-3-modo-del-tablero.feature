# language: es
@E5-3
Característica: Tablero por sprints o continuo
  Como admin del proyecto
  quiero elegir si el tablero funciona por sprints o es continuo
  para trabajar como lo hace el equipo.

  Lo elige quien tiene `ConfigureProject` (D100). La plantilla Kanban nace
  con el tablero continuo; Scrum y seguimiento de errores, por sprints. Con
  un sprint activo no se puede pasar a continuo; volver a sprints siempre se
  puede. Cada cambio sube la revisión del flujo y emite `BoardModeChanged`.

  Antecedentes:
    Dado que "marta" creó el proyecto "APP" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "APP"
    Y que "sara" es solo lectura del proyecto "APP"

  Esquema del escenario: La plantilla decide con qué tablero nace el proyecto
    Dado que "marta" creó el proyecto "NEW" con la plantilla <plantilla> en español
    Entonces el tablero del proyecto "NEW" es <tablero>

    Ejemplos:
      | plantilla              | tablero     |
      | Scrum                  | por sprints |
      | Kanban                 | continuo    |
      | seguimiento de errores | por sprints |

  Escenario: El admin pasa el tablero a continuo
    Cuando "marta" pasa el tablero del proyecto "APP" a continuo
    Entonces el tablero del proyecto "APP" es continuo
    Y el flujo del proyecto "APP" está en la revisión 2
    Y se emite el evento "BoardModeChanged" del proyecto "APP" por "marta" a continuo

  Escenario: El admin vuelve a los sprints
    Dado que "marta" creó el proyecto "KAN" con la plantilla Kanban en español
    Cuando "marta" pasa el tablero del proyecto "KAN" a por sprints
    Entonces el tablero del proyecto "KAN" es por sprints
    Y se emite el evento "BoardModeChanged" del proyecto "KAN" por "marta" a por sprints

  Esquema del escenario: Pedir el tablero que ya se tiene no cambia nada
    Dado que "marta" creó el proyecto "NEW" con la plantilla <plantilla> en español
    Cuando "marta" pasa el tablero del proyecto "NEW" a <tablero>
    Entonces la operación se rechaza porque el tablero ya funciona así
    Y el flujo del proyecto "NEW" está en la revisión 1
    Y no se emite ningún "BoardModeChanged"
    Y no se pregunta por los sprints activos

    Ejemplos:
      | plantilla | tablero     |
      | Scrum     | por sprints |
      | Kanban    | continuo    |

  Escenario: Con un sprint activo no se pasa a continuo
    Dado que el proyecto "APP" tiene un sprint activo
    Cuando "marta" pasa el tablero del proyecto "APP" a continuo
    Entonces la operación se rechaza porque hay un sprint activo
    Y el tablero del proyecto "APP" es por sprints
    Y no se emite ningún "BoardModeChanged"

  Escenario: Volver a los sprints se puede también con un sprint activo
    Dado que "marta" creó el proyecto "KAN" con la plantilla Kanban en español
    Y que el proyecto "KAN" tiene un sprint activo
    Cuando "marta" pasa el tablero del proyecto "KAN" a por sprints
    Entonces el tablero del proyecto "KAN" es por sprints
    Y no se pregunta por los sprints activos

  Esquema del escenario: Solo un admin elige el tablero
    Dado que el proyecto "APP" tiene un sprint activo
    Cuando "<persona>" pasa el tablero del proyecto "APP" a continuo
    Entonces la operación se rechaza porque no tiene permiso
    Y el tablero del proyecto "APP" es por sprints
    Y no se pregunta por los sprints activos

    Ejemplos:
      | persona |
      | luis    |
      | sara    |

  Escenario: Quien no es miembro no encuentra el proyecto
    Dado que "ana" no es miembro del proyecto "APP"
    Cuando "ana" pasa el tablero del proyecto "APP" a continuo
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Y no se pregunta por los sprints activos
