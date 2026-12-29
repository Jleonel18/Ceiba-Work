# language: es
@E5-2 @E13-3
Característica: Poner límites a las columnas desde el navegador
  Como admin del proyecto
  quiero poner límites a las columnas del tablero desde el navegador.

  Cada columna lleva `wip_limit`, un número o nada, al leer el flujo y en
  `columns` y `from` de `PUT /organizations/{org}/projects/{project}/workflow/columns`
  (D99). Si falta en `columns`, la columna queda sin límite; si en `from` no es
  el guardado, la respuesta es `changed_meanwhile`.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-19T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió al flujo del proyecto "APP" el estado "En revisión" en el grupo "in_progress"

  Escenario: El admin pone límites y un miembro los ve
    Cuando "luis" configura así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             | 999    |
      | Desarrollo | En curso, En revisión | 1      |
      |            | Hecho                 |        |
    Entonces el servidor responde 200
    Y la respuesta trae estas columnas y límites:
      | columna    | límite |
      | Por hacer  | 999    |
      | Desarrollo | 1      |
      | Hecho      |        |
    Cuando "sara" consulta el flujo del proyecto "APP"
    Entonces la respuesta trae estas columnas y límites:
      | columna    | límite |
      | Por hacer  | 999    |
      | Desarrollo | 1      |
      | Hecho      |        |

  Escenario: Una columna enviada sin límite se queda sin él
    Dado que "luis" configuró así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             | 5      |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Cuando "luis" configura así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             |        |
      | Desarrollo | En curso, En revisión | 4      |
      |            | Hecho                 |        |
    Entonces el servidor responde 200
    Y la respuesta trae estas columnas y límites:
      | columna    | límite |
      | Por hacer  |        |
      | Desarrollo | 4      |
      | Hecho      |        |

  Esquema del escenario: Un límite que no vale se rechaza con su código
    Cuando "luis" configura así las columnas del proyecto "APP":
      | columna    | estados               | límite   |
      |            | Por hacer             | <límite> |
      | Desarrollo | En curso, En revisión |          |
      |            | Hecho                 |          |
    Entonces el servidor responde <estado> con el error "<error>"

    Ejemplos:
      | límite | estado | error                     |
      | 0      | 422    | column_limit_out_of_range |
      | 1000   | 422    | column_limit_out_of_range |
      | -1     | 400    | malformed_request         |
      | 2.5    | 400    | malformed_request         |

  Escenario: Unas columnas leídas con otro límite no se pisan
    Dado que "luis" configuró así las columnas del proyecto "APP":
      | columna    | estados               | límite |
      |            | Por hacer             |        |
      | Desarrollo | En curso, En revisión | 3      |
      |            | Hecho                 |        |
    Cuando "luis" configura así las columnas del proyecto "APP" creyendo que la columna "Desarrollo" tiene el límite 4:
      | columna    | estados               | límite |
      |            | Por hacer             |        |
      | Desarrollo | En curso, En revisión | 8      |
      |            | Hecho                 |        |
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: Quien no es admin del proyecto no pone límites
    Cuando "sara" configura así las columnas del proyecto "APP":
      | columna | estados     | límite |
      |         | Por hacer   | 5      |
      |         | En curso    |        |
      |         | Hecho       |        |
      |         | En revisión |        |
    Entonces el servidor responde 403 con el error "not_allowed"
