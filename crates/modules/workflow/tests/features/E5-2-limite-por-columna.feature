# language: es
@E5-2
Característica: Límite de tareas por columna
  Como admin del proyecto
  quiero poner un límite de tareas a una columna del tablero.

  El límite es opcional, un número entero de 1 a 999, y es de la columna
  (D99), tenga uno o varios estados. Se guarda con las demás columnas. Pasarse
  no bloquea nada.

  Antecedentes:
    Dado que "marta" creó el proyecto "APP" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "APP"
    Y que "sara" es solo lectura del proyecto "APP"
    Y que "marta" añadió al proyecto "APP" el estado "En revisión" en el grupo en curso

  # Poner, cambiar y quitar

  Escenario: El admin pone un límite a una columna de un estado y a otra de varios
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             | 5      |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Entonces el tablero del proyecto "APP" tiene estas columnas:
      | columna    | estados               | límite |
      | Por hacer  | Por hacer             | 5      |
      | Desarrollo | En curso, En revisión | 3      |
      | Hecho      | Hecho                 |        |
    Y se emite el evento "BoardColumnsConfigured" del proyecto "APP" por "marta"

  Escenario: El admin cambia solo un límite
    Dado que "marta" configuró así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             | 5      |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             | 8      |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Entonces el tablero del proyecto "APP" tiene estas columnas:
      | columna    | estados               | límite |
      | Por hacer  | Por hacer             | 8      |
      | Desarrollo | En curso, En revisión | 3      |
      | Hecho      | Hecho                 |        |

  Escenario: El admin quita un límite
    Dado que "marta" configuró así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             | 5      |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             |        |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Entonces el tablero del proyecto "APP" tiene estas columnas:
      | columna    | estados               | límite |
      | Por hacer  | Por hacer             |        |
      | Desarrollo | En curso, En revisión | 3      |
      | Hecho      | Hecho                 |        |

  Esquema del escenario: El límite va de 1 a 999
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna | estados     | límite   |
      |         | Por hacer   | <límite> |
      |         | En curso    |          |
      |         | Hecho       |          |
      |         | En revisión |          |
    Entonces el tablero del proyecto "APP" tiene estas columnas:
      | columna     | estados     | límite   |
      | Por hacer   | Por hacer   | <límite> |
      | En curso    | En curso    |          |
      | Hecho       | Hecho       |          |
      | En revisión | En revisión |          |

    Ejemplos:
      | límite |
      | 1      |
      | 999    |

  Esquema del escenario: Un límite fuera de rango se rechaza
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna    | estados               | límite   |
      |            | Por hacer             |          |
      | Desarrollo | En curso, En revisión | <límite> |
      |            | Hecho                 |          |
    Entonces la operación se rechaza porque el límite está fuera de rango
    Y no se emite ningún evento del flujo del proyecto "APP"

    Ejemplos:
      | límite |
      | 0      |
      | 1000   |

  # Los demás cambios del flujo

  Escenario: Ordenar los estados lleva cada límite con su columna
    Dado que "marta" configuró así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             | 5      |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Cuando "marta" ordena los estados del proyecto "APP" así: "En curso", "En revisión", "Hecho", "Por hacer"
    Entonces el tablero del proyecto "APP" tiene estas columnas:
      | columna    | estados               | límite |
      | Desarrollo | En curso, En revisión | 3      |
      | Hecho      | Hecho                 |        |
      | Por hacer  | Por hacer             | 5      |

  Escenario: Al quitar un estado, su columna conserva el límite
    Dado que "marta" configuró así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             |        |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Cuando "marta" quita el estado "En revisión" del proyecto "APP"
    Entonces el tablero del proyecto "APP" tiene estas columnas:
      | columna   | estados   | límite |
      | Por hacer | Por hacer |        |
      | En curso  | En curso  | 3      |
      | Hecho     | Hecho     |        |

  Escenario: Un estado nuevo llega sin límite
    Dado que "marta" configuró así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             | 5      |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Cuando "marta" añade al proyecto "APP" el estado "Publicado" en el grupo hecho
    Entonces el tablero del proyecto "APP" tiene estas columnas:
      | columna    | estados               | límite |
      | Por hacer  | Por hacer             | 5      |
      | Desarrollo | En curso, En revisión | 3      |
      | Hecho      | Hecho                 |        |
      | Publicado  | Publicado             |        |

  # Quién y cuándo

  Escenario: Unas columnas leídas con otro límite no se pisan
    Dado que "marta" configuró así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             |        |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Cuando "marta" quita todos los límites del proyecto "APP" creyendo que el de "Desarrollo" es 4
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el tablero del proyecto "APP" tiene estas columnas:
      | columna    | estados               | límite |
      | Por hacer  | Por hacer             |        |
      | Desarrollo | En curso, En revisión | 3      |
      | Hecho      | Hecho                 |        |
    Y no se emite ningún evento del flujo del proyecto "APP"

  Esquema del escenario: Solo el admin del proyecto pone límites
    Cuando "<persona>" configura así las columnas del proyecto "APP":
      | columna | estados     | límite |
      |         | Por hacer   | 5      |
      |         | En curso    |        |
      |         | Hecho       |        |
      |         | En revisión |        |
    Entonces la operación se rechaza porque no tiene permiso

    Ejemplos:
      | persona |
      | luis    |
      | sara    |
