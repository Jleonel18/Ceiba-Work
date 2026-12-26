# language: es
@E8-4
Característica: Cambiar y eliminar varias tareas a la vez
  Como miembro del proyecto
  quiero seleccionar tareas de la lista para cambiarlas o eliminarlas juntas.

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

  Escenario: Quien solo lee no selecciona
    Dado que "sofia.g" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Entonces la lista no ofrece seleccionar
    Cuando selecciona la tarea "PC-1"
    Y marca la casilla de la cabecera
    Entonces no hay ninguna tarea seleccionada

  Escenario: Seleccionar filas, todas las dibujadas y quitar la selección
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando selecciona la tarea "PC-1"
    Y selecciona la tarea "PC-3"
    Entonces las tareas seleccionadas son "PC-1, PC-3"
    Y la casilla de la cabecera está a medias
    Cuando marca la casilla de la cabecera
    Entonces las tareas seleccionadas son "PC-1, PC-2, PC-3"
    Y la casilla de la cabecera está marcada
    Cuando marca la casilla de la cabecera
    Entonces no hay ninguna tarea seleccionada
    Y la casilla de la cabecera está sin marcar
    Cuando selecciona la tarea "PC-2"
    Y pulsa «Quitar selección»
    Entonces no hay ninguna tarea seleccionada

  Escenario: Se seleccionan también las que aún no se dibujan
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el proyecto "PC" tiene 147 tareas más
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando marca la casilla de la cabecera
    Entonces hay 100 tareas seleccionadas
    Cuando pulsa «Mostrar más»
    Entonces hay 100 tareas seleccionadas
    Y la casilla de la cabecera está a medias
    Cuando pulsa «Seleccionar las de la consulta»
    Entonces hay 150 tareas seleccionadas

  Escenario: No se seleccionan más de 200
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el proyecto "PC" tiene 247 tareas más
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa «Seleccionar las de la consulta»
    Entonces hay 200 tareas seleccionadas
    Y la lista dice que no se pueden seleccionar más
    Cuando pulsa «Mostrar más»
    Y pulsa «Mostrar más»
    Y selecciona la tarea "PC-250"
    Entonces hay 200 tareas seleccionadas
    Y la lista dice que no se pueden seleccionar más
    Cuando selecciona la tarea "PC-1"
    Entonces hay 199 tareas seleccionadas
    Y la lista no dice que no se pueden seleccionar más

  Escenario: Una consulta nueva vacía la selección
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor responde a la consulta "tipo = tarea" con "PC-1, PC-3" y la escribe "tipo = tarea"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando selecciona la tarea "PC-1"
    Y pulsa «Buscar»
    Entonces las tareas seleccionadas son "PC-1"
    Cuando escribe la consulta "tipo = tarea"
    Y pulsa «Buscar»
    Entonces no hay ninguna tarea seleccionada

  Escenario: Al volver a buscar sola quedan las que aún salen
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que selecciona la tarea "PC-2"
    Y que el servidor responde a la consulta "" con "PC-1, PC-3" y la escribe ""
    Cuando abre la tarea "PC-1" desde la lista
    Y cambia el título de la tarea abierta a "Pago"
    Entonces las tareas seleccionadas son "PC-1"

  Escenario: Al salir de la pestaña se vacía la selección
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Cuando pulsa la pestaña «Tablero»
    Y vuelve atrás a la lista
    Entonces no hay ninguna tarea seleccionada

  Escenario: El botón dice cuántas cambia y espera a que se elija algo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que selecciona la tarea "PC-2"
    Cuando pulsa «Cambiar» en la selección
    Entonces el diálogo del cambio es de 2 tareas
    Y el cambio no se puede enviar
    Cuando escribe las etiquetas a añadir " , "
    Entonces el cambio no se puede enviar
    Cuando envía el cambio
    Entonces no se pidió ningún cambio en bloque
    Cuando elige la prioridad "alta" para todas
    Entonces el cambio se puede enviar

  Escenario: Cambiar varias a la vez, y la consulta se vuelve a buscar una vez
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el proyecto "PC" tiene un sprint planificado llamado "Sprint 1"
    Y que el proyecto "PC" tiene la versión "1.0"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que selecciona la tarea "PC-2"
    Cuando pulsa «Cambiar» en la selección
    Y elige el estado "En curso" para todas
    Y asigna todas a "lucia.m"
    Y elige la prioridad "alta" para todas
    Y planifica todas en el sprint "Sprint 1"
    Y pone todas en la versión "1.0"
    Y escribe las etiquetas a añadir "web, pago"
    Y escribe las etiquetas a quitar "viejo"
    Y envía el cambio
    Entonces se pidió un cambio en bloque de "PC-1, PC-2" con:
      | campo      | valor    |
      | estado     | En curso |
      | asignado   | lucia.m  |
      | prioridad  | alta     |
      | sprint     | Sprint 1 |
      | versión    | 1.0      |
      | añadir     | web,pago |
      | quitar     | viejo    |
    Y la lista dice que cambió 2 tareas
    Y no hay ningún diálogo de cambios en bloque
    Y no hay ninguna tarea seleccionada
    Y la consulta vacía se ha buscado 2 veces
    Y las tareas se han pedido 1 veces
    Y la tarea "PC-2" está en la columna "En curso" en la lista

  Escenario: Vaciar campos es distinto de no cambiarlos
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Cuando pulsa «Cambiar» en la selección
    Y deja todas sin asignar
    Y deja todas sin prioridad
    Y pasa todas al backlog
    Y deja todas sin versión
    Y envía el cambio
    Entonces se pidió un cambio en bloque de "PC-1" con:
      | campo     | valor |
      | asignado  | vacío |
      | prioridad | vacío |
      | sprint    | vacío |
      | versión   | vacío |

  Escenario: Solo se ofrece a quien puede escribir, sprints abiertos y versiones sin publicar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el proyecto "PC" tiene un sprint planificado llamado "Sprint 1"
    Y que el proyecto "PC" tiene la versión "1.1"
    Y que el proyecto "PC" tiene la versión publicada "1.0"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Entonces se puede asignar a "lucia.m, pedro.r"
    Y se puede planificar en "Sprint 1"
    Y se puede poner la versión "1.1"

  Escenario: Las rechazadas se dicen con su motivo y siguen seleccionadas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que marca la casilla de la cabecera
    Y que el servidor rechazará en bloque la tarea "PC-2" con "assignee_not_allowed"
    Y que el servidor rechazará en bloque la tarea "PC-3" con "algo_nuevo"
    Cuando pulsa «Cambiar» en la selección
    Y asigna todas a "lucia.m"
    Y envía el cambio
    Entonces la lista dice que cambió 1 tareas
    Y las rechazadas son:
      | clave | motivo             |
      | PC-2  | no puede asignarse |
      | PC-3  | general            |
    Y las tareas seleccionadas son "PC-2, PC-3"

  Escenario: Eliminar pide confirmación y quita las eliminadas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo     | título | columna   | padre |
      | PC-4  | subtarea | Parte  | Por hacer | PC-1  |
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que selecciona la tarea "PC-2"
    Cuando pulsa «Eliminar» en la selección
    Entonces se pide confirmar que se eliminan 2 tareas
    Cuando cancela los cambios en bloque
    Entonces las tareas seleccionadas son "PC-1, PC-2"
    Y no se pidió ninguna eliminación en bloque
    Cuando pulsa «Eliminar» en la selección
    Y confirma la eliminación en bloque
    Entonces la lista muestra las tareas "PC-1, PC-3, PC-4"
    Y la lista dice que eliminó 1 tareas
    Y las rechazadas son:
      | clave | motivo      |
      | PC-1  | tiene hijas |
    Y las tareas seleccionadas son "PC-1"
    Y la consulta vacía se ha buscado 2 veces

  Escenario: Mientras va de camino ni se cierra ni se envía otra vez
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que el servidor tarda en responder los cambios en bloque
    Cuando pulsa «Cambiar» en la selección
    Y elige la prioridad "alta" para todas
    Y envía el cambio
    Y envía el cambio
    Y cancela los cambios en bloque
    Entonces el cambio está de camino
    Cuando llegan las respuestas
    Entonces se pidió un solo cambio en bloque
    Y la lista dice que cambió 1 tareas

  Escenario: Demasiadas escrituras seguidas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que el servidor rechaza los siguientes cambios en bloque con "too_many_requests"
    Cuando pulsa «Cambiar» en la selección
    Y elige la prioridad "alta" para todas
    Y envía el cambio
    Entonces el diálogo de cambios en bloque dice que va muy rápido
    Y las tareas seleccionadas son "PC-1"
    Y se pidió un solo cambio en bloque

  Esquema del escenario: Un rechazo de toda la petición se dice en el diálogo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que el servidor rechaza los siguientes cambios en bloque con "<código>"
    Cuando pulsa «Cambiar» en la selección
    Y elige la prioridad "alta" para todas
    Y envía el cambio
    Entonces el diálogo de cambios en bloque dice "<aviso>"

    Ejemplos:
      | código          | aviso          |
      | no_change       | nada elegido   |
      | too_many_issues | demasiadas     |
      | no_issues       | ninguna tarea  |

  Escenario: Si el papel ya no deja, se vuelve a leer el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que el servidor rechaza los siguientes cambios en bloque con "not_allowed"
    Cuando pulsa «Eliminar» en la selección
    Y confirma la eliminación en bloque
    Entonces no hay ningún diálogo de cambios en bloque
    Y el proyecto se ha pedido 2 veces

  Escenario: El proyecto que ya no existe
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que el servidor rechaza los siguientes cambios en bloque con "project_not_found"
    Cuando pulsa «Eliminar» en la selección
    Y confirma la eliminación en bloque
    Entonces ve que el proyecto no está

  Escenario: Sin respuesta no se envía otra vez y se vuelven a leer las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que selecciona la tarea "PC-2"
    Y que la respuesta de los siguientes cambios en bloque se pierde
    Cuando pulsa «Eliminar» en la selección
    Y confirma la eliminación en bloque
    Entonces no hay ningún diálogo de cambios en bloque
    Y la lista dice que no sabe si se hizo
    Y se pidió una sola eliminación en bloque
    Y las tareas se han pedido 2 veces
    Y la lista muestra las tareas "PC-3"
    Y no hay ninguna tarea seleccionada

  Escenario: Un fallo del sistema puede haberlo dejado a medias
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que el servidor rechaza los siguientes cambios en bloque con "internal"
    Cuando pulsa «Cambiar» en la selección
    Y elige la prioridad "alta" para todas
    Y envía el cambio
    Entonces no hay ningún diálogo de cambios en bloque
    Y la lista dice que falló el sistema
    Y las tareas se han pedido 2 veces
    Y se pidió un solo cambio en bloque

  Escenario: Si el sprint ya no admite tareas se vuelven a leer los sprints
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el proyecto "PC" tiene un sprint planificado llamado "Sprint 1"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que el servidor rechazará en bloque la tarea "PC-1" con "sprint_closed"
    Cuando pulsa «Cambiar» en la selección
    Y planifica todas en el sprint "Sprint 1"
    Y envía el cambio
    Entonces las rechazadas son:
      | clave | motivo         |
      | PC-1  | sprint cerrado |
    Y los sprints se han pedido 2 veces

  Escenario: Al abrir otro cambio se olvida la respuesta anterior
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Cuando pulsa «Cambiar» en la selección
    Y elige la prioridad "alta" para todas
    Y envía el cambio
    Entonces la lista dice que cambió 1 tareas
    Cuando selecciona la tarea "PC-2"
    Y pulsa «Cambiar» en la selección
    Entonces la lista no dice nada de los cambios en bloque

  Escenario: Las que desaparecen con el diálogo abierto salen de la selección
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que selecciona la tarea "PC-2"
    Cuando pulsa «Cambiar» en la selección
    Y otra persona elimina en el servidor la tarea "PC-1"
    Y el tablero vuelve a leer las tareas
    Entonces el diálogo del cambio es de 1 tareas
    Cuando otra persona elimina en el servidor la tarea "PC-2"
    Y el tablero vuelve a leer las tareas
    Entonces no hay ningún diálogo de cambios en bloque
    Y no hay ninguna tarea seleccionada

  Escenario: La respuesta no pisa una versión más nueva de la tarea
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-1"
    Y que la respuesta de los cambios en bloque llega tarde
    Cuando pulsa «Cambiar» en la selección
    Y elige la prioridad "alta" para todas
    Y envía el cambio
    Y otra persona cambia en el servidor el título de "PC-1" a "Más nuevo"
    Y el tablero vuelve a leer las tareas
    Y llegan las respuestas
    Entonces la lista muestra el título "Más nuevo" en la tarea "PC-1"

  Escenario: La respuesta que llega con la pestaña dejada se aplica igual
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que selecciona la tarea "PC-2"
    Y que la respuesta de los cambios en bloque llega tarde
    Cuando pulsa «Eliminar» en la selección
    Y confirma la eliminación en bloque
    Y pulsa la pestaña «Tablero»
    Y llegan las respuestas
    Y vuelve atrás a la lista
    Entonces la lista muestra las tareas "PC-1, PC-3"
    Y no hay ninguna tarea seleccionada
