# language: es
@E8-5
Característica: Exportar e importar tareas en CSV
  Como miembro del proyecto
  quiero sacar las tareas de la lista a una hoja de cálculo y traer tareas de
  un archivo.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | lucia.m | owner   |
      | pedro.r | miembro |
      | sofia.g | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
      | pedro.r | miembro              |
      | sofia.g | solo lectura         |
    Y que en "Taller Norte" existe el proyecto "TI" · "Tienda interna" con estos miembros:
      | usuario | papel en el proyecto |
      | pedro.r | miembro              |
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | En curso  | en curso  |
      | Hecho     | hecho     |
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título           | columna   | padre |
      | PC-1  | tarea | Pantalla de pago | Por hacer |       |
      | PC-2  | error | Cobro duplicado  | Por hacer |       |
      | PC-3  | tarea | Recibo por email | Hecho     |       |

  # ---------- exportar ----------

  Escenario: Quien solo lee puede exportar, pero no importar
    Dado que "sofia.g" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Entonces la lista ofrece exportar
    Y la lista no ofrece importar
    Cuando pulsa «Importar»
    Entonces no hay ningún diálogo de importar
    Cuando pulsa «Exportar»
    Y confirma la exportación
    Entonces se descarga el archivo "PC.csv"

  Escenario: Quien escribe puede importar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Entonces la lista ofrece exportar
    Y la lista ofrece importar

  Escenario: El diálogo dice cuántas tareas saca y en español separa con punto y coma
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor responde a la consulta "tipo = tarea" con "PC-1, PC-3" y la escribe "tipo = tarea"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que escribe la consulta "tipo = tarea"
    Cuando pulsa «Buscar»
    Y pulsa «Exportar»
    Entonces el diálogo de exportar es de 2 tareas
    Y el separador elegido es "punto y coma"

  Escenario: En inglés separa con coma
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando elige el idioma inglés
    Y pulsa «Exportar»
    Entonces el separador elegido es "coma"
    Cuando confirma la exportación
    Entonces se pidió exportar "" con separador "coma" en inglés

  Escenario: Se exporta la consulta en pantalla, no el texto que se escribe
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor responde a la consulta "tipo = tarea" con "PC-1, PC-3" y la escribe "tipo = tarea"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que escribe la consulta "tipo = tarea"
    Cuando pulsa «Buscar»
    Y escribe la consulta "a medias de escribir"
    Y pulsa «Exportar»
    Y confirma la exportación
    Entonces se pidió exportar "tipo = tarea" con separador "punto y coma" en español
    Y se descarga el archivo "PC.csv"
    Y no hay ningún diálogo de exportar

  Escenario: El separador elegido se queda mientras la página esté abierta
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Exportar»
    Y elige el separador "coma"
    Y cierra el diálogo de exportar
    Y pulsa la pestaña «Tablero»
    Y vuelve atrás a la lista
    Y pulsa «Exportar»
    Entonces el separador elegido es "coma"

  Escenario: Una exportación a la vez
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que el servidor tarda en responder la exportación
    Cuando pulsa «Exportar»
    Y confirma la exportación
    Y confirma la exportación
    Y cierra el diálogo de exportar
    Entonces la exportación está de camino
    Cuando llegan las respuestas
    Entonces se pidió una sola exportación
    Y se descarga el archivo "PC.csv"

  Esquema del escenario: Un fallo al exportar se dice en el diálogo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que el servidor rechaza la siguiente exportación con "<código>"
    Cuando pulsa «Exportar»
    Y confirma la exportación
    Entonces el diálogo de exportar dice "<aviso>"
    Y no se descargó ningún archivo
    Cuando confirma la exportación
    Entonces se descarga el archivo "PC.csv"

    Ejemplos:
      | código              | aviso                |
      | too_many_requests   | va muy rápido        |
      | query_unknown_value | la consulta está mal |
      | internal            | el sistema falló     |

  Escenario: Sin respuesta al exportar se dice
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que la respuesta de la exportación se pierde
    Cuando pulsa «Exportar»
    Y confirma la exportación
    Entonces el diálogo de exportar dice "sin respuesta"
    Y no se descargó ningún archivo

  Escenario: Al salir de la pestaña no se descarga lo que llegue
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que la respuesta de la exportación llega tarde
    Cuando pulsa «Exportar»
    Y confirma la exportación
    Y pulsa la pestaña «Tablero»
    Y llegan las respuestas
    Entonces no se descargó ningún archivo
    Cuando vuelve atrás a la lista
    Entonces no hay ningún diálogo de exportar

  Escenario: La sesión vence al exportar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Exportar»
    Y su sesión vence mientras usa la interfaz
    Y confirma la exportación
    Entonces ve la pantalla de inicio de sesión
    Y no se descargó ningún archivo

  # ---------- importar: elegir y mirar ----------

  Escenario: Un archivo de más de 5 MB no se envía
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Importar»
    Y elige para importar un archivo de 5242881 bytes
    Entonces el diálogo de importar dice "es demasiado grande"
    Y la importación está en el paso "elegir"
    Y el archivo se miró 0 veces
    Cuando el navegador no pudo leer el archivo elegido
    Entonces el diálogo de importar dice "no se pudo leer"

  Escenario: Un archivo de 5 MB justos se mira
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Importar»
    Y elige para importar un archivo de 5242880 bytes
    Entonces el archivo se miró 1 veces sin crear estados

  Escenario: Al elegir el archivo se mira y se dice lo que se hará
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor mira el archivo así:
      | dato               | valor                              |
      | filas              | 5                                  |
      | listas             | 3                                  |
      | estados que faltan | Revisión                           |
      | se pueden crear    | no                                 |
      | personas           | ana, bruno                         |
      | sprints            | Sprint 0                           |
      | versiones          | 0.9                                |
      | columnas ignoradas | Watchers, Votes                    |
      | problemas          | 4:issue_title_missing, 6:algo_raro |
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Entonces la importación está en el paso "revisar"
    Y la vista previa dice que se crearán 3 de 5 filas
    Y la vista previa ignora las columnas "Watchers, Votes"
    Y la vista previa dice que no encuentra a las personas "ana, bruno"
    Y la vista previa dice que no encuentra los sprints "Sprint 0"
    Y la vista previa dice que no encuentra las versiones "0.9"
    Y la vista previa dice que faltan los estados "Revisión"
    Y no se ofrece crear los estados que faltan
    Y las filas con problemas son:
      | fila | motivo          |
      | 4    | falta el título |
      | 6    | motivo general  |
    Y el archivo se miró 1 veces sin crear estados
    Y no se importó nada

  Esquema del escenario: Cada motivo de una fila tiene sus palabras
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor mira el archivo así:
      | dato      | valor      |
      | filas     | 1          |
      | listas    | 0          |
      | problemas | 2:<código> |
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Entonces las filas con problemas son:
      | fila | motivo   |
      | 2    | <motivo> |

    Ejemplos:
      | código                     | motivo                      |
      | issue_title_missing        | falta el título             |
      | issue_title_too_long       | título demasiado largo      |
      | issue_description_too_long | descripción demasiado larga |
      | invalid_character          | carácter no admitido        |
      | invalid_points             | puntos que no son un número |
      | epic_with_points           | una épica no lleva puntos   |
      | invalid_date               | fecha que no se entiende    |
      | start_after_due            | inicio posterior            |
      | invalid_labels             | etiquetas no admitidas      |
      | subtask_without_parent     | subtarea sin padre          |
      | parent_not_found           | padre no encontrado         |
      | parent_not_allowed         | padre no admitido           |
      | parent_cycle               | padres en círculo           |
      | parent_failed              | no se creó su padre         |
      | invalid_status             | estado no admitido          |
      | assignee_not_allowed       | no puede asignarse          |
      | not_allowed                | ya no puede escribir        |
      | changed_meanwhile          | cambió mientras tanto       |
      | refused                    | motivo general              |

  Escenario: Crear los estados que faltan se ofrece a quien puede, y se mira otra vez
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor mira el archivo así:
      | dato               | valor    |
      | filas              | 3        |
      | listas             | 3        |
      | estados que faltan | Revisión |
      | se pueden crear    | sí       |
    Y que el servidor, creando estados, mira el archivo así:
      | dato               | valor            |
      | filas              | 3                |
      | listas             | 2                |
      | estados que faltan | Revisión         |
      | se pueden crear    | sí               |
      | problemas          | 3:invalid_status |
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Entonces se ofrece crear los estados que faltan, sin marcar
    Y la vista previa dice que se crearán 3 de 3 filas
    Cuando pulsa la casilla «Crear los estados que faltan»
    Entonces el archivo se miró 2 veces y la última creando estados
    Y la vista previa dice que se crearán 2 de 3 filas
    Y se ofrece crear los estados que faltan, marcado
    Cuando pulsa la casilla «Crear los estados que faltan»
    Entonces el archivo se miró 3 veces y la última sin crear estados
    Y la vista previa dice que se crearán 3 de 3 filas

  Escenario: Si las respuestas se cruzan solo cuenta la última pedida
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor mira el archivo así:
      | dato               | valor    |
      | filas              | 3        |
      | listas             | 3        |
      | estados que faltan | Revisión |
      | se pueden crear    | sí       |
    Y que el servidor, creando estados, mira el archivo así:
      | dato               | valor    |
      | filas              | 3        |
      | listas             | 2        |
      | estados que faltan | Revisión |
      | se pueden crear    | sí       |
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Y que el servidor tarda en responder las miradas del archivo
    Cuando pulsa la casilla «Crear los estados que faltan»
    Y pulsa la casilla «Crear los estados que faltan»
    Y pulsa la casilla «Crear los estados que faltan»
    Entonces la importación no se puede confirmar
    Cuando las respuestas llegan en orden contrario
    Entonces la vista previa dice que se crearán 2 de 3 filas
    Y la importación se puede confirmar

  Escenario: Mientras se vuelve a mirar no se puede confirmar
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor mira el archivo así:
      | dato               | valor    |
      | filas              | 3        |
      | listas             | 3        |
      | estados que faltan | Revisión |
      | se pueden crear    | sí       |
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Y que el servidor tarda en responder las miradas del archivo
    Cuando pulsa la casilla «Crear los estados que faltan»
    Entonces la importación no se puede confirmar
    Cuando confirma la importación
    Entonces no se importó nada

  Escenario: Si no queda ninguna fila, el botón no hace nada
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor mira el archivo así:
      | dato      | valor                 |
      | filas     | 1                     |
      | listas    | 0                     |
      | problemas | 2:issue_title_missing |
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Entonces la importación no se puede confirmar
    Cuando confirma la importación
    Entonces no se importó nada

  Esquema del escenario: Un archivo que no se puede mirar se dice en el diálogo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que el servidor rechaza la siguiente mirada del archivo con "<código>"
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Entonces el diálogo de importar dice "<aviso>"
    Y la importación no se puede confirmar

    Ejemplos:
      | código              | aviso                      |
      | csv_empty           | está vacío                 |
      | csv_unreadable      | no es un CSV               |
      | csv_no_title_column | no tiene columna de título |
      | csv_too_many_rows   | tiene demasiadas filas     |
      | payload_too_large   | es demasiado grande        |
      | too_many_requests   | va muy rápido              |

  Escenario: Sin respuesta al mirar se puede volver a mirar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que la respuesta de la mirada del archivo se pierde
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Entonces el diálogo de importar dice "sin respuesta"
    Cuando vuelve a mirar el archivo
    Entonces la importación está en el paso "revisar"
    Y la importación se puede confirmar
    Y el archivo se miró 2 veces sin crear estados

  Escenario: Elegir otro archivo vuelve al principio y sirve el mismo otra vez
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor mira el archivo así:
      | dato               | valor    |
      | filas              | 3        |
      | listas             | 3        |
      | estados que faltan | Revisión |
      | se pueden crear    | sí       |
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Y pulsa la casilla «Crear los estados que faltan»
    Y elige otro archivo
    Entonces la importación está en el paso "elegir"
    Cuando elige el archivo "tareas.csv"
    Entonces la importación está en el paso "revisar"
    Y se ofrece crear los estados que faltan, sin marcar
    Y el archivo se miró 3 veces y la última sin crear estados

  # ---------- importar: crear ----------

  Escenario: Crear las tareas vuelve a leer las tareas y busca una vez
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor creará 2 tareas al importar
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Y confirma la importación
    Entonces la importación está en el paso "resultado"
    Y el resultado dice que creó 2 tareas
    Y se importó 1 veces sin crear estados
    Y las tareas se han pedido 2 veces
    Y la consulta vacía se ha buscado 2 veces
    Y el tablero se ha pedido 1 vez
    Y la lista muestra las tareas "PC-1, PC-2, PC-3, PC-4, PC-5"

  Escenario: Si se crean estados, se vuelve a leer el flujo
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor mira el archivo así:
      | dato               | valor    |
      | filas              | 1        |
      | listas             | 1        |
      | estados que faltan | Revisión |
      | se pueden crear    | sí       |
    Y que el servidor creará 1 tareas al importar
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Y pulsa la casilla «Crear los estados que faltan»
    Y confirma la importación
    Entonces se importó 1 veces creando estados
    Y el tablero se ha pedido 2 veces
    Y la consulta vacía se ha buscado 2 veces
    Y el flujo tiene la columna "Revisión"

  Escenario: Las filas no creadas y las creadas en parte se dicen con su motivo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor creará 1 tareas al importar
    Y que al importar fallarán las filas "4:issue_title_missing, 5:assignee_not_allowed:creada, 6:algo_nuevo"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Y confirma la importación
    Entonces el resultado dice que creó 1 tareas
    Y las filas no creadas son:
      | fila | motivo          |
      | 4    | falta el título |
      | 6    | motivo general  |
    Y las filas creadas en parte son:
      | fila | motivo             |
      | 5    | no puede asignarse |

  Escenario: Mientras va de camino ni se cierra, ni se envía otra vez, ni se cambia de archivo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor creará 1 tareas al importar
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Y que el servidor tarda en responder la importación
    Cuando confirma la importación
    Y confirma la importación
    Y cierra el diálogo de importar
    Y elige otro archivo
    Entonces la importación está de camino
    Y la importación está en el paso "revisar"
    Cuando llegan las respuestas
    Entonces se importó 1 veces sin crear estados
    Y el resultado dice que creó 1 tareas
    Cuando confirma la importación
    Entonces se importó 1 veces sin crear estados

  Esquema del escenario: Sin saber cómo acabó, se dice y no se envía otra vez
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor creará 1 tareas al importar
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Y que <fallo>
    Cuando confirma la importación
    Entonces el resultado dice que puede que se hayan creado algunas
    Y las tareas se han pedido 2 veces
    Cuando confirma la importación
    Entonces se importó 1 veces sin crear estados

    Ejemplos:
      | fallo                                                       |
      | la respuesta de la importación se pierde                    |
      | el servidor rechaza la siguiente importación con "internal" |

  Escenario: Ir demasiado rápido se dice y el archivo se queda para reintentar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor creará 1 tareas al importar
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Y que el servidor rechaza la siguiente importación con "too_many_requests"
    Cuando confirma la importación
    Entonces el diálogo de importar dice "va muy rápido"
    Y la importación está en el paso "revisar"
    Y la importación se puede confirmar
    Cuando confirma la importación
    Entonces el resultado dice que creó 1 tareas

  Escenario: La respuesta que llega con la pestaña dejada no se pierde
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor creará 1 tareas al importar
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Y que la respuesta de la importación llega tarde
    Cuando confirma la importación
    Y pulsa la pestaña «Tablero»
    Y llegan las respuestas
    Entonces las tareas se han pedido 2 veces
    Cuando vuelve atrás a la lista
    Entonces el resultado dice que creó 1 tareas
    Y la lista muestra las tareas "PC-1, PC-2, PC-3, PC-4"

  Escenario: Al dejar la pestaña sin nada de camino se olvida el archivo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Cuando pulsa la pestaña «Tablero»
    Y vuelve atrás a la lista
    Entonces no hay ningún diálogo de importar

  Escenario: La respuesta que llega en otro proyecto no se muestra allí
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor creará 1 tareas al importar
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Y que la respuesta de la importación llega tarde
    Cuando confirma la importación
    Y abre la pestaña «Lista» del proyecto "TI"
    Y llegan las respuestas
    Entonces no hay ningún diálogo de importar
    Cuando abre la pestaña «Lista» del proyecto "PC"
    Entonces no hay ningún diálogo de importar
    Y la lista muestra las tareas "PC-1, PC-2, PC-3, PC-4"

  Escenario: Volver al mismo proyecto antes de la respuesta vuelve a leer las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor creará 1 tareas al importar
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Y que la respuesta de la importación llega tarde
    Cuando confirma la importación
    Y abre la pestaña «Lista» del proyecto "TI"
    Y abre la pestaña «Lista» del proyecto "PC"
    Y llegan las respuestas
    Entonces no hay ningún diálogo de importar
    Y las tareas se han pedido 4 veces

  Escenario: La sesión vence al importar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Cuando su sesión vence mientras usa la interfaz
    Y confirma la importación
    Entonces ve la pantalla de inicio de sesión

  Escenario: Si el papel ya no deja importar, se vuelve a leer el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que elige el archivo "tareas.csv"
    Y que el servidor rechaza la siguiente importación con "not_allowed"
    Cuando confirma la importación
    Entonces el proyecto se ha pedido 2 veces

  Escenario: El proyecto que ya no existe
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que el servidor rechaza la siguiente mirada del archivo con "project_not_found"
    Cuando pulsa «Importar»
    Y elige el archivo "tareas.csv"
    Entonces ve que el proyecto no está

  Escenario: Cerrar el diálogo olvida el archivo y lo que llegue después
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que pulsa «Importar»
    Y que el servidor tarda en responder las miradas del archivo
    Y que elige el archivo "tareas.csv"
    Cuando cierra el diálogo de importar
    Y llegan las respuestas
    Entonces no hay ningún diálogo de importar
    Cuando pulsa «Importar»
    Entonces la importación está en el paso "elegir"
