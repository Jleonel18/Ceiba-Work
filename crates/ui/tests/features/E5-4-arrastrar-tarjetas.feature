# language: es
@E5-4 @E13-3
Característica: Arrastrar tarjetas para cambiar su estado y su orden
  Como miembro del proyecto
  quiero arrastrar las tarjetas del tablero
  para cambiar su estado y su orden.

  Cada columna muestra sus tarjetas por rango y después por número (D54).
  Al soltar una tarjeta, la interfaz dice al servidor de qué estado sale, a
  cuál va y junto a qué tarjeta cae: `after` (la que queda encima) o
  `before` (la de debajo, cuando cae arriba del todo); en una columna vacía,
  ninguna. La tarjeta se mueve en el acto; si el servidor la rechaza, vuelve
  a su sitio con un aviso y se leen otra vez las tareas. Sin respuesta, se
  avisa, se leen las tareas y nunca se reenvía sola. Hay un movimiento a la
  vez, quien solo lee no arrastra y no se suelta en una columna que se está
  retirando. Para el teclado, el panel de la tarea tiene «Subir» y «Bajar».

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
      | clave | tipo  | título                   | estado    | padre |
      | PC-1  | tarea | Publicar la aplicación   | Por hacer |       |
      | PC-2  | tarea | Revisar los textos       | Por hacer |       |
      | PC-3  | tarea | Preparar la demo         | Por hacer |       |
      | PC-4  | tarea | Medir el tiempo de carga | En curso  |       |
      | PC-5  | tarea | Corregir el menú         | En curso  |       |

  # --- Soltar una tarjeta ---

  Escenario: Cada columna se ordena por rango y después por número
    Dado que en el servidor las tareas del proyecto "PC" tienen estos rangos:
      | clave | rango       |
      | PC-1  | 0000000003i |
      | PC-2  | 0000000002i |
      | PC-3  | 0000000002i |
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces la columna "Por hacer" tiene las tarjetas "PC-2", "PC-3" y "PC-1"

  Escenario: Soltar en otra columna después de una tarjeta la mueve allí en el acto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces la columna "En curso" tiene las tarjetas "PC-4", "PC-1" y "PC-5"
    Y la columna "Por hacer" tiene las tarjetas "PC-2" y "PC-3"
    Y la tarjeta "PC-1" espera la respuesta del servidor
    Cuando llega la respuesta
    Entonces se pide mover la tarea "PC-1" de "Por hacer" a "En curso" después de "PC-4"
    Y la columna "En curso" tiene las tarjetas "PC-4", "PC-1" y "PC-5"
    Y ninguna tarjeta espera la respuesta del servidor
    Y las tareas se han pedido una sola vez

  Escenario: Soltar arriba del todo de una columna la deja antes de la primera
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" arriba del todo de la columna "En curso"
    Entonces se pide mover la tarea "PC-1" de "Por hacer" a "En curso" antes de "PC-4"
    Y la columna "En curso" tiene las tarjetas "PC-1", "PC-4" y "PC-5"
    Y las tareas se han pedido una sola vez

  Escenario: Soltar en una columna vacía no lleva vecina
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-2" en la columna vacía "Hecho"
    Entonces se pide mover la tarea "PC-2" de "Por hacer" a "Hecho" sin vecina
    Y la columna "Hecho" tiene la tarjeta "PC-2"
    Y la columna "Por hacer" tiene las tarjetas "PC-1" y "PC-3"

  Escenario: Reordenar dentro de la columna solo cambia el orden
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "Por hacer" después de "PC-3"
    Entonces se pide mover la tarea "PC-1" de "Por hacer" a "Por hacer" después de "PC-3"
    Y la columna "Por hacer" tiene las tarjetas "PC-2", "PC-3" y "PC-1"
    Cuando suelta la tarjeta "PC-3" arriba del todo de la columna "Por hacer"
    Entonces se pide mover la tarea "PC-3" de "Por hacer" a "Por hacer" antes de "PC-2"
    Y la columna "Por hacer" tiene las tarjetas "PC-3", "PC-2" y "PC-1"
    Y las tareas se han pedido una sola vez

  Escenario: Soltar una tarjeta en su mismo sitio no envía nada
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-2" en su mismo sitio
    Entonces no se envía ninguna petición para mover una tarea
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2" y "PC-3"

  Escenario: Mientras un movimiento espera respuesta no se puede empezar otro
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces no puede arrastrar tarjetas
    Cuando suelta la tarjeta "PC-2" en la columna vacía "Hecho"
    Entonces se envió una sola petición para mover una tarea
    Y la columna "Hecho" no tiene tarjetas
    Cuando abre la tarea "PC-3"
    Entonces «Subir» no está disponible en el panel
    Y «Bajar» no está disponible en el panel
    Y el selector de estado del panel no está disponible
    Cuando elige el estado "Hecho" en el panel
    Entonces se envió una sola petición para mover una tarea

  Escenario: Cerrar el panel con su movimiento en camino no deja arrastrar otra tarjeta
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y elige el estado "Hecho" en el panel
    Y cierra el panel de la tarea
    Entonces no puede arrastrar tarjetas
    Cuando suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces se envió una sola petición para mover una tarea
    Cuando llega la respuesta
    Entonces puede arrastrar tarjetas
    Y la tarjeta "PC-2" está en la columna "Hecho"

  Escenario: Una lectura con otro orden durante un movimiento que solo ordena hace leer otra vez
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "Por hacer" después de "PC-3"
    Y pulsa «Volver a intentar» en el aviso de las tareas
    Y llega la respuesta
    Entonces las tareas se han pedido 3 veces
    Y la columna "Por hacer" tiene las tarjetas "PC-2", "PC-3" y "PC-1"

  Escenario: Una lectura que llega durante el movimiento no lo deshace
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Y pulsa «Volver a intentar» en el aviso de las tareas
    Entonces la columna "En curso" tiene las tarjetas "PC-4", "PC-1" y "PC-5"
    Cuando llega la respuesta
    Entonces la columna "En curso" tiene las tarjetas "PC-4", "PC-1" y "PC-5"
    Y la tarjeta "PC-1" está en la columna "En curso"

  # --- Respuestas del servidor ---

  Escenario: Si otra persona la movió entretanto, la tarjeta vuelve y se leen las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente movimiento de una tarea con "changed_meanwhile"
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces el tablero avisa de que alguien movió la tarjeta
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2" y "PC-3"
    Y la columna "En curso" tiene las tarjetas "PC-4" y "PC-5"
    Y ninguna tarjeta espera la respuesta del servidor
    Y las tareas se han pedido 2 veces

  Escenario: Si el hueco se agotó, la tarjeta vuelve, se avisa y se leen las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente movimiento de una tarea con "rank_exhausted"
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces el tablero avisa de que no caben más tarjetas en ese hueco
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2" y "PC-3"
    Y las tareas se han pedido 2 veces

  Escenario: Si la columna se empezó a retirar, se avisa y se lee el tablero
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente movimiento de una tarea con "status_retiring"
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces el tablero avisa de que esa columna ya no está disponible
    Y el tablero se ha pedido 2 veces
    Y las tareas se han pedido 2 veces
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2" y "PC-3"

  Escenario: Si no hay respuesta y no se movió, el aviso se queda y no se reenvía
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el siguiente movimiento de una tarea no llega al servidor
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces el tablero avisa de que no sabemos si se movió la tarjeta
    Y las tareas se han pedido 2 veces
    Y se envió una sola petición para mover una tarea
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2" y "PC-3"

  Escenario: Si no hay respuesta pero sí se movió, el aviso se va al leer las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente movimiento de una tarea
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces las tareas se han pedido 2 veces
    Y se envió una sola petición para mover una tarea
    Y la columna "En curso" tiene las tarjetas "PC-4", "PC-1" y "PC-5"
    Y el tablero no avisa de nada sobre las tarjetas

  Escenario: Si no se pudo leer la respuesta, se avisa de que puede haberse movido
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente movimiento de una tarea con "unreadable_response"
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces el tablero avisa de que no pudo leer la respuesta del movimiento
    Y las tareas se han pedido 2 veces
    Y se envió una sola petición para mover una tarea

  Escenario: Si ya no puede escribir, se pide de nuevo el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente movimiento de una tarea con "not_allowed"
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces el proyecto se ha pedido 2 veces
    Y el tablero avisa de que ya no puede mover tarjetas
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2" y "PC-3"

  Escenario: Si la tarea se eliminó entretanto, se avisa y se leen las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente movimiento de una tarea con "issue_not_found"
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces el tablero avisa de que esa tarea ya no existe
    Y las tareas se han pedido 2 veces
    Y ninguna tarjeta espera la respuesta del servidor

  Escenario: Una respuesta que llega con otra página abierta lee las tareas del proyecto vuelto a abrir
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Y vuelve a Mis proyectos
    Y abre el proyecto "PC"
    Entonces no puede arrastrar tarjetas
    Cuando llega la respuesta
    Entonces las tareas se han pedido 3 veces
    Y puede arrastrar tarjetas
    Y la columna "En curso" tiene las tarjetas "PC-4", "PC-1" y "PC-5"
    Y ninguna tarjeta espera la respuesta del servidor

  # --- Columnas que se retiran y permisos ---

  Escenario: No se suelta en una columna que se está retirando, pero sí se sacan tarjetas de ella
    Dado que el estado "En curso" del proyecto "PC" se está retirando
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces no puede soltar tarjetas en la columna "En curso"
    Y puede soltar tarjetas en la columna "Hecho"
    Cuando suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces no se envía ninguna petición para mover una tarea
    Cuando suelta la tarjeta "PC-4" en la columna vacía "Hecho"
    Entonces se pide mover la tarea "PC-4" de "En curso" a "Hecho" sin vecina
    Y la columna "Hecho" tiene la tarjeta "PC-4"

  Escenario: Quien solo lee no arrastra ni ordena desde el panel
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces no puede arrastrar tarjetas
    Cuando suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Y abre la tarea "PC-2"
    Y pulsa «Subir» en el panel
    Entonces no se envía ninguna petición para mover una tarea
    Y «Subir» no está disponible en el panel
    Y «Bajar» no está disponible en el panel

  # --- «Subir» y «Bajar» en el panel ---

  Escenario: «Subir» la deja antes de la anterior
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Subir» en el panel
    Entonces se pide mover la tarea "PC-2" de "Por hacer" a "Por hacer" antes de "PC-1"
    Y la columna "Por hacer" tiene las tarjetas "PC-2", "PC-1" y "PC-3"

  Escenario: «Bajar» la deja después de la siguiente
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Bajar» en el panel
    Entonces se pide mover la tarea "PC-2" de "Por hacer" a "Por hacer" después de "PC-3"
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-3" y "PC-2"

  Escenario: «Subir» no está disponible en la primera tarjeta ni «Bajar» en la última
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces «Subir» no está disponible en el panel
    Y «Bajar» está disponible en el panel
    Cuando pulsa «Subir» en el panel
    Entonces no se envía ninguna petición para mover una tarea
    Cuando cierra el panel de la tarea
    Y abre la tarea "PC-3"
    Entonces «Subir» está disponible en el panel
    Y «Bajar» no está disponible en el panel

  Escenario: «Subir» funciona dentro de una columna que se está retirando
    Dado que el estado "En curso" del proyecto "PC" se está retirando
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-5"
    Y pulsa «Subir» en el panel
    Entonces se pide mover la tarea "PC-5" de "En curso" a "En curso" antes de "PC-4"
    Y la columna "En curso" tiene las tarjetas "PC-5" y "PC-4"

  Escenario: Si el hueco se agotó al subir, el panel avisa y se leen las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente movimiento de una tarea con "rank_exhausted"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Subir» en el panel
    Entonces el panel avisa de que no caben más tarjetas en ese hueco
    Y las tareas se han pedido 2 veces
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2" y "PC-3"
