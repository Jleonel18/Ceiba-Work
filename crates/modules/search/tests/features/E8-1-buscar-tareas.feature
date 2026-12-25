# language: es
@E8-1
Característica: Buscar tareas
  Como miembro del proyecto
  quiero buscar sus tareas por cualquier campo para encontrar lo que me interesa.

  Buscar pide `ViewProject`, así que también busca quien solo lee. La búsqueda
  se hace sobre las tareas de un solo proyecto (D87). Los textos y los nombres
  se comparan sin distinguir mayúsculas ni acentos, lo vacío va siempre al
  final al ordenar, y los empates y el orden por defecto van por número.

  Antecedentes:
    Dado que hoy es "2026-12-24T23:30:00Z"
    Y que "marta" y "luis" son miembros del proyecto "PC" y "sara" es solo lectura
    Y que "nora" también es miembro del proyecto
    Y que el proyecto tiene estos estados
      | estado    | grupo    |
      | Por hacer | todo     |
      | En curso  | en_curso |
      | Hecho     | hecho    |
    Y que el proyecto tiene estos sprints
      | sprint   | activo |
      | Sprint 0 | no     |
      | Sprint 1 | sí     |
      | Sprint 2 | no     |
    Y que el proyecto tiene las versiones "0.9, 1.0, 2.0, 3.0"
    Y que el proyecto tiene estas tareas
      | clave | tipo     | título                           | estado    | asignado   | creador | prioridad | puntos | etiquetas      | sprint   | versión | padre | inicio     | vencimiento | creada     | actualizada | orden |
      | PC-1  | épica    | Acceso al sistema                | En curso  | marta      | marta   | alta      | -      | seguridad      | -        | 1.0     | -     | -          | -           | 2026-11-01 | 2026-12-01  | m     |
      | PC-2  | historia | Iniciar sesión con correo        | En curso  | luis       | marta   | media     | 5      | seguridad, ux  | Sprint 1 | 1.0     | PC-1  | 2026-12-01 | 2026-12-20  | 2026-11-02 | 2026-12-24  | c     |
      | PC-3  | error    | El botón Atrás no funciona       | Por hacer | -          | sara    | más_alta  | 3      | ux             | Sprint 2 | -       | PC-1  | -          | 2026-12-24  | 2026-12-24 | 2026-12-24  | a     |
      | PC-4  | tarea    | Preparar la integración continua | Hecho     | José Núñez | marta   | baja      | 8      | -              | Sprint 0 | 0.9     | -     | -          | -           | 2026-10-15 | 2026-11-01  | b     |
      | PC-5  | subtarea | Validar el correo                | Por hacer | luis       | luis    | -         | -      | -              | -        | -       | PC-2  | -          | -           | 2026-12-10 | 2026-12-10  | e     |
      | PC-6  | historia | Recuperar contraseña             | Por hacer | sin nombre | sara    | -         | -      | deuda técnica  | -        | 2.0     | -     | -          | 2026-12-31  | 2026-12-01 | 2026-12-23  | d     |
    Y que "PC-2" tiene la descripción "Con el correo de la empresa y LOGIN único"
    Y que "PC-3" tiene la descripción "Al volver se pierde la sesión"

  Escenario: Una búsqueda vacía devuelve todas las tareas por número
    Cuando "luis" busca «   »
    Entonces encuentra, en este orden, "PC-1, PC-2, PC-3, PC-4, PC-5, PC-6"

  Esquema del escenario: Se busca por los campos de una tarea
    Cuando "luis" busca «<búsqueda>»
    Entonces encuentra, en este orden, "<tareas>"

    Ejemplos:
      | búsqueda                                  | tareas                       |
      | clave = pc-4                              | PC-4                         |
      | key IN (PC-2, PC-99)                      | PC-2                         |
      | tipo = error                              | PC-3                         |
      | type EN (story, épica)                    | PC-1, PC-2, PC-6             |
      | estado = "en curso"                       | PC-1, PC-2                   |
      | estado NO EN ("Por hacer", "En curso")    | PC-4                         |
      | grupo = hecho                             | PC-4                         |
      | grupo != done                             | PC-1, PC-2, PC-3, PC-5, PC-6 |
      | asignado = LUIS                           | PC-2, PC-5                   |
      | asignado = "jose nunez"                   | PC-4                         |
      | creador = sara                            | PC-3, PC-6                   |
      | prioridad > media                         | PC-1, PC-3                   |
      | priority <= medium                        | PC-2, PC-4                   |
      | puntos >= 5                               | PC-2, PC-4                   |
      | etiqueta = SEGURIDAD                      | PC-1, PC-2                   |
      | etiqueta EN (ux, "deuda tecnica")         | PC-2, PC-3, PC-6             |
      | sprint = "sprint 2"                       | PC-3                         |
      | versión = 1.0                             | PC-1, PC-2                   |
      | versión = 3.0                             |                              |
      | padre = PC-1                              | PC-2, PC-3                   |
      | epica = PC-99                             |                              |
      | título = "acceso al SISTEMA"              | PC-1                         |
      | titulo ~ "BOTON ATRAS"                    | PC-3                         |
      | descripción ~ login                       | PC-2                         |
      | texto ~ sesion                            | PC-2, PC-3                   |

  Esquema del escenario: Las negaciones incluyen las tareas con el campo vacío
    A diferencia de Jira, una tarea sin responsable es distinta de "luis".

    Cuando "marta" busca «<búsqueda>»
    Entonces encuentra, en este orden, "<tareas>"

    Ejemplos:
      | búsqueda                         | tareas                       |
      | asignado != luis                 | PC-1, PC-3, PC-4, PC-6       |
      | asignado NOT IN (luis, marta)    | PC-3, PC-4, PC-6             |
      | etiqueta != ux                   | PC-1, PC-4, PC-5, PC-6       |
      | etiqueta NO EN (ux, seguridad)   | PC-4, PC-5, PC-6             |
      | padre != PC-1                    | PC-1, PC-4, PC-5, PC-6       |
      | vence != hoy()                   | PC-1, PC-2, PC-4, PC-5, PC-6 |
      | descripción !~ sesión            | PC-1, PC-2, PC-4, PC-5, PC-6 |
      | NOT puntos < 100                 | PC-1, PC-5, PC-6             |

  Esquema del escenario: Se buscan los campos vacíos
    Cuando "luis" busca «<búsqueda>»
    Entonces encuentra, en este orden, "<tareas>"

    Ejemplos:
      | búsqueda                  | tareas                       |
      | asignado ESTÁ VACÍO       | PC-3                         |
      | priority IS EMPTY         | PC-5, PC-6                   |
      | puntos ESTA VACIO         | PC-1, PC-5, PC-6             |
      | etiqueta ESTÁ VACÍO       | PC-4, PC-5                   |
      | sprint ESTÁ VACÍO         | PC-1, PC-5, PC-6             |
      | versión NO ESTÁ VACÍO     | PC-1, PC-2, PC-4, PC-6       |
      | padre ESTÁ NO VACÍO       | PC-2, PC-3, PC-5             |
      | inicio IS NOT EMPTY       | PC-2                         |
      | vencimiento ESTÁ VACÍO    | PC-1, PC-4, PC-5             |
      | descripción ESTÁ VACÍO    | PC-1, PC-4, PC-5, PC-6       |

  Esquema del escenario: Y va antes que O, y los paréntesis mandan
    Cuando "luis" busca «<búsqueda>»
    Entonces encuentra, en este orden, "<tareas>"

    Ejemplos:
      | búsqueda                                             | tareas           |
      | tipo = error O tipo = historia Y puntos > 3          | PC-2, PC-3       |
      | (tipo = error O tipo = historia) Y puntos > 3        | PC-2             |
      | NOT (estado = Hecho O asignado = luis)               | PC-1, PC-3, PC-6 |
      | NO estado = hecho AND asignado = luis                | PC-2, PC-5       |
      | type = bug or tipo = épica y not asignado esta vacio | PC-1, PC-3       |

  Esquema del escenario: Las fechas se comparan con un día, también con hoy
    Cuando "luis" busca «<búsqueda>»
    Entonces encuentra, en este orden, "<tareas>"

    Ejemplos:
      | búsqueda                        | tareas           |
      | vence = hoy()                   | PC-3             |
      | vencimiento < today()           | PC-2             |
      | due >= hoy()                    | PC-3, PC-6       |
      | vence <= hoy() + 1s             | PC-2, PC-3, PC-6 |
      | vence > today()-7d              | PC-2, PC-3, PC-6 |
      | vence < hoy() - 4294967295s     |                  |
      | vence < hoy() + 4294967295s     | PC-2, PC-3, PC-6 |
      | inicio <= 2026-12-01            | PC-2             |
      | creada = hoy()                  | PC-3             |
      | creada < 2026-11-01             | PC-4             |
      | actualizada >= hoy() - 1d       | PC-2, PC-3, PC-6 |

  Esquema del escenario: currentUser() es quien busca
    Cuando "<persona>" busca «<búsqueda>»
    Entonces encuentra, en este orden, "<tareas>"

    Ejemplos:
      | persona | búsqueda                  | tareas                 |
      | luis    | asignado = currentUser()  | PC-2, PC-5             |
      | luis    | asignado != yo()          | PC-1, PC-3, PC-4, PC-6 |
      | marta   | creador = yo()            | PC-1, PC-2, PC-4       |
      | nora    | asignado = yo()           |                        |
      | sara    | creador EN (yo(), luis)   | PC-3, PC-5, PC-6       |

  Escenario: currentUser() es la cuenta, no el nombre
    Dado que "PC-4" está asignada a otra cuenta que también se llama "luis"
    Cuando "luis" busca «asignado = yo()»
    Entonces encuentra, en este orden, "PC-2, PC-5"
    Cuando "luis" busca «asignado = luis»
    Entonces encuentra, en este orden, "PC-2, PC-4, PC-5"

  Escenario: Alguien sin nombre conocido sigue siendo un responsable
    Cuando "luis" busca «asignado NO ESTÁ VACÍO»
    Entonces encuentra, en este orden, "PC-1, PC-2, PC-4, PC-5, PC-6"
    Cuando "luis" busca «ORDER BY asignado»
    Entonces encuentra, en este orden, "PC-4, PC-2, PC-5, PC-1, PC-3, PC-6"

  Escenario: activeSprint() es cualquier sprint activo
    Cuando "luis" busca «sprint = activeSprint()»
    Entonces encuentra, en este orden, "PC-2"
    Cuando "luis" busca «sprint != sprintActivo()»
    Entonces encuentra, en este orden, "PC-1, PC-3, PC-4, PC-5, PC-6"
    Dado que el sprint "Sprint 2" también está activo
    Cuando "luis" busca «sprint = sprintActivo()»
    Entonces encuentra, en este orden, "PC-2, PC-3"

  Escenario: Sin sprints activos activeSprint() no encuentra nada
    Dado que ningún sprint está activo
    Cuando "luis" busca «sprint = activeSprint()»
    Entonces encuentra, en este orden, ""

  Escenario: Un sprint cerrado que se llama como el activo no es el activo
    Dado que "PC-4" está en un sprint cerrado que también se llama "Sprint 1"
    Cuando "luis" busca «sprint = activeSprint()»
    Entonces encuentra, en este orden, "PC-2"
    Cuando "luis" busca «sprint = "Sprint 1"»
    Entonces encuentra, en este orden, "PC-2, PC-4"

  Esquema del escenario: Se ordena con lo vacío al final y los empates por número
    Cuando "luis" busca «<orden>»
    Entonces encuentra, en este orden, "<tareas>"

    Ejemplos:
      | orden                                     | tareas                             |
      | ORDER BY clave DESC                       | PC-6, PC-5, PC-4, PC-3, PC-2, PC-1 |
      | ORDENAR POR tipo                          | PC-1, PC-2, PC-6, PC-4, PC-3, PC-5 |
      | ORDENAR POR estado                        | PC-3, PC-5, PC-6, PC-1, PC-2, PC-4 |
      | ORDENAR POR estado DESC                   | PC-4, PC-1, PC-2, PC-3, PC-5, PC-6 |
      | ORDENAR POR grupo                         | PC-3, PC-5, PC-6, PC-1, PC-2, PC-4 |
      | ORDENAR POR prioridad                     | PC-4, PC-2, PC-1, PC-3, PC-5, PC-6 |
      | ORDENAR POR prioridad DESC                | PC-3, PC-1, PC-2, PC-4, PC-5, PC-6 |
      | ORDENAR POR puntos DESC                   | PC-4, PC-2, PC-3, PC-1, PC-5, PC-6 |
      | ORDENAR POR creador                       | PC-5, PC-1, PC-2, PC-4, PC-3, PC-6 |
      | ORDENAR POR sprint                        | PC-4, PC-2, PC-3, PC-1, PC-5, PC-6 |
      | ORDENAR POR versión                       | PC-4, PC-1, PC-2, PC-6, PC-3, PC-5 |
      | ORDENAR POR padre                         | PC-2, PC-3, PC-5, PC-1, PC-4, PC-6 |
      | ORDENAR POR vencimiento                   | PC-2, PC-3, PC-6, PC-1, PC-4, PC-5 |
      | ORDENAR POR vencimiento DESC              | PC-6, PC-3, PC-2, PC-1, PC-4, PC-5 |
      | ORDENAR POR inicio                        | PC-2, PC-1, PC-3, PC-4, PC-5, PC-6 |
      | ORDENAR POR creada                        | PC-4, PC-1, PC-2, PC-6, PC-5, PC-3 |
      | ORDENAR POR actualizada DESC              | PC-2, PC-3, PC-6, PC-5, PC-1, PC-4 |
      | ORDENAR POR título                        | PC-1, PC-3, PC-2, PC-4, PC-6, PC-5 |
      | ORDENAR POR descripción                   | PC-3, PC-2, PC-1, PC-4, PC-5, PC-6 |
      | ORDENAR POR orden                         | PC-3, PC-4, PC-2, PC-6, PC-5, PC-1 |
      | ORDENAR POR estado, prioridad DESC        | PC-3, PC-5, PC-6, PC-1, PC-2, PC-4 |
      | tipo = historia ORDENAR POR clave DESC    | PC-6, PC-2                         |

  Escenario: Una descripción vacía cuenta como vacía también al ordenar
    Dado que "PC-1" tiene la descripción ""
    Cuando "luis" busca «descripción ESTÁ VACÍO»
    Entonces encuentra, en este orden, "PC-1, PC-4, PC-5, PC-6"
    Cuando "luis" busca «ORDENAR POR descripción»
    Entonces encuentra, en este orden, "PC-3, PC-2, PC-1, PC-4, PC-5, PC-6"

  Escenario: La respuesta lleva la búsqueda leída
    Cuando "luis" busca «TIPO = BUG»
    Entonces la búsqueda devuelta en español es «tipo = error»

  Esquema del escenario: Un nombre que el proyecto no tiene es un error
    Cuando "luis" busca «<búsqueda>»
    Entonces se rechaza porque el campo "<campo>" no conoce "<término>"

    Ejemplos:
      | búsqueda                            | campo    | término    |
      | estado = Revisión                   | status   | Revisión   |
      | estado NO EN (Hecho, Bloqueado)     | status   | Bloqueado  |
      | asignado = pedro                    | assignee | pedro      |
      | creador != pedro                    | reporter | pedro      |
      | sprint = "Sprint 9"                 | sprint   | Sprint 9   |
      | NOT (versión = 4.0 O tipo = error)  | version  | 4.0        |

  Escenario: Un miembro sin tareas es una persona conocida
    Cuando "luis" busca «asignado = nora»
    Entonces encuentra, en este orden, ""

  Escenario: Quien solo lee también busca
    Cuando "sara" busca «tipo = error»
    Entonces encuentra, en este orden, "PC-3"

  Esquema del escenario: Sin permiso no se dice nada de la búsqueda
    Dado que "raul" es miembro del proyecto pero no puede verlo
    Cuando "<persona>" busca «<búsqueda>»
    Entonces se rechaza porque <motivo>

    Ejemplos:
      | persona | búsqueda     | motivo                       |
      | ana     | tipo = error | el proyecto no se encuentra  |
      | ana     | tipo =       | el proyecto no se encuentra  |
      | raul    | tipo = error | no tiene permiso             |
      | raul    | tipo =       | no tiene permiso             |
      | luis    | tipo =       | la búsqueda no se entiende   |
