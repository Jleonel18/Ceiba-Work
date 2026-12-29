# language: es
@E5-5
Característica: Configurar las columnas del tablero
  Como admin del proyecto
  quiero configurar las columnas del tablero y qué estados caen en cada una.

  Una columna es un tramo seguido de estados (D98): el orden de los estados
  es el de las columnas. Cada estado está en una columna y ninguna está
  vacía. Una columna de un solo estado se llama como él; una de varios tiene
  nombre propio. Se configuran todas a la vez.

  Antecedentes:
    Dado que "marta" creó el proyecto "APP" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "APP"
    Y que "sara" es solo lectura del proyecto "APP"
    Y que "marta" añadió al proyecto "APP" el estado "En revisión" en el grupo en curso

  # Juntar y separar

  Escenario: El admin junta dos estados en una columna
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna    | estados               |
      |            | Por hacer             |
      | Desarrollo | En curso, En revisión |
      |            | Hecho                 |
    Entonces el tablero del proyecto "APP" tiene estas columnas:
      | columna    | estados               |
      | Por hacer  | Por hacer             |
      | Desarrollo | En curso, En revisión |
      | Hecho      | Hecho                 |
    Y los estados del proyecto "APP" están en este orden: "Por hacer", "En curso", "En revisión", "Hecho"
    Y se emite el evento "BoardColumnsConfigured" del proyecto "APP" por "marta"

  Escenario: El admin vuelve a separar una columna
    Dado que "marta" juntó en el proyecto "APP" los estados "En curso" y "En revisión" en la columna "Desarrollo"
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna | estados     |
      |         | Por hacer   |
      |         | En curso    |
      |         | En revisión |
      |         | Hecho       |
    Entonces el tablero del proyecto "APP" tiene las columnas "Por hacer", "En curso", "En revisión" y "Hecho"

  Escenario: Una columna puede juntar estados de grupos distintos
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna | estados             |
      |         | Por hacer           |
      |         | En curso            |
      | Cierre  | En revisión, Hecho  |
    Entonces el tablero del proyecto "APP" tiene las columnas "Por hacer", "En curso" y "Cierre"
    Y el flujo del proyecto "APP" tiene el estado "En revisión" en el grupo en curso

  # El nombre

  Escenario: Una columna de un solo estado se llama como él
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna | estados               |
      | Otro    | Por hacer             |
      | Medio   | En curso, En revisión |
      |         | Hecho                 |
    Entonces el tablero del proyecto "APP" tiene las columnas "Por hacer", "Medio" y "Hecho"

  Escenario: El nombre de una columna se guarda sin espacios a los lados
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna          | estados               |
      |                  | Por hacer             |
      | "  Desarrollo  " | En curso, En revisión |
      |                  | Hecho                 |
    Entonces el tablero del proyecto "APP" tiene las columnas "Por hacer", "Desarrollo" y "Hecho"

  Escenario: Una columna puede llamarse como uno de sus estados
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna  | estados               |
      |          | Por hacer             |
      | En curso | En curso, En revisión |
      |          | Hecho                 |
    Entonces el tablero del proyecto "APP" tiene las columnas "Por hacer", "En curso" y "Hecho"

  Esquema del escenario: Una columna de varios estados necesita un nombre válido
    Cuando "marta" configura así las columnas del proyecto "APP":
      | columna  | estados               |
      |          | Por hacer             |
      | <nombre> | En curso, En revisión |
      |          | Hecho                 |
    Entonces la operación se rechaza porque el nombre de la columna <motivo>
    Y no se emite ningún evento del flujo del proyecto "APP"

    Ejemplos:
      | nombre                                    | motivo                     |
      |                                           | está vacío                 |
      | a123456789a123456789a123456789a123456789b | tiene más de 40 caracteres |

  # Lo que no se admite

  Esquema del escenario: Las columnas llevan cada estado una sola vez
    Cuando "marta" configura las columnas del proyecto "APP" <caso>
    Entonces la operación se rechaza porque <motivo>
    Y no se emite ningún evento del flujo del proyecto "APP"

    Ejemplos:
      | caso                            | motivo                                 |
      | sin el estado "Hecho"           | el orden no incluye todos los estados  |
      | con el estado "Hecho" dos veces | el orden no incluye todos los estados  |
      | con una columna vacía           | una columna se quedaría sin estados    |
      | como ya estaban                 | las columnas ya están así              |

  Esquema del escenario: Unas columnas que cambiaron desde que se leyeron no se pisan
    Dado que "marta" juntó en el proyecto "APP" los estados "En curso" y "En revisión" en la columna "Desarrollo"
    Cuando "marta" separa todas las columnas del proyecto "APP" <caso>
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el tablero del proyecto "APP" tiene las columnas "Por hacer", "Desarrollo" y "Hecho"
    Y no se emite ningún evento del flujo del proyecto "APP"

    Ejemplos:
      | caso                                       |
      | viéndolas aún separadas                    |
      | creyendo que "Desarrollo" se llama "Antes" |

  Esquema del escenario: Solo el admin del proyecto configura las columnas
    Cuando "<persona>" configura las columnas del proyecto "APP" juntando "En curso" y "En revisión"
    Entonces la operación se rechaza porque no tiene permiso

    Ejemplos:
      | persona |
      | luis    |
      | sara    |

  Escenario: Quien no es miembro no averigua si el proyecto existe
    Dado que "pedro" no es miembro del proyecto "APP"
    Cuando "pedro" configura las columnas del proyecto "APP" juntando "En curso" y "En revisión"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  # Los demás cambios del flujo

  Escenario: Un estado nuevo llega en una columna propia, al final
    Dado que "marta" juntó en el proyecto "APP" los estados "En curso" y "En revisión" en la columna "Desarrollo"
    Cuando "marta" añade al proyecto "APP" el estado "Publicado" en el grupo hecho
    Entonces el tablero del proyecto "APP" tiene las columnas "Por hacer", "Desarrollo", "Hecho" y "Publicado"

  Escenario: Ordenar los estados mueve columnas enteras
    Dado que "marta" juntó en el proyecto "APP" los estados "En curso" y "En revisión" en la columna "Desarrollo"
    Cuando "marta" ordena los estados del proyecto "APP" así: "En revisión", "En curso", "Por hacer", "Hecho"
    Entonces el tablero del proyecto "APP" tiene estas columnas:
      | columna    | estados               |
      | Desarrollo | En revisión, En curso |
      | Por hacer  | Por hacer             |
      | Hecho      | Hecho                 |

  Escenario: Un orden que parte una columna se rechaza
    Dado que "marta" juntó en el proyecto "APP" los estados "En curso" y "En revisión" en la columna "Desarrollo"
    Cuando "marta" ordena los estados del proyecto "APP" así: "En curso", "Por hacer", "En revisión", "Hecho"
    Entonces la operación se rechaza porque ese orden parte una columna

  Escenario: Al quitar un estado, la columna a la que le queda uno se llama como él
    Dado que "marta" juntó en el proyecto "APP" los estados "En curso" y "En revisión" en la columna "Desarrollo"
    Cuando "marta" quita el estado "En revisión" del proyecto "APP"
    Entonces el tablero del proyecto "APP" tiene las columnas "Por hacer", "En curso" y "Hecho"

  Escenario: Un estado con tareas que no se puede quitar vuelve a su columna
    Dado que "marta" juntó en el proyecto "APP" los estados "En curso" y "En revisión" en la columna "Desarrollo"
    Y que el estado "En revisión" del proyecto "APP" tiene tareas
    Cuando "marta" quita el estado "En revisión" del proyecto "APP"
    Entonces el tablero del proyecto "APP" tiene las columnas "Por hacer", "Desarrollo" y "Hecho"
