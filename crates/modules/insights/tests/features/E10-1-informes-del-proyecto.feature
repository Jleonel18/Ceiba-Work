# language: es
@E10-1
Característica: Informes del proyecto
  Como miembro del proyecto
  quiero ver el burndown, la velocidad y la distribución de tareas, para saber
  cómo va el sprint, cuánto solemos terminar y en qué está cada cosa.

  Los informes salen del registro de eventos del proyecto (D97): se vuelve a
  recorrer lo que pasó, así que un sprint cerrado se cuenta como estaba al
  cerrarlo, aunque sus tareas cambien después. El burndown y la velocidad
  cuentan historias, tareas y errores, que son lo que se planifica en un
  sprint (D55): las subtareas son parte de su padre y no cuentan dos veces.
  Verlos pide `ViewProject`, así que también los ve quien solo lee.

  Antecedentes:
    Dado que "luis" es miembro del proyecto y "sara" es solo lectura
    Y que el flujo del proyecto tiene los estados
      | estado    | grupo       |
      | Por hacer | to_do       |
      | En curso  | in_progress |
      | Hecho     | done        |
    Y que en "Por hacer" están estas tareas
      | tarea | tipo    | puntos | sprint   | asignada |
      | 1     | story   | 5      | Sprint 1 | luis     |
      | 2     | task    | 3      | Sprint 1 | ana      |
      | 3     | bug     | -      | Sprint 1 | -        |
      | 4     | task    | 8      | -        | luis     |
      | 5     | epic    | -      | -        | -        |
      | 6     | subtask | 2      | -        | ana      |

  Regla: El burndown dice cuánto queda del sprint en cada momento

    Antecedentes:
      Dado que a las "10:00" empezó el "Sprint 1", que acaba el "2027-01-08"

    Escenario: Cada tarea que se termina baja lo que queda
      Dado que a las "11:00" la tarea 1 pasó a "En curso"
      Y que a las "12:00" la tarea 1 pasó a "Hecho"
      Y que a las "13:00" la tarea 3 pasó a "Hecho"
      Cuando "luis" mira los informes del proyecto
      Entonces el burndown es del "Sprint 1", abierto, que acaba el "2027-01-08"
      Y lo que queda del sprint es
        | hora  | tareas | puntos |
        | 10:00 | 3      | 8      |
        | 12:00 | 2      | 3      |
        | 13:00 | 1      | 3      |

    Escenario: Lo que se añade, se reabre, se vuelve a estimar o se quita también cuenta
      Dado que a las "11:00" la tarea 4 entró en el "Sprint 1"
      Y que a las "12:00" la tarea 2 pasó a "Hecho"
      Y que a las "13:00" la tarea 2 pasó a "En curso"
      Y que a las "14:00" la tarea 1 pasó a valer 2 puntos
      Y que a las "15:00" la tarea 4 salió del sprint
      Y que a las "16:00" se eliminó la tarea 3
      Cuando "luis" mira los informes del proyecto
      Entonces lo que queda del sprint es
        | hora  | tareas | puntos |
        | 10:00 | 3      | 8      |
        | 11:00 | 4      | 16     |
        | 12:00 | 3      | 13     |
        | 13:00 | 4      | 16     |
        | 14:00 | 4      | 13     |
        | 15:00 | 3      | 5      |
        | 16:00 | 2      | 5      |

    Escenario: Lo de un mismo instante es un solo paso
      Dado que a las "11:00" la tarea 1 pasó a "Hecho"
      Y que a las "11:00" la tarea 2 pasó a "Hecho"
      Cuando "luis" mira los informes del proyecto
      Entonces lo que queda del sprint es
        | hora  | tareas | puntos |
        | 10:00 | 3      | 8      |
        | 11:00 | 1      | 0      |

    Escenario: Cambiar el grupo de un estado cambia lo que queda desde entonces
      Dado que a las "11:00" la tarea 1 pasó a "En curso"
      Y que a las "12:00" el estado "En curso" pasó al grupo "done"
      Cuando "luis" mira los informes del proyecto
      Entonces lo que queda del sprint es
        | hora  | tareas | puntos |
        | 10:00 | 3      | 8      |
        | 12:00 | 2      | 3      |

    Escenario: El burndown se queda como estaba al cerrar
      Dado que a las "12:00" la tarea 1 pasó a "Hecho"
      Y que a las "17:00" se cerró el "Sprint 1"
      Y que a las "17:01" la tarea 2 salió del sprint
      Y que a las "18:00" la tarea 1 pasó a "Por hacer"
      Cuando "luis" mira los informes del proyecto
      Entonces el burndown es del "Sprint 1", cerrado, que acaba el "2027-01-08"
      Y lo que queda del sprint es
        | hora  | tareas | puntos |
        | 10:00 | 3      | 8      |
        | 12:00 | 2      | 3      |

    Escenario: Cambiar el nombre o el final del sprint se ve
      Dado que a las "11:00" el "Sprint 1" pasó a llamarse "Entrega" y a acabar el "2027-01-15"
      Cuando "luis" mira los informes del proyecto
      Entonces el burndown es del "Entrega", abierto, que acaba el "2027-01-15"

    Escenario: Se puede mirar el de un sprint anterior
      Dado que a las "17:00" se cerró el "Sprint 1"
      Y que a las "18:00" empezó el "Sprint 2", que acaba el "2027-01-22"
      Cuando "luis" mira los informes del proyecto
      Entonces el burndown es del "Sprint 2", abierto, que acaba el "2027-01-22"
      Y se puede elegir entre "Sprint 2, Sprint 1"
      Cuando "luis" mira los informes del "Sprint 1"
      Entonces el burndown es del "Sprint 1", cerrado, que acaba el "2027-01-08"

    Escenario: Sin sprint abierto se ve el último que se cerró
      Dado que a las "12:00" empezó el "Sprint 2", que acaba el "2027-01-22"
      Y que a las "13:00" se cerró el "Sprint 2"
      Y que a las "14:00" se cerró el "Sprint 1"
      Cuando "luis" mira los informes del proyecto
      Entonces el burndown es del "Sprint 1", cerrado, que acaba el "2027-01-08"

    Escenario: Un sprint que no ha empezado no tiene burndown
      Dado que existe el "Sprint 2" sin empezar
      Cuando "luis" mira los informes del "Sprint 2"
      Entonces no encuentra el sprint

  Regla: La velocidad compara lo comprometido con lo terminado

    Escenario: Se compromete lo que hay al empezar y se termina lo que está hecho al cerrar
      Dado que a las "10:00" empezó el "Sprint 1", que acaba el "2027-01-08"
      Y que a las "11:00" la tarea 4 entró en el "Sprint 1"
      Y que a las "12:00" la tarea 4 pasó a "Hecho"
      Y que a las "13:00" la tarea 1 pasó a "Hecho"
      Y que a las "17:00" se cerró el "Sprint 1"
      Y que a las "17:01" la tarea 2 salió del sprint
      Cuando "luis" mira los informes del proyecto
      Entonces la velocidad es
        | sprint   | tareas comprometidas | puntos comprometidos | tareas terminadas | puntos terminados |
        | Sprint 1 | 3                    | 8                    | 2                 | 13                |

    Escenario: Un sprint abierto todavía no tiene velocidad
      Dado que a las "10:00" empezó el "Sprint 1", que acaba el "2027-01-08"
      Cuando "luis" mira los informes del proyecto
      Entonces no hay velocidad

    Escenario: Se ven los diez últimos sprints cerrados, del más viejo al más nuevo
      Dado que se han cerrado 12 sprints, del "Sprint 1" al "Sprint 12"
      Cuando "luis" mira los informes del proyecto
      Entonces la velocidad va del "Sprint 3" al "Sprint 12"

  Regla: La distribución dice en qué está cada tarea ahora

    Escenario: Por estado, por persona y por tipo
      Dado que a las "11:00" la tarea 1 pasó a "En curso"
      Y que a las "12:00" la tarea 2 pasó a "Hecho"
      Y que a las "13:00" la tarea 3 se asignó a "luis"
      Cuando "luis" mira los informes del proyecto
      Entonces la distribución por estado es
        | estado    | grupo       | tareas |
        | Por hacer | to_do       | 4      |
        | En curso  | in_progress | 1      |
        | Hecho     | done        | 1      |
      Y la distribución por persona es
        | persona | sin terminar | hechas |
        | luis    | 3            | 0      |
        | ana     | 1            | 1      |
        | -       | 1            | 0      |
      Y la distribución por tipo es
        | tipo    | sin terminar | hechas |
        | epic    | 1            | 0      |
        | story   | 1            | 0      |
        | task    | 1            | 1      |
        | bug     | 1            | 0      |
        | subtask | 1            | 0      |

    Escenario: Los estados salen como están ahora en el flujo, también los vacíos
      Dado que a las "11:00" se añadió el estado "Revisión" al grupo "in_progress"
      Y que a las "12:00" el estado "Hecho" pasó a llamarse "Terminado"
      Y que a las "13:00" se quitó el estado "En curso"
      Y que a las "14:00" los estados se ordenaron "Revisión, Por hacer, Terminado"
      Cuando "luis" mira los informes del proyecto
      Entonces la distribución por estado es
        | estado    | grupo       | tareas |
        | Revisión  | in_progress | 0      |
        | Por hacer | to_do       | 6      |
        | Terminado | done        | 0      |

    Escenario: Una tarea eliminada no cuenta
      Dado que a las "11:00" se eliminó la tarea 5
      Cuando "luis" mira los informes del proyecto
      Entonces la distribución por estado es
        | estado    | grupo       | tareas |
        | Por hacer | to_do       | 5      |
        | En curso  | in_progress | 0      |
        | Hecho     | done        | 0      |

  Regla: Los ve quien puede ver el proyecto

    Escenario: Quien solo lee también los ve, aunque no haya empezado ningún sprint
      Cuando "sara" mira los informes del proyecto
      Entonces no hay burndown
      Y no hay velocidad

    Escenario: Quien no es miembro no encuentra el proyecto
      Cuando "eva" mira los informes del proyecto
      Entonces no encuentra los informes del proyecto

    Escenario: Quien ya no puede trabajar en la organización no los ve
      Dado que "luis" ya no puede trabajar en la organización
      Cuando "luis" mira los informes del proyecto
      Entonces no se le permiten los informes

    Escenario: Lo de otro proyecto no cuenta
      Dado que en otro proyecto empezó el "Sprint 9"
      Cuando "luis" mira los informes del proyecto
      Entonces no hay burndown
