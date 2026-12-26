# language: es
@E8-5
Característica: Importar tareas desde CSV
  Como miembro que puede escribir en el proyecto
  quiero crear tareas desde un archivo CSV, propio o de Jira, para traer el
  trabajo que está en otra parte.

  Importar pide `ImportData`; crear los estados que faltan, además,
  `ConfigureProject`. Primero se puede mirar qué pasaría, sin guardar nada.
  Cada fila se crea por los casos de uso de las tareas, así que cumple todas
  sus reglas: las que no, no se crean y se dicen.

  Antecedentes:
    Dado que "marta" puede importar y crear estados
    Y que "luis" puede importar
    Y que "sara" solo lee y puede exportar
    Y que el destino tiene los estados "Por hacer, En curso, Hecho"
    Y que el destino puede asignar a "marta, luis, José Núñez"
    Y que el destino tiene los sprints sin cerrar "Sprint 1, Sprint 2"
    Y que el destino tiene las versiones sin publicar "1.0"
    Y que el destino ya tiene la épica "PC-1"

  Escenario: Se importa un archivo de Jira en inglés
    Cuando "marta" importa el archivo
      """
      Summary,Issue Type,Issue key,Issue id,Status,Status Category,Priority,Assignee,Description,Labels,Labels,Custom field (Story Points),Sprint,Sprint,Fix Version/s,Due Date,Custom field (Start date),Parent,Reporter
      Login,Story,JI-1,10001,In progress,In Progress,Highest,MARTA,"First line
      Second, line",security,ux,3.0,Sprint 0,Sprint 1,1.0,24/Dec/26 3:04 PM,01/Dec/26 12:00 AM,,carol
      Check email,Sub-task,JI-2,10002,En curso,,Lowest,jose nunez,,,,,,,,24/Dec/2026,,JI-1,
      """
    Entonces se crean 2 tareas y ninguna fila falla
    # El destino no tiene "In progress": la tarea empieza en el primero.
    Y la tarea creada "Login" tiene
      | campo       | valor                     |
      | tipo        | historia                  |
      | estado      | Por hacer                 |
      | prioridad   | más_alta                  |
      | asignado    | marta                     |
      | etiquetas   | security, ux              |
      | puntos      | 3                         |
      | sprint      | Sprint 1                  |
      | versión     | 1.0                       |
      | vencimiento | 2026-12-24                |
      | inicio      | 2026-12-01                |
      | padre       | -                         |
    Y la descripción de la tarea creada "Login" es
      """
      First line
      Second, line
      """
    Y la tarea creada "Check email" tiene
      | campo     | valor      |
      | tipo      | subtarea   |
      | estado    | En curso   |
      | prioridad | más_baja   |
      | asignado  | José Núñez |
      | padre     | Login      |

  Escenario: Se importa un archivo de Jira en español
    Cuando "marta" importa el archivo
      """
      Resumen,Tipo de incidencia,Clave de incidencia,ID de la incidencia,Estado,Categoría de estado,Prioridad,Persona asignada,Descripción,Etiquetas,Etiquetas,Sprint,Sprint,Versiones corregidas,Fecha de vencimiento
      Acceso,Épica,ES-1,1,Listo,Listo,Media,luis,,,,,,,24/dic/26 3:04 PM
      Recuperar clave,Historia de usuario,ES-2,2,Por hacer,Por hacer,Alta,,"Una línea
      y otra",correo,web,Sprint 2,,1.0,
      Falla,Error,ES-3,3,Por hacer,,La más alta,,,,,,,,
      """
    Entonces se crean 3 tareas y ninguna fila falla
    Y la tarea creada "Acceso" tiene
      | campo       | valor      |
      | tipo        | épica      |
      | estado      | Por hacer  |
      | prioridad   | media      |
      | asignado    | luis       |
      | vencimiento | 2026-12-24 |
    Y la tarea creada "Recuperar clave" tiene
      | campo     | valor       |
      | tipo      | historia    |
      | prioridad | alta        |
      | etiquetas | correo, web |
      | sprint    | Sprint 2    |
      | versión   | 1.0         |
    Y la tarea creada "Falla" tiene
      | campo     | valor    |
      | tipo      | error    |
      | prioridad | más_alta |

  Escenario: El separador puede ser punto y coma
    Cuando "marta" importa el archivo
      """
      Título;Tipo;Etiquetas
      "Uno; y medio";tarea;"a, b"
      """
    Entonces se crean 1 tareas y ninguna fila falla
    Y la tarea creada "Uno; y medio" tiene
      | campo     | valor |
      | tipo      | tarea |
      | etiquetas | a, b  |

  Escenario: Mirar no guarda nada
    Cuando "marta" mira el archivo
      """
      Summary,Status,Assignee,Reporter,Watchers
      Uno,Revisión,pedro,marta,x
      Dos,revision,PEDRO,marta,y
      Tres,En Curso,Ana,marta,z
      """
    Entonces se podrían crear 3 de 3 filas
    Y los estados que faltan son "Revisión"
    Y se pueden crear los estados
    Y las personas desconocidas son "pedro, Ana"
    Y las columnas ignoradas son "Reporter, Watchers"
    Y no se crea nada

  # Los sprints cerrados y las versiones publicadas no se tocan: el archivo
  # los nombra y la tarea queda sin ellos, pero nunca en silencio.
  Escenario: Mirar dice los sprints y las versiones que no se pondrán
    Cuando "marta" mira el archivo
      """
      Summary,Issue Type,Sprint,Sprint,Fix Version/s
      Uno,Story,Sprint 0,,0.9
      Dos,Story,SPRINT 0,Sprint 5,0.9
      Tres,Story,Sprint 0,Sprint 2,1.0
      Cuatro,Epic,Sprint 1,,
      Cinco,Sub-task,Sprint 7,,1.0
      ,Story,Sprint 9,,9.9
      """
    Entonces los sprints desconocidos son "Sprint 0, Sprint 5, Sprint 1"
    Y las versiones desconocidas son "0.9"

  Escenario: Lo que no llega a crearse no se cuenta como desconocido
    Cuando "marta" mira el archivo
      """
      Summary,Issue Type,Sprint,Fix Version/s
      Suelta,Sub-task,Sprint 8,8.0
      """
    Entonces los sprints desconocidos son ""
    Y las versiones desconocidas son ""

  Escenario: Una subtarea no tiene versión, aunque esté sin publicar
    Cuando "marta" mira el archivo
      """
      Summary,Issue Type,Issue key,Parent,Fix Version/s
      Madre,Story,A-1,,1.0
      Hija,Sub-task,A-2,A-1,1.0
      """
    Entonces las versiones desconocidas son "1.0"

  Escenario: Un estado que falta, sin crearlo, deja la tarea en el primero
    Cuando "marta" importa el archivo
      """
      Summary,Status,Assignee
      Uno,Revisión,pedro
      Dos,en curso,luis
      """
    Entonces se crean 2 tareas y ninguna fila falla
    Y no se crea ningún estado
    Y la tarea creada "Uno" tiene
      | campo    | valor     |
      | estado   | Por hacer |
      | asignado | -         |
    Y la tarea creada "Dos" tiene
      | campo    | valor    |
      | estado   | En curso |
      | asignado | luis     |

  Escenario: Los estados que faltan se crean en su grupo
    Cuando "marta" importa el archivo creando los estados que faltan
      """
      Summary,Status,Status Category
      Uno,En revisión,In Progress
      Dos,EN REVISION,
      Tres,Cerrado,
      Cuatro,Pendiente,
      Cinco,Archivo,Done
      Seis,Probando,
      """
    Entonces se crean 6 tareas y ninguna fila falla
    Y se crean estos estados
      | estado      | grupo    |
      | En revisión | en_curso |
      | Cerrado     | hecho    |
      | Pendiente   | todo     |
      | Archivo     | hecho    |
      | Probando    | en_curso |
    Y la tarea creada "Dos" tiene
      | campo  | valor       |
      | estado | En revisión |

  Escenario: Crear estados sin permiso no crea nada
    Cuando "luis" importa el archivo creando los estados que faltan
      """
      Summary,Status
      Uno,Revisión
      """
    Entonces se rechaza la importación porque no tiene permiso
    Y no se crea nada

  Escenario: Sin estados que faltan, no hace falta permiso para crearlos
    Cuando "luis" importa el archivo creando los estados que faltan
      """
      Summary,Status
      Uno,Hecho
      """
    Entonces se crean 1 tareas y ninguna fila falla

  Escenario: Mirar dice si se pueden crear los estados
    Cuando "luis" mira el archivo
      """
      Summary,Status
      Uno,Revisión
      """
    Entonces los estados que faltan son "Revisión"
    Y no se pueden crear los estados

  Escenario: Los padres se crean antes que sus hijas, aunque vengan después
    Cuando "marta" importa el archivo
      """
      Summary,Issue Type,Issue id,Parent id
      Hija,Sub-task,3,2
      Madre,Story,2,1
      Abuela,Epic,1,
      """
    Entonces se crean 3 tareas y ninguna fila falla
    Y la tarea creada "Hija" tiene
      | campo | valor |
      | padre | Madre |
    Y la tarea creada "Madre" tiene
      | campo | valor  |
      | padre | Abuela |

  Escenario: Un padre que no está en el archivo se busca en el proyecto
    Cuando "marta" importa el archivo
      """
      Title,Type,Parent
      Una,Story,pc-1
      """
    Entonces se crean 1 tareas y ninguna fila falla
    Y la tarea creada "Una" tiene
      | campo | valor |
      | padre | PC-1  |

  Escenario: Las filas que no se pueden crear se dicen, y sus hijas tampoco
    Cuando "marta" importa el archivo
      """
      Summary,Issue Type,Issue key,Parent,Story Points,Due date
      ,Story,A-1,,,
      Hija de la anterior,Sub-task,A-2,A-1,,
      Sin padre que exista,Story,A-3,NO-9,,
      Ciclo uno,Story,A-4,A-5,,
      Ciclo dos,Story,A-5,A-4,,
      Puntos raros,Story,A-6,,2.5,
      Fecha rara,Story,A-7,,,mañana
      Epica con puntos,Epic,A-8,,3,
      Subtarea sola,Sub-task,A-9,,,
      Tarea buena,Task,A-10,,,
      Nieta,Sub-task,A-11,A-2,,
      """
    Entonces se crean 1 tareas
    Y las filas con problemas son
      | fila | problema           |
      | 2    | sin título         |
      | 3    | falló su padre     |
      | 4    | padre no existe    |
      | 5    | ciclo              |
      | 6    | ciclo              |
      | 7    | puntos inválidos   |
      | 8    | fecha inválida     |
      | 9    | sin puntos         |
      | 10   | falta el padre     |
      | 12   | falló su padre     |

  Escenario: Mirar avisa de lo mismo que importar
    Cuando "marta" mira el archivo
      """
      Summary,Issue Type,Issue key,Parent
      Historia,Story,A-1,
      Mal colgada,Story,A-2,A-1
      Su hija,Sub-task,A-3,A-2
      """
    Entonces se podrían crear 1 de 3 filas
    Y las filas con problemas son
      | fila | problema          |
      | 3    | padre no admitido |
      | 4    | falló su padre    |

  Escenario: Una tarea creada a medias se dice
    Dado que las tareas rechazan después de crear "Uno" porque cambió mientras tanto
    Cuando "marta" importa el archivo
      """
      Summary,Issue Type,Issue key,Parent
      Uno,Story,A-1,
      Dos,Sub-task,A-2,A-1
      """
    Entonces se crean 2 tareas
    Y las filas con problemas son
      | fila | problema          |
      | 2    | creada: cambió    |

  Escenario: Una fila rechazada al crear arrastra a sus hijas
    Dado que las tareas rechazan crear "Uno" porque cambió mientras tanto
    Cuando "marta" importa el archivo
      """
      Summary,Issue Type,Issue key,Parent
      Uno,Story,A-1,
      Dos,Sub-task,A-2,A-1
      """
    Entonces se crean 0 tareas
    Y las filas con problemas son
      | fila | problema       |
      | 2    | cambió         |
      | 3    | falló su padre |

  Escenario: Un fallo del almacenamiento detiene la importación
    Dado que el almacenamiento falla al crear "Dos"
    Cuando "marta" importa el archivo
      """
      Summary
      Uno
      Dos
      Tres
      """
    Entonces la importación falla por el almacenamiento
    Y se han creado solo "Uno"

  # Más larga se guardaría, pero después no se podría editar.
  Esquema del escenario: La descripción de una fila tiene un máximo
    Cuando "marta" mira un archivo con una descripción de <tamaño> bytes
    Entonces se podrían crear <listas> de 1 filas

    Ejemplos:
      | tamaño | listas |
      | 49152  | 1      |
      | 49153  | 0      |

  # Solo nuestros archivos llevan marcas por dentro de una celda.
  Escenario: Un archivo de otra parte conserva sus comillas simples
    Cuando "marta" importa el archivo
      """
      Summary,Description
      Uno,"usar ['a','-','b']"
      """
    Entonces se crean 1 tareas y ninguna fila falla
    Y la descripción de la tarea creada "Uno" es
      """
      usar ['a','-','b']
      """

  Escenario: El número de fila es el de la hoja de cálculo
    Cuando "marta" mira el archivo
      """
      Summary,Description
      Uno,"dos
      líneas"

      ,sin título
      """
    Entonces las filas con problemas son
      | fila | problema   |
      | 4    | sin título |

  Esquema del escenario: Hasta 500 filas
    Cuando "marta" mira un archivo de <filas> filas
    Entonces <resultado>

    Ejemplos:
      | filas | resultado                                              |
      | 500   | se podrían crear 500 de 500 filas                      |
      | 501   | se rechaza el archivo porque tiene demasiadas filas     |

  Esquema del escenario: Un archivo que no se puede leer no crea nada
    Cuando "marta" importa un archivo <archivo>
    Entonces se rechaza el archivo porque <motivo>
    Y no se crea nada

    Ejemplos:
      | archivo                       | motivo                 |
      | vacío                         | está vacío             |
      | que no es UTF-8               | no se puede leer       |
      | con comillas sin cerrar       | no se puede leer       |
      | sin columna de título         | no tiene título        |
      | de más de 5 MiB               | es demasiado grande    |

  Escenario: Quien solo lee no importa
    Cuando "sara" importa el archivo
      """
      Summary
      Uno
      """
    Entonces se rechaza la importación porque no tiene permiso
    Y no se crea nada

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "eva" mira el archivo
      """
      Summary
      Uno
      """
    Entonces se rechaza la importación porque el proyecto no se encuentra
