# language: es
@E4-1 @E13-3
Característica: Crear tareas desde el tablero y verlas en sus columnas
  Como miembro del proyecto
  quiero crear épicas, historias, tareas, errores y subtareas desde el
  tablero y verlas en la columna de su estado.

  Las tareas se ven en el tablero (D44): cada columna muestra las de su
  estado, por número, y cuántas hay. Quien puede escribir en el proyecto
  (admin y miembro) crea tareas con el modal «Nueva tarea»; quien solo lee no
  lo ve. La interfaz solo comprueba que el título no esté vacío y que una
  subtarea tenga padre; las demás reglas las responde la API (D43).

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

  # --- Ver ---

  Escenario: Cada columna muestra sus tareas, por número
    Dado que el proyecto "PC" tiene estas tareas:
      | clave | tipo     | título                    | estado    | padre |
      | PC-1  | épica    | Acceso                    | Por hacer |       |
      | PC-2  | historia | Iniciar sesión con correo | En curso  | PC-1  |
      | PC-3  | subtarea | Pantalla de acceso        | Por hacer | PC-2  |
    Y que "sofia.g" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces la columna "Por hacer" tiene las tarjetas "PC-1" y "PC-3"
    Y la columna "En curso" tiene la tarjeta "PC-2"
    Y la columna "Hecho" no tiene tarjetas
    Y la tarjeta "PC-3" muestra que su padre es "PC-2"

  Escenario: Si las tareas no llegan, el tablero se ve y ofrece pedirlas otra vez
    Dado que el servidor no responde a la siguiente lectura de las tareas
    Y que "sofia.g" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
    Y ve el aviso de que no se pudieron cargar las tareas
    Cuando pulsa «Volver a intentar» en el aviso de las tareas
    Entonces las tareas se han pedido 2 veces
    Y no ve ningún aviso en el tablero

  # --- Quién crea ---

  Esquema del escenario: Quien puede escribir en el proyecto ve «Nueva tarea»
    Dado que "<usuario>" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces <ve> «Nueva tarea»

    Ejemplos:
      | usuario | ve       |
      | lucia.m | ve       |
      | pedro.r | ve       |
      | sofia.g | no ve    |

  # --- Crear ---

  Escenario: Un miembro crea una tarea y la ve en la primera columna por hacer
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Entonces ve el modal para crear una tarea con el tipo Tarea elegido
    Cuando escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces se pide crear una tarea de tipo tarea con el título "Publicar la aplicación" sin descripción ni padre
    Y el modal de la tarea se cierra
    Y la columna "Por hacer" tiene la tarjeta "PC-1"
    Y ve el aviso de que se creó la tarea "PC-1"

  Escenario: La descripción se envía tal como se escribió
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y escribe la descripción "  Con **notas**  "
    Y pulsa «Crear» en el modal de la tarea
    Entonces se pide crear una tarea de tipo tarea con el título "Publicar la aplicación" y la descripción "  Con **notas**  "

  Escenario: Un título vacío se marca sin preguntar al servidor
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "   "
    Y pulsa «Crear» en el modal de la tarea
    Entonces ve bajo el título el aviso de que falta
    Y no se envía ninguna petición para crear una tarea

  Escenario: Una subtarea sin padre se marca sin preguntar al servidor
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y elige el tipo Subtarea
    Y escribe el título "Pantalla de acceso"
    Y pulsa «Crear» en el modal de la tarea
    Entonces ve bajo el padre el aviso de que falta
    Y no se envía ninguna petición para crear una tarea

  Escenario: El padre que se ofrece depende del tipo
    Dado que el proyecto "PC" tiene estas tareas:
      | clave | tipo     | título                    | estado    | padre |
      | PC-1  | épica    | Acceso                    | Por hacer |       |
      | PC-2  | historia | Iniciar sesión con correo | Por hacer | PC-1  |
      | PC-3  | subtarea | Pantalla de acceso        | Por hacer | PC-2  |
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Entonces se ofrecen como padre "PC-1"
    Cuando elige el tipo Subtarea
    Entonces se ofrecen como padre "PC-2"
    Cuando elige el tipo Épica
    Entonces no se ofrece ningún padre

  Escenario: Al cambiar de tipo se borra el padre que ya no vale
    Dado que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título | estado    | padre |
      | PC-1  | épica | Acceso | Por hacer |       |
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y elige el padre "PC-1"
    Y elige el tipo Subtarea
    Entonces no hay ningún padre elegido

  Escenario: Una subtarea se crea con su padre
    Dado que el proyecto "PC" tiene estas tareas:
      | clave | tipo     | título         | estado    | padre |
      | PC-1  | historia | Iniciar sesión | Por hacer |       |
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y elige el tipo Subtarea
    Y elige el padre "PC-1"
    Y escribe el título "Pantalla de acceso"
    Y pulsa «Crear» en el modal de la tarea
    Entonces se pide crear una subtarea de "PC-1" con el título "Pantalla de acceso"
    Y la columna "Por hacer" tiene las tarjetas "PC-1" y "PC-2"

  # --- Respuestas del servidor ---

  Escenario: Un título demasiado largo se explica bajo el título
    Dado que el servidor rechaza la siguiente creación de una tarea con "issue_title_too_long"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces ve bajo el título el aviso de que es demasiado largo
    Y el modal de la tarea conserva el título "Publicar la aplicación"

  Escenario: Un padre que ya no vale se explica y las tareas se vuelven a pedir
    Dado que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título | estado    | padre |
      | PC-1  | épica | Acceso | Por hacer |       |
    Y que el servidor rechaza la siguiente creación de una tarea con "parent_not_found"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y elige el padre "PC-1"
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces ve bajo el padre el aviso de que ya no vale
    Y las tareas se han pedido 2 veces

  Escenario: Si el tablero cambió mientras tanto, el modal se queda y el tablero se vuelve a pedir
    Dado que el servidor rechaza la siguiente creación de una tarea con "changed_meanwhile"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces el modal de la tarea avisa de que el tablero cambió mientras tanto
    Y el modal de la tarea conserva el título "Publicar la aplicación"
    Y el tablero se ha pedido 2 veces
    Y las tareas se han pedido 2 veces

  Escenario: Si el tablero se está preparando, el modal lo dice
    Dado que el servidor rechaza la siguiente creación de una tarea con "workflow_not_prepared"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces el modal de la tarea avisa de que el tablero se está preparando

  Escenario: Si a alguien le quitan el permiso de escribir, el modal se cierra y el proyecto se recarga
    Dado que el servidor rechaza la siguiente creación de una tarea con "not_allowed"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces el modal de la tarea se cierra
    Y el proyecto se vuelve a pedir

  Escenario: Sin respuesta, el modal se queda, no se reenvía y las tareas se vuelven a pedir
    Dado que el servidor no responde a la siguiente creación de una tarea
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces el modal de la tarea avisa de que no hubo respuesta
    Y se envió una sola petición para crear una tarea
    Y las tareas se han pedido 2 veces

  Escenario: Una respuesta que no se puede leer tampoco se reenvía y las tareas se vuelven a pedir
    Dado que el servidor rechaza la siguiente creación de una tarea con "unreadable_response"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces el modal de la tarea avisa de que algo falló
    Y se envió una sola petición para crear una tarea
    Y las tareas se han pedido 2 veces

  Escenario: Mientras se crea, «Crear» espera y no se envía dos veces
    Dado que el servidor tarda en responder la creación de tareas
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Y pulsa «Crear» en el modal de la tarea
    Entonces la tarea se está creando
    Y se envió una sola petición para crear una tarea

  Escenario: Cancelar el modal no crea nada
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y cancela el modal de la tarea
    Entonces el modal de la tarea se cierra
    Y no se envía ninguna petición para crear una tarea

  # --- Lecturas que se cruzan con una creación (revisión del PR #44) ---

  Escenario: Una lectura de las tareas que llega tarde no quita la tarea recién creada
    Dado que el servidor tarda en responder la lectura de las tareas
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Y llegan las respuestas del servidor
    Entonces la columna "Por hacer" tiene la tarjeta "PC-1"

  Escenario: Con las tareas a la vista, una lectura anterior a la creación no la borra ni la repite
    Dado que el servidor rechaza la siguiente creación de una tarea con "changed_meanwhile"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y el servidor tarda en responder la lectura de las tareas
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Y pulsa «Crear» en el modal de la tarea
    Entonces la columna "Por hacer" tiene la tarjeta "PC-1"
    Cuando llegan las respuestas del servidor
    Entonces la columna "Por hacer" tiene la tarjeta "PC-1"

  Escenario: Pedir las tareas mientras ya se están leyendo vuelve a pedirlas
    Dado que el servidor rechaza la siguiente creación de una tarea con "changed_meanwhile"
    Y que el servidor no responde a la siguiente creación de una tarea
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y el servidor tarda en responder la lectura de las tareas
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Y pulsa «Crear» en el modal de la tarea
    Entonces las tareas se han pedido 3 veces
    Cuando llegan las respuestas del servidor
    Entonces la columna "Por hacer" tiene la tarjeta "PC-1"

  Escenario: Una tarea creada desde una página que se dejó aparece en el tablero abierto
    Dado que el servidor tarda en responder la creación de tareas
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Y pulsa la pestaña «Organización»
    Y abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Otra tarea"
    Y llegan las respuestas del servidor
    Entonces la columna "Por hacer" tiene la tarjeta "PC-1"
    Y el modal de la tarea conserva el título "Otra tarea"

  Escenario: Una tarea en un estado que el tablero aún no tiene vuelve a pedir el tablero
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y otra persona añade en el servidor la columna "Bandeja" por hacer delante de "Por hacer"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces ve el tablero con las columnas "Bandeja", "Por hacer", "En curso" y "Hecho"
    Y la columna "Bandeja" tiene la tarjeta "PC-1"
    Y el tablero se ha pedido 2 veces

  Escenario: Una lectura del tablero anterior al estado nuevo no deja la tarea sin columna
    Dado que el servidor rechaza la siguiente creación de una tarea con "changed_meanwhile"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y la lectura del tablero llega tarde con lo que el servidor tenía
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Y otra persona añade en el servidor la columna "Bandeja" por hacer delante de "Por hacer"
    Y pulsa «Crear» en el modal de la tarea
    Y llegan las respuestas del servidor
    Entonces ve el tablero con las columnas "Bandeja", "Por hacer", "En curso" y "Hecho"
    Y la columna "Bandeja" tiene la tarjeta "PC-1"

  Escenario: Un nombre rechazado mientras se espera no deja la tarea sin columna
    Dado que el servidor no responde a la siguiente lectura de las tareas
    Y que el servidor tarda en responder los cambios del flujo
    Y que el servidor rechaza el siguiente cambio del flujo con "status_name_taken"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y otra persona añade en el servidor la columna "Bandeja" por hacer delante de "Por hacer"
    Y otra persona crea en el servidor la tarea "PC-1" en la columna "Bandeja"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "Hecho" como nuevo nombre
    Y guarda el nombre
    Y pulsa «Volver a intentar» en el aviso de las tareas
    Y llegan las respuestas del servidor
    Entonces ve el tablero con las columnas "Bandeja", "Por hacer", "En curso" y "Hecho"
    Y la columna "Bandeja" tiene la tarjeta "PC-1"

  Escenario: Si no llega el tablero con la columna nueva, se avisa y se puede reintentar
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y otra persona añade en el servidor la columna "Bandeja" por hacer delante de "Por hacer"
    Y el servidor no responde a la siguiente lectura del tablero
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces ve el aviso de que hay tareas en una columna que todavía no ve
    Y el tablero ofrece volver a pedirse
    Cuando pulsa «Reintentar»
    Entonces ve el tablero con las columnas "Bandeja", "Por hacer", "En curso" y "Hecho"
    Y la columna "Bandeja" tiene la tarjeta "PC-1"
    Y no ve ningún aviso en el tablero

  Escenario: Si la tarea deja la columna que no se veía, el aviso se va y el tablero se puede cambiar
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y otra persona añade en el servidor la columna "Bandeja" por hacer delante de "Por hacer"
    Y el servidor no responde a la siguiente lectura del tablero
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces ve el aviso de que hay tareas en una columna que todavía no ve
    Cuando otra persona mueve en el servidor la tarea "PC-1" a la columna "Por hacer"
    Y el servidor rechaza la siguiente creación de una tarea con "parent_not_found"
    Y pulsa «Nueva tarea»
    Y escribe el título "Otra tarea"
    Y pulsa «Crear» en el modal de la tarea
    Entonces no ve ningún aviso en el tablero
    Y el tablero deja cambiarlo

  Escenario: Al crear una tarea en una columna que no se ve, se avisa aunque falle la lectura de las tareas
    Dado que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título | estado    | padre |
      | PC-1  | épica | Acceso | Por hacer |       |
    Y que el servidor rechaza la siguiente creación de una tarea con "changed_meanwhile"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y el servidor tarda en responder la lectura de las tareas
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Y otra persona añade en el servidor la columna "Bandeja" por hacer delante de "Por hacer"
    Y el servidor no responde a la siguiente lectura del tablero
    Y el servidor no responde a la siguiente lectura de las tareas
    Y pulsa «Crear» en el modal de la tarea
    Y llegan las respuestas del servidor
    Entonces ve el aviso de que hay tareas en una columna que todavía no ve
    Y el tablero ofrece volver a pedirse

  Escenario: Si el tablero quedó desactualizado por otra causa, quitar el aviso de la columna no lo desbloquea
    Dado que el servidor no responde a la siguiente lectura de las tareas
    Y que el servidor tarda en responder los cambios del flujo
    Y que el servidor rechaza el siguiente cambio del flujo con "changed_meanwhile"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y otra persona añade en el servidor la columna "Bandeja" por hacer delante de "Por hacer"
    Y otra persona crea en el servidor la tarea "PC-1" en la columna "Bandeja"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "Haciendo" como nuevo nombre
    Y guarda el nombre
    Y pulsa «Volver a intentar» en el aviso de las tareas
    Y otra persona mueve en el servidor la tarea "PC-1" a la columna "Por hacer"
    Y el servidor no responde a la siguiente lectura del tablero
    Y llegan las respuestas del servidor
    Entonces ve el aviso de que alguien cambió el tablero mientras tanto
    Y el tablero espera su lectura y no deja cambiarlo
