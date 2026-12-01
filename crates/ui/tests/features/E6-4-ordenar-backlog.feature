# language: es
@E6-4 @E13-3
Característica: Ordenar el backlog arrastrando
  Como miembro del proyecto
  quiero ver el backlog con sus sprints y ordenar sus tareas arrastrándolas
  para decidir qué se hará antes.

  La pestaña «Backlog» lee lo mismo que el tablero: el flujo, las tareas y
  los sprints (D57). Muestra el sprint activo, los sprints planificados y el
  backlog, cada uno con sus historias, tareas y errores por rango y después
  por número. Las épicas, las subtareas y las tareas de un sprint cerrado no
  salen. Una fila se arrastra dentro de su sección: al soltarla queda allí en
  el acto y la interfaz dice al servidor junto a qué fila cae, `after` (la
  de encima) o `before` (la de debajo, cuando cae arriba del todo). Si el
  servidor la rechaza, vuelve a su sitio con el aviso de las tarjetas (E5-4)
  y se leen otra vez las tareas. Hay un movimiento a la vez en el proyecto y
  quien solo lee no arrastra. Para el teclado, cada fila tiene «Subir» y
  «Bajar».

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
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo     | título                   | estado    | padre |
      | PC-1  | épica    | Acceso                   | Por hacer |       |
      | PC-2  | historia | Entrar con contraseña    | Por hacer | PC-1  |
      | PC-3  | subtarea | Formulario               | Por hacer | PC-2  |
      | PC-4  | tarea    | Publicar la aplicación   | Por hacer |       |
      | PC-5  | error    | El menú no abre          | En curso  |       |
      | PC-6  | tarea    | Medir el tiempo de carga | Por hacer |       |
      | PC-7  | tarea    | Revisar los textos       | En curso  |       |
    Y que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Y que el proyecto "PC" tiene un sprint planificado llamado "Sprint 2"
    Y que en el proyecto "PC" la tarea "PC-2" está en el sprint "Sprint 1"
    Y que en el proyecto "PC" la tarea "PC-7" está en el sprint "Sprint 1"

  # --- Lo que se ve ---

  Escenario: El backlog muestra el sprint activo, los planificados y el backlog
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Entonces el backlog tiene estas secciones:
      | sección  | tareas           |
      | Sprint 1 | PC-2, PC-7       |
      | Sprint 2 |                  |
      | Backlog  | PC-4, PC-5, PC-6 |
    Y el tablero se ha pedido 1 vez
    Y las tareas se han pedido una sola vez

  Escenario: Cada sección se ordena por rango y después por número
    Dado que en el servidor las tareas del proyecto "PC" tienen estos rangos:
      | clave | rango       |
      | PC-4  | 0000000009i |
      | PC-5  | 0000000002i |
      | PC-6  | 0000000002i |
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Entonces la sección "Backlog" tiene las tareas "PC-5", "PC-6" y "PC-4"

  Escenario: Las tareas de un sprint cerrado no salen
    Dado que en el proyecto "PC" la tarea "PC-6" está en un sprint cerrado
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Entonces la sección "Backlog" tiene las tareas "PC-4" y "PC-5"
    Y la sección "Sprint 1" tiene las tareas "PC-2" y "PC-7"

  # --- Soltar una fila ---

  Escenario: Soltar una fila después de otra la deja allí en el acto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-5"
    Entonces la sección "Backlog" tiene las tareas "PC-5", "PC-4" y "PC-6"
    Y la fila "PC-4" espera la respuesta del servidor
    Cuando llega la respuesta
    Entonces se pide ordenar la tarea "PC-4" después de "PC-5"
    Y la sección "Backlog" tiene las tareas "PC-5", "PC-4" y "PC-6"
    Y ninguna fila espera la respuesta del servidor
    Y la tarea "PC-4" sigue en el estado "Por hacer"
    Y las tareas se han pedido una sola vez

  Escenario: Soltar una fila arriba del todo de su sección la deja antes de la primera
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-6" arriba del todo de su sección
    Entonces se pide ordenar la tarea "PC-6" antes de "PC-4"
    Y la sección "Backlog" tiene las tareas "PC-6", "PC-4" y "PC-5"

  Escenario: Ordenar dentro del sprint activo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-2" en el backlog después de "PC-7"
    Entonces se pide ordenar la tarea "PC-2" después de "PC-7"
    Y la sección "Sprint 1" tiene las tareas "PC-7" y "PC-2"

  Escenario: El tablero muestra el orden del backlog
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-6" arriba del todo de su sección
    Y vuelve al tablero del proyecto "PC"
    Y elige ver todas las tareas en el tablero
    Entonces la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2", "PC-3", "PC-6" y "PC-4"

  Escenario: Soltar una fila en su mismo sitio no envía nada
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-5" en su mismo sitio
    Entonces no se envía ninguna petición para ordenar una tarea
    Y la sección "Backlog" tiene las tareas "PC-4", "PC-5" y "PC-6"

  Escenario: «Subir» y «Bajar» mueven una fila un puesto dentro de su sección
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Entonces «Subir» no está disponible en la fila "PC-4"
    Y «Bajar» no está disponible en la fila "PC-6"
    Cuando pulsa «Bajar» en la fila "PC-4"
    Entonces se pide ordenar la tarea "PC-4" después de "PC-5"
    Y la sección "Backlog" tiene las tareas "PC-5", "PC-4" y "PC-6"
    Cuando pulsa «Subir» en la fila "PC-6"
    Entonces se pide ordenar la tarea "PC-6" antes de "PC-4"
    Y la sección "Backlog" tiene las tareas "PC-5", "PC-6" y "PC-4"

  Escenario: Mientras un movimiento espera respuesta no se puede empezar otro
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-5"
    Entonces no puede arrastrar filas del backlog
    Cuando suelta la fila "PC-6" arriba del todo de su sección
    Y pulsa «Bajar» en la fila "PC-2"
    Entonces se envió una sola petición para ordenar una tarea
    Cuando llega la respuesta
    Entonces puede arrastrar filas del backlog

  Escenario: Un movimiento del tablero en camino impide ordenar el backlog
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el backlog del proyecto "PC"
    Y vuelve al tablero del proyecto "PC"
    Y elige ver todas las tareas en el tablero
    Y suelta la tarjeta "PC-6" arriba del todo de la columna "Por hacer"
    Y pulsa la pestaña «Backlog»
    Entonces no puede arrastrar filas del backlog
    Y «Bajar» no está disponible en la fila "PC-4"
    Cuando suelta la fila "PC-4" en el backlog después de "PC-5"
    Entonces no se envía ninguna petición para ordenar una tarea
    Cuando llega la respuesta
    Entonces puede arrastrar filas del backlog

  Escenario: Un orden del backlog en camino impide mover tarjetas y tareas en el panel
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-5"
    Y pulsa la pestaña «Tablero»
    Y elige ver todas las tareas en el tablero
    Y abre la tarea "PC-6"
    Entonces «Subir» no está disponible en el panel
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2", "PC-3", "PC-4" y "PC-6"
    Cuando elige el estado "Hecho" en el panel
    Y pulsa «Subir» en el panel
    Entonces no se envía ninguna petición para mover una tarea

  Escenario: La respuesta que llega con otra pestaña abierta se ve al volver al backlog
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-5"
    Y pulsa la pestaña «Sprints»
    Y llega la respuesta
    Y pulsa la pestaña «Backlog»
    Entonces la sección "Backlog" tiene las tareas "PC-5", "PC-4" y "PC-6"
    Y ninguna fila espera la respuesta del servidor
    Y puede arrastrar filas del backlog

  Escenario: La respuesta que llega después de dejar el proyecto no lo bloquea
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-5"
    Y vuelve a Mis proyectos
    Y abre el backlog del proyecto "PC"
    Entonces no puede arrastrar filas del backlog
    Cuando llega la respuesta
    Entonces puede arrastrar filas del backlog
    Y la sección "Backlog" tiene las tareas "PC-5", "PC-4" y "PC-6"

  Escenario: El panel abierto desde el backlog no ofrece «Subir» y «Bajar» de su columna
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y abre la tarea "PC-5"
    Entonces «Subir» no está disponible en el panel
    Y «Bajar» no está disponible en el panel
    Cuando pulsa «Bajar» en el panel
    Entonces no se envía ninguna petición para mover una tarea
    Cuando pulsa la pestaña «Tablero»
    Y elige ver todas las tareas en el tablero
    Entonces «Bajar» está disponible en el panel

  Escenario: Quien solo lee no arrastra filas ni tiene «Subir» y «Bajar»
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Entonces no puede arrastrar filas del backlog
    Y «Bajar» no está disponible en la fila "PC-4"
    Cuando suelta la fila "PC-4" en el backlog después de "PC-5"
    Entonces no se envía ninguna petición para ordenar una tarea

  # --- Respuestas del servidor ---

  Escenario: Si otra persona cambió algo entretanto, la fila vuelve y se leen las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente orden de una tarea con "changed_meanwhile"
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-5"
    Entonces el tablero avisa de que alguien movió la tarjeta
    Y la sección "Backlog" tiene las tareas "PC-4", "PC-5" y "PC-6"
    Y ninguna fila espera la respuesta del servidor
    Y las tareas se han pedido 2 veces

  Escenario: Si el hueco se agotó, la fila vuelve, se avisa y se leen las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente orden de una tarea con "rank_exhausted"
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-5"
    Entonces el tablero avisa de que no caben más tarjetas en ese hueco
    Y la sección "Backlog" tiene las tareas "PC-4", "PC-5" y "PC-6"
    Y las tareas se han pedido 2 veces

  Escenario: Si no hay respuesta, se avisa, se leen las tareas y no se reenvía
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el siguiente orden de una tarea no llega al servidor
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-5"
    Entonces el tablero avisa de que no sabemos si se movió la tarjeta
    Y las tareas se han pedido 2 veces
    Y se envió una sola petición para ordenar una tarea
    Y la sección "Backlog" tiene las tareas "PC-4", "PC-5" y "PC-6"

  Escenario: Si no hay respuesta pero sí se ordenó, el aviso se va al leer las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente orden de una tarea
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-5"
    Entonces el tablero no avisa de nada sobre las tarjetas
    Y la sección "Backlog" tiene las tareas "PC-5", "PC-4" y "PC-6"

  Escenario: Si ya no puede escribir, se vuelve a pedir el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente orden de una tarea con "not_allowed"
    Cuando abre el backlog del proyecto "PC"
    Y suelta la fila "PC-4" en el backlog después de "PC-5"
    Entonces el proyecto "PC" se ha pedido 2 veces
