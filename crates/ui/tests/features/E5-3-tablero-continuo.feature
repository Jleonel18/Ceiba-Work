# language: es
@E5-3 @E13-3
Característica: Elegir entre tablero por sprints y tablero continuo en la interfaz
  Como admin del proyecto
  quiero elegir cómo trabaja el tablero
  para quien trabaja sin sprints.

  Junto a la línea que dice qué tablero es, el admin tiene «Cambiar», que abre
  una ventana que explica lo que va a pasar (D100). Con un sprint activo no se
  puede pasar a continuo: la ventana dice cuáles hay que cerrar. En el tablero
  continuo se ocultan la pestaña «Sprints», el sprint de las tareas y los días
  de los sprints planificados del cronograma, y el backlog es una sola lista.
  Los sprints planificados se conservan.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | lucia.m | owner   |
      | pedro.r | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
      | pedro.r | miembro              |
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | En curso  | en curso  |
      | Hecho     | hecho     |
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título                   | estado    | padre |
      | PC-1  | tarea | Publicar la aplicación   | Por hacer |       |
      | PC-2  | tarea | Revisar los textos       | En curso  |       |
      | PC-3  | tarea | Preparar la demo         | Por hacer |       |
      | PC-4  | tarea | Medir el tiempo de carga | Por hacer |       |
    Y que el proyecto "PC" tiene un sprint planificado llamado "Sprint 2" con inicio "2026-03-02" y fin "2026-03-13"
    Y que en el proyecto "PC" la tarea "PC-2" está en el sprint "Sprint 2"

  # --- La línea del tablero ---

  Escenario: El admin ve qué tablero es y puede cambiarlo
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces el tablero es por sprints
    Y ve «Cambiar» junto al tipo de tablero
    Y ve la pestaña «Sprints» del proyecto

  Escenario: Un miembro lee qué tablero es, sin poder cambiarlo
    Dado que el proyecto "PC" usa el tablero continuo
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces el tablero es continuo
    Y no ve «Cambiar» junto al tipo de tablero

  # --- Cambiar ---

  Escenario: Pasar a continuo oculta los sprints
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces la tarjeta "PC-2" dice el sprint "Sprint 2"
    Cuando pulsa «Cambiar» junto al tipo de tablero
    Entonces la ventana pregunta si pasar a un tablero continuo
    Cuando confirma el cambio de tablero
    Entonces se pide pasar el tablero a continuo
    Y la ventana del tipo de tablero se cierra
    Y el tablero es continuo
    Y no ve la pestaña «Sprints» del proyecto
    Y la tarjeta "PC-2" no dice ningún sprint
    Y en el servidor la tarea "PC-2" sigue en el sprint "Sprint 2"

  Escenario: Cerrar la ventana no cambia nada
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Cambiar» junto al tipo de tablero
    Y cierra la ventana del tipo de tablero
    Entonces la ventana del tipo de tablero se cierra
    Y no se pidió cambiar el flujo
    Y el tablero es por sprints

  Escenario: Volver a sprints enseña los sprints como estaban
    Dado que el proyecto "PC" usa el tablero continuo
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Cambiar» junto al tipo de tablero
    Entonces la ventana pregunta si volver al tablero por sprints
    Cuando confirma el cambio de tablero
    Entonces se pide pasar el tablero a sprints
    Y el tablero es por sprints
    Y ve la pestaña «Sprints» del proyecto
    Y la tarjeta "PC-2" dice el sprint "Sprint 2"

  # --- Con sprints activos ---

  Escenario: Con un sprint activo la ventana dice cuál cerrar y no deja confirmar
    Dado que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Cambiar» junto al tipo de tablero
    Entonces la ventana dice que antes hay que cerrar "Sprint 1"
    Cuando confirma el cambio de tablero
    Entonces no se pidió cambiar el flujo

  Escenario: El servidor avisa de un sprint que empezó mientras tanto
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Cambiar» junto al tipo de tablero
    Y otra persona inicia en el servidor el sprint "Sprint 9" del proyecto "PC"
    Y confirma el cambio de tablero
    Entonces la ventana dice que antes hay que cerrar "Sprint 9"
    Y los sprints se han pedido 2 veces
    Y el tablero es por sprints

  Escenario: El servidor rechaza por un sprint que ya se cerró
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "sprint_active"
    Cuando abre el proyecto "PC"
    Y pulsa «Cambiar» junto al tipo de tablero
    Y confirma el cambio de tablero
    Entonces la ventana pregunta si pasar a un tablero continuo
    Y la ventana ofrece confirmar

  # --- Respuestas perdidas y cambios de otros ---

  Escenario: Se pierde la respuesta y el tablero ya había cambiado
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que se pierde la respuesta al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y pulsa «Cambiar» junto al tipo de tablero
    Y confirma el cambio de tablero
    Entonces la ventana del tipo de tablero se cierra
    Y el tablero es continuo
    Y el tablero no avisa de nada
    Y se envió un solo cambio del flujo

  Escenario: El servidor no responde y el tablero no había cambiado
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y pulsa «Cambiar» junto al tipo de tablero
    Y confirma el cambio de tablero
    Entonces la ventana del tipo de tablero se cierra
    Y el tablero es por sprints
    Y el tablero avisa de que no hubo respuesta
    Y se envió un solo cambio del flujo

  Escenario: Otra persona ya había cambiado el tablero
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Cambiar» junto al tipo de tablero
    Y el proyecto "PC" usa el tablero continuo
    Y confirma el cambio de tablero
    Entonces la ventana del tipo de tablero se cierra
    Y el tablero es continuo
    Y el tablero no avisa de nada

  # --- El tablero continuo ---

  Escenario: El tablero continuo enseña todo menos lo de sprints cerrados
    Dado que el proyecto "PC" usa el tablero continuo
    Y que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Y que en el proyecto "PC" la tarea "PC-1" está en el sprint "Sprint 1"
    Y que en el proyecto "PC" la tarea "PC-4" está en un sprint cerrado
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces el tablero enseña las tarjetas "PC-1", "PC-2" y "PC-3"
    Y el tablero no ofrece elegir sprint

  Escenario: Editar una tarea conserva el sprint que tenía
    Dado que el proyecto "PC" usa el tablero continuo
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Entonces el panel no dice el sprint de "PC-2"
    Cuando pulsa «Editar» en la tarea
    Entonces el formulario no ofrece sprint para "PC-2"
    Cuando cambia el título a "Revisar todos los textos"
    Y pulsa «Guardar» en la tarea
    Entonces se pide editar la tarea "PC-2" con el sprint "Sprint 2"

  Escenario: El cambio en bloque no ofrece sprint y la lista lo sigue sabiendo
    Dado que el proyecto "PC" usa el tablero continuo
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña «Lista» del proyecto "PC"
    Entonces no se ofrecen sprints para las tareas
    Y la lista sigue sabiendo el sprint "Sprint 2"

  Escenario: El cronograma no usa los sprints planificados
    Dado que el proyecto "PC" usa el tablero continuo
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces el cronograma no dibuja sprints
    Y la tarea "PC-2" no tiene barra en el cronograma
    Y el cronograma no llega al "2026-03-13"

  Escenario: Por sprints el cronograma sí los usa
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces el cronograma dibuja el sprint "Sprint 2"
    Y la tarea "PC-2" tiene barra en el cronograma

  # --- El backlog ---

  Escenario: El backlog continuo es una sola lista
    Dado que el proyecto "PC" usa el tablero continuo
    Y que en el proyecto "PC" la tarea "PC-4" está en un sprint cerrado
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Entonces el backlog tiene estas secciones:
      | sección | tareas           |
      | Backlog | PC-1, PC-2, PC-3 |

  Escenario: Ordenar junto a una tarea de un sprint planificado lo dice
    Dado que el proyecto "PC" usa el tablero continuo
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-2"
    Entonces se pide ordenar diciendo que la vecina está en el sprint "Sprint 2"
    Y la sección "Backlog" tiene las tareas "PC-1", "PC-2", "PC-4" y "PC-3"
    Y las tareas no avisan de ningún movimiento

  Escenario: Ordenar una tarea de un sprint junto a una que no tiene
    Dado que el proyecto "PC" usa el tablero continuo
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y pulsa «Subir» en la fila "PC-2"
    Entonces se pide ordenar diciendo que la vecina no está en ningún sprint
    Y la sección "Backlog" tiene las tareas "PC-2", "PC-1", "PC-3" y "PC-4"

  Escenario: Junto a una vecina del mismo sprint no se dice nada
    Dado que el proyecto "PC" usa el tablero continuo
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-1"
    Entonces se pide ordenar sin decir el sprint de la vecina

  Escenario: Por sprints tampoco se dice
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-1"
    Entonces se pide ordenar sin decir el sprint de la vecina

  Escenario: Se pierde la respuesta y se ve que la fila quedó donde se soltó
    Dado que el proyecto "PC" usa el tablero continuo
    Y que se pierde la respuesta al siguiente orden de una fila
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-2"
    Entonces la sección "Backlog" tiene las tareas "PC-1", "PC-2", "PC-4" y "PC-3"
    Y las tareas no avisan de ningún movimiento

  # --- Iniciar un sprint ---

  Escenario: El tablero pasó a continuo antes de iniciar el sprint
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y el proyecto "PC" usa el tablero continuo
    Y pulsa «Iniciar» en el sprint "Sprint 2" y confirma
    Entonces ve el aviso de que el tablero no tiene sprints
    Y no ve la pestaña «Sprints» del proyecto

  # --- Otras pestañas ---

  Escenario: Abrir el proyecto por Miembros ya oculta los sprints
    Dado que el proyecto "PC" usa el tablero continuo
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los miembros del proyecto "PC"
    Entonces no ve la pestaña «Sprints» del proyecto
    Y el flujo se ha pedido 1 vez
    Cuando cambia a las versiones sin salir del proyecto
    Y pulsa la pestaña «Miembros»
    Entonces el flujo se ha pedido 1 vez
    Y no ve la pestaña «Sprints» del proyecto

  Escenario: Si esa lectura falla, Sprints se ve como siempre y no se avisa
    Dado que el proyecto "PC" usa el tablero continuo
    Y que el servidor falla una vez al dar el flujo
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los miembros del proyecto "PC"
    Entonces ve la pestaña «Sprints» del proyecto
    Y el tablero no avisa de nada
    Y no espera para volver a leer nada
    Cuando pasa un momento
    Entonces el flujo se ha pedido 1 vez

  Escenario: Abrir la dirección de los sprints en un tablero continuo
    Dado que el proyecto "PC" usa el tablero continuo
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Entonces la pestaña de sprints solo dice que el tablero es continuo
    Cuando pulsa la pestaña «Tablero»
    Entonces el tablero es continuo
