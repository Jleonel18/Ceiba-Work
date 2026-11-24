# language: es
@E4-4 @E13-3
Característica: Comentar una tarea desde su panel
  Como miembro del proyecto
  quiero comentar una tarea desde su panel.

  En el panel de la tarea (D45) hay una sección de comentarios: la lista,
  con el autor y el texto, y, para quien puede escribir, una caja con el
  botón «Comentar» (D49). Quien solo lee ve los comentarios y no la caja.
  Al abrir el panel se piden los comentarios de esa tarea. Tras comentar, el
  comentario aparece en la lista sin volver a leer el tablero.

  El cuerpo es Markdown y se guarda tal como se escribe; la interfaz web lo
  muestra con formato, sin el HTML crudo (D49). La interfaz solo comprueba
  sin preguntar que el comentario no esté vacío; que sea demasiado largo lo
  responde la API. Sin respuesta, avisa de que no sabe si se guardó, relee
  los comentarios y no lo reenvía solo.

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
      | clave | tipo  | título                 | estado    | padre |
      | PC-1  | tarea | Publicar la aplicación | Por hacer |       |
    Y que la tarea "PC-1" tiene estos comentarios:
      | autor   | texto              |
      | lucia.m | Listo para revisar |

  Escenario: Al abrir la tarea se ven sus comentarios y se piden al servidor
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces se piden los comentarios de la tarea "PC-1"
    Y el panel muestra el comentario de "lucia.m" con el texto "Listo para revisar"

  Escenario: Un miembro escribe un comentario y aparece en la lista
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y escribe el comentario "Queda pendiente la revisión"
    Y pulsa «Comentar»
    Entonces se pide comentar en la tarea "PC-1" el texto "Queda pendiente la revisión"
    Y el panel muestra el comentario de "pedro.r" con el texto "Queda pendiente la revisión"
    Y la caja del comentario está vacía
    Y las tareas se han pedido una sola vez

  Escenario: Un comentario vacío no se envía
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y escribe el comentario "   "
    Y pulsa «Comentar»
    Entonces el panel señala que el comentario está vacío
    Y no se envía ninguna petición para comentar

  Escenario: Un comentario demasiado largo se avisa bajo la caja
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente comentario con "comment_body_too_long"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y escribe el comentario "Texto larguísimo"
    Y pulsa «Comentar»
    Entonces el panel avisa de que el comentario es demasiado largo
    Y la caja del comentario conserva el texto "Texto larguísimo"

  Escenario: Si no hay respuesta, el panel no reenvía el comentario
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente comentario
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y escribe el comentario "Queda pendiente la revisión"
    Y pulsa «Comentar»
    Entonces el panel avisa de que no sabemos si se guardó el comentario
    Y los comentarios se han pedido 2 veces
    Y se envió una sola petición para comentar
    Y la caja del comentario conserva el texto "Queda pendiente la revisión"

  Escenario: Si ya no puede escribir, el panel se cierra y se pide el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente comentario con "not_allowed"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y escribe el comentario "Queda pendiente la revisión"
    Y pulsa «Comentar»
    Entonces el panel de la tarea está cerrado
    Y el proyecto se ha pedido 2 veces

  Escenario: Si la tarea ya no está, el panel se cierra y se leen las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente comentario con "issue_not_found"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y escribe el comentario "Queda pendiente la revisión"
    Y pulsa «Comentar»
    Entonces el panel de la tarea está cerrado
    Y las tareas se han pedido 2 veces

  Escenario: Si no se pudieron cargar los comentarios, el panel lo avisa y deja reintentar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar los comentarios de una tarea
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces el panel avisa de que no se pudieron cargar los comentarios
    Cuando pulsa «Reintentar» en el aviso de los comentarios
    Entonces los comentarios se han pedido 2 veces
    Y el panel muestra el comentario de "lucia.m" con el texto "Listo para revisar"

  Escenario: Si los comentarios no se cargaron, comentar los vuelve a leer todos
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar los comentarios de una tarea
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y escribe el comentario "Queda pendiente la revisión"
    Y pulsa «Comentar»
    Entonces los comentarios se han pedido 2 veces
    Y el panel muestra el comentario de "lucia.m" con el texto "Listo para revisar"
    Y el panel muestra el comentario de "pedro.r" con el texto "Queda pendiente la revisión"

  Escenario: Quien solo lee ve los comentarios y no la caja
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces el panel muestra el comentario de "lucia.m" con el texto "Listo para revisar"
    Y el panel no ofrece comentar
