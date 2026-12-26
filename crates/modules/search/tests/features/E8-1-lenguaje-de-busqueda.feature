# language: es
@E8-1
Característica: El lenguaje de búsqueda
  Como persona del equipo
  quiero escribir la búsqueda en mi idioma y que se me devuelva ordenada
  para entenderla, guardarla y saber dónde me equivoqué.

  Las palabras de los dos idiomas valen siempre, mezcladas, sin distinguir
  mayúsculas ni acentos. Una búsqueda se escribe de una sola forma en cada
  idioma, y lo que se escribe se lee como la misma búsqueda.

  Esquema del escenario: La búsqueda se escribe en su forma canónica
    Cuando se lee la búsqueda «<texto>»
    Entonces en español se escribe «<español>»
    Y en inglés se escribe «<inglés>»

    Ejemplos:
      | texto                                            | español                                        | inglés                                              |
      |                                                  |                                                |                                                     |
      | TIPO = ERROR and Priority>medium                 | tipo = error Y prioridad > media               | type = bug AND priority > medium                    |
      | estado = "En curso" o asignado = yo()            | estado = "En curso" O asignado = yo()          | status = "En curso" OR assignee = currentUser()     |
      | (tipo = tarea o tipo = error) y puntos >= 3      | (tipo = tarea O tipo = error) Y puntos >= 3    | (type = task OR type = bug) AND points >= 3         |
      | type = task or (type = bug and points >= 3)      | tipo = tarea O tipo = error Y puntos >= 3      | type = task OR type = bug AND points >= 3           |
      | ((clave = PC-1) y (clave = PC-2 y clave = PC-3)) | clave = PC-1 Y clave = PC-2 Y clave = PC-3     | key = PC-1 AND key = PC-2 AND key = PC-3            |
      | no (tipo = épica o tipo = historia)              | NO (tipo = épica O tipo = historia)            | NOT (type = epic OR type = story)                   |
      | not (clave = PC-1)                               | NO clave = PC-1                                | NOT key = PC-1                                      |
      | NOT (NOT clave = PC-1)                           | NO (NO clave = PC-1)                           | NOT (NOT key = PC-1)                                |
      | etiquetas NO EN (ux, "deuda técnica")            | etiqueta NO EN (ux, "deuda técnica")           | label NOT IN (ux, "deuda técnica")                  |
      | priority in (low, highest)                       | prioridad EN (baja, más_alta)                  | priority IN (low, highest)                          |
      | prioridad = "Más baja"                           | prioridad = más_baja                           | priority = lowest                                   |
      | grupo en (por_hacer, "en curso", done)           | grupo EN (por_hacer, en_curso, hecho)          | group IN (todo, in_progress, done)                  |
      | statusCategory = hecho                           | grupo = hecho                                  | group = done                                        |
      | asignado esta vacio                              | asignado ESTÁ VACÍO                            | assignee IS EMPTY                                   |
      | epic no esta vacio                               | padre NO ESTÁ VACÍO                            | parent IS NOT EMPTY                                 |
      | vence ESTÁ NO VACÍO                              | vencimiento NO ESTÁ VACÍO                      | due IS NOT EMPTY                                    |
      | sprint = sprintActivo() y informador != ana      | sprint = sprintActivo() Y creador != ana       | sprint = activeSprint() AND reporter != ana         |
      | due < today()-7d                                 | vencimiento < hoy() - 7d                       | due < today() - 7d                                  |
      | due <= hoy() + 2s                                | vencimiento <= hoy() + 2s                      | due <= today() + 2w                                 |
      | creada >= 2026-12-24 y actualizada < hoy()       | creada >= 2026-12-24 Y actualizada < hoy()     | created >= 2026-12-24 AND updated < today()         |
      | title !~ 'di "hola"' and texto ~ "a\\\\b"          | título !~ "di \\"hola\\"" Y texto ~ "a\\\\b"       | title !~ "di \\"hola\\"" AND text ~ "a\\\\b"            |
      | estado = "Y" o versión = ""                      | estado = "Y" O versión = ""                    | status = "Y" OR version = ""                        |
      | etiqueta = 'order' y titulo ~ "(x)"              | etiqueta = "order" Y título ~ "(x)"            | label = "order" AND title ~ "(x)"                   |
      | tipo = bug ordenar por prioridad desc, clave asc | tipo = error ORDENAR POR prioridad DESC, clave | type = bug ORDER BY priority DESC, key              |
      | Order By Vence, TITULO Desc                      | ORDENAR POR vencimiento, título DESC           | ORDER BY due, title DESC                            |

  Escenario: Lo escrito en español se muestra en inglés y vuelve igual
    Cuando se lee la búsqueda «asignado = yo() Y (versión EN ("1.0", "2.0") O descripción ~ login) ORDENAR POR orden»
    Entonces en inglés se escribe «assignee = currentUser() AND (version IN (1.0, 2.0) OR description ~ login) ORDER BY rank»
    Y lo escrito en inglés y en español se lee como la misma búsqueda

  Esquema del escenario: Cada error dice dónde está
    Cuando se lee la búsqueda «<texto>»
    Entonces se rechaza porque <problema> en la posición <posición> con el término «<término>»

    Ejemplos:
      | texto                                | problema                      | posición | término      |
      | tipo = error Y                       | no se esperaba                | 14       |              |
      | tipo error                           | no se esperaba                | 5        | error        |
      | tipo = error clave = PC-1            | no se esperaba                | 13       | clave        |
      | NOT NOT tipo = error                 | no se esperaba                | 4        | NOT          |
      | (tipo = error                        | no se esperaba                | 13       |              |
      | tipo = error)                        | no se esperaba                | 12       | )            |
      | estado = y                           | no se esperaba                | 9        | y            |
      | estado IN ()                         | no se esperaba                | 11       | )            |
      | título ~ café@casa                   | no se esperaba                | 13       | @            |
      | título ~ "café 🌳" y color = rojo    | no conoce el campo            | 20       | color        |
      | título ~ "sin cerrar                 | falta cerrar el texto         | 9        |              |
      | creada > ayer()                      | no conoce la función          | 9        | ayer         |
      | tipo = incidente                     | no conoce la palabra          | 7        | incidente    |
      | prioridad > urgente                  | no conoce la palabra          | 12       | urgente      |
      | grupo = cerrado                      | no conoce la palabra          | 8        | cerrado      |
      | tipo > error                         | el operador no se admite      | 5        | >            |
      | descripción = hola                   | el operador no se admite      | 12       | =            |
      | creada ESTÁ VACÍA                    | el operador no se admite      | 7        | ESTÁ         |
      | texto = hola                         | el operador no se admite      | 6        | =            |
      | orden = a                            | el operador no se admite      | 6        | =            |
      | ORDER BY etiqueta                    | el operador no se admite      | 9        | etiqueta     |
      | puntos > muchos                      | el valor no es válido         | 9        | muchos       |
      | puntos = -3                          | el valor no es válido         | 9        | -3           |
      | puntos = 4294967296                  | el valor no es válido         | 9        | 4294967296   |
      | vence < 2026-02-30                   | el valor no es válido         | 8        | 2026-02-30   |
      | vence < mañana                       | el valor no es válido         | 8        | mañana       |
      | vence < hoy() - 7                    | el valor no es válido         | 16       | 7            |
      | título = yo()                        | el valor no es válido         | 9        | yo           |
      | ORDER BY clave, clave                | es demasiado compleja         | 16       | clave        |

  Esquema del escenario: Los límites de una búsqueda
    Cuando se lee una búsqueda con <cantidad> <qué>
    Entonces <resultado>

    Ejemplos:
      | cantidad | qué                        | resultado                                 |
      | 2000     | caracteres                 | la búsqueda se acepta                     |
      | 2001     | caracteres                 | se rechaza porque es demasiado larga      |
      | 100      | comparaciones              | la búsqueda se acepta                     |
      | 101      | comparaciones              | se rechaza porque es demasiado compleja   |
      | 100      | valores en las listas      | la búsqueda se acepta                     |
      | 101      | valores en las listas      | se rechaza porque es demasiado compleja   |
      | 20       | paréntesis anidados        | la búsqueda se acepta                     |
      | 21       | paréntesis anidados        | se rechaza porque es demasiado compleja   |
      | 5        | criterios de orden         | la búsqueda se acepta                     |
      | 6        | criterios de orden         | se rechaza porque es demasiado compleja   |

  Escenario: Una búsqueda que no cabe al escribirla entera se rechaza
    Cuando se lee una búsqueda corta cuya forma canónica pasa de 2000 caracteres
    Entonces se rechaza porque es demasiado larga
