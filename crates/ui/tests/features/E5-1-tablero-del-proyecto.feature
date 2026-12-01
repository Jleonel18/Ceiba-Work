# language: es
@E5-1 @E13-3
Característica: Configurar el flujo desde el tablero del proyecto
  Como admin del proyecto
  quiero definir los estados del flujo, cada uno con su grupo (por hacer,
  en curso, hecho), y marcar cuál es el estado «hecho» por defecto,
  directamente sobre el tablero.

  El tablero es la primera pestaña del proyecto y cada estado es una
  columna (docs/mockups/proyecto-flujo.html, D39). El admin del proyecto
  configura cada columna desde su cabecera y su menú, la mueve arrastrándola
  (o desde el menú, con el teclado) y añade estados con la última columna.
  Quien no es admin ve el mismo tablero sin controles. La interfaz solo
  comprueba que el nombre no esté vacío; las demás reglas viven en el
  dominio, y la interfaz pone las palabras de cada código de error de la
  API (D38). Que la pantalla funcione bien en el teléfono y en el ordenador
  lo comprueba la prueba en el navegador de D39, no estos escenarios.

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

  Escenario: Al abrir un proyecto se ve su tablero
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces ve la pestaña «Tablero» del proyecto
    Y ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
    Y la columna "Por hacer" es del grupo por hacer
    Y la columna "En curso" es del grupo en curso
    Y la columna "Hecho" es del grupo hecho
    Y la columna "Hecho" lleva la marca de hecho por defecto

  Escenario: Desde el tablero se pasa a los miembros y se vuelve
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Entonces ve la pestaña «Miembros» del proyecto
    Cuando pulsa la pestaña «Tablero»
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"

  Esquema del escenario: Quien no es admin ve el tablero sin poder configurarlo
    Dado que "<usuario>" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
    Y no puede mover, renombrar ni quitar columnas
    Y no ve la columna «Añadir estado»

    Ejemplos:
      | usuario |
      | pedro.r |
      | sofia.g |

  Escenario: Si el tablero todavía se está preparando, lo vuelve a pedir solo
    Dado que el flujo del proyecto "PC" todavía no está preparado
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces ve el aviso de que el tablero se está preparando
    Cuando el flujo del proyecto "PC" ya está preparado
    Y pasa un momento
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
    Y no ve ningún aviso en el tablero

  # --- Añadir una columna ---

  Escenario: El admin añade un estado desde la última columna
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Añadir estado»
    Entonces ve el formulario del estado nuevo con el grupo en curso elegido
    Cuando escribe el nombre "En revisión" para el estado nuevo
    Y pulsa «Añadir» en el estado nuevo
    Entonces se pide añadir el estado "En revisión" en el grupo en curso
    Y ve el tablero con las columnas "Por hacer", "En curso", "Hecho" y "En revisión"
    Y el formulario del estado nuevo sigue abierto y vacío, para añadir otro

  Escenario: El grupo del estado nuevo se elige en el formulario
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Añadir estado»
    Y escribe el nombre "Publicado" para el estado nuevo
    Y elige el grupo hecho para el estado nuevo
    Y pulsa «Añadir» en el estado nuevo
    Entonces la columna "Publicado" es del grupo hecho

  Escenario: Cerrar el formulario del estado nuevo no añade nada
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Añadir estado»
    Y escribe el nombre "En revisión" para el estado nuevo
    Y cancela el estado nuevo
    Entonces ve la columna «Añadir estado» cerrada
    Y no se envía ninguna petición para cambiar el flujo

  Escenario: Un nombre vacío se marca sin preguntar al servidor
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Añadir estado»
    Y escribe el nombre "   " para el estado nuevo
    Y pulsa «Añadir» en el estado nuevo
    Entonces ve bajo el nombre del estado nuevo el aviso de que falta
    Y no se envía ninguna petición para cambiar el flujo

  Esquema del escenario: Lo que el servidor rechaza se explica bajo el nombre
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "<código>"
    Cuando abre el proyecto "PC"
    Y pulsa «Añadir estado»
    Y escribe el nombre "<nombre>" para el estado nuevo
    Y pulsa «Añadir» en el estado nuevo
    Entonces ve bajo el nombre del estado nuevo el aviso de <aviso>
    Y el formulario del estado nuevo conserva el nombre "<nombre>"

    Ejemplos:
      | nombre | código               | aviso                               |
      | hecho  | status_name_taken    | que ya hay un estado con ese nombre |
      | Largo  | status_name_too_long | que el nombre es demasiado largo    |

  Escenario: Mientras se añade, el botón espera y no se envía dos veces
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor tarda en responder los cambios del flujo
    Cuando abre el proyecto "PC"
    Y pulsa «Añadir estado»
    Y escribe el nombre "En revisión" para el estado nuevo
    Y pulsa «Añadir» en el estado nuevo
    Y pulsa «Añadir» en el estado nuevo
    Entonces el estado nuevo se está añadiendo
    Y se envió una sola petición para cambiar el flujo

  # --- Renombrar ---

  Escenario: El admin renombra una columna en su cabecera
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Entonces la cabecera de la columna "En curso" muestra su nombre para editarlo
    Cuando escribe "Haciendo" como nuevo nombre
    Y guarda el nombre
    Entonces se pide renombrar "En curso" a "Haciendo"
    Y ve el tablero con las columnas "Por hacer", "Haciendo" y "Hecho"

  Escenario: Cancelar el nombre deja la columna como estaba
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "Haciendo" como nuevo nombre
    Y cancela el nombre
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
    Y no se envía ninguna petición para cambiar el flujo

  Escenario: Guardar el mismo nombre no pregunta al servidor
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y guarda el nombre
    Entonces la cabecera de la columna "En curso" ya no está en edición
    Y no se envía ninguna petición para cambiar el flujo

  Escenario: Un nombre repetido se explica en la cabecera
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "status_name_taken"
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "hecho" como nuevo nombre
    Y guarda el nombre
    Entonces la cabecera de la columna "En curso" sigue en edición con el aviso de que ya hay un estado con ese nombre

  # --- Mover ---

  Escenario: El admin arrastra una columna a otro sitio
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces ve el tablero con las columnas "Por hacer", "Hecho" y "En curso"
    Y se pide ordenar las columnas así: "Por hacer", "Hecho", "En curso"

  Escenario: Soltar una columna en su mismo sitio no pregunta al servidor
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y arrastra la columna "En curso" antes de "Hecho"
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
    Y no se envía ninguna petición para cambiar el flujo

  Escenario: Con el teclado, la columna se mueve desde su menú
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Mover a la derecha» en el menú de la columna "Por hacer"
    Entonces ve el tablero con las columnas "En curso", "Por hacer" y "Hecho"
    Y se pide ordenar las columnas así: "En curso", "Por hacer", "Hecho"

  Escenario: La primera columna no se mueve a la izquierda ni la última a la derecha
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre el menú de la columna "Por hacer"
    Entonces «Mover a la izquierda» no está disponible
    Cuando abre el menú de la columna "Hecho"
    Entonces «Mover a la derecha» no está disponible

  Escenario: Si el servidor rechaza el nuevo orden, las columnas vuelven a su sitio
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "changed_meanwhile"
    Cuando abre el proyecto "PC"
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
    Y ve el aviso de que alguien cambió el tablero mientras tanto
    Y el tablero se vuelve a pedir

  # --- Grupo y estado hecho por defecto ---

  Escenario: El admin cambia el grupo de una columna desde su menú
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el flujo del proyecto "PC" también tiene la columna "En revisión" del grupo en curso
    Cuando abre el proyecto "PC"
    Y elige el grupo hecho en el menú de la columna "En revisión"
    Entonces se pide pasar "En revisión" al grupo hecho
    Y la columna "En revisión" es del grupo hecho

  Escenario: No se deja un grupo sin columnas
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "status_group_left_empty"
    Cuando abre el proyecto "PC"
    Y elige el grupo hecho en el menú de la columna "Por hacer"
    Entonces ve el aviso de que el grupo se quedaría sin columnas
    Y la columna "Por hacer" es del grupo por hacer

  Escenario: Solo las columnas del grupo hecho ofrecen ser el hecho por defecto
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el flujo del proyecto "PC" también tiene la columna "Publicado" del grupo hecho
    Cuando abre el proyecto "PC"
    Y abre el menú de la columna "En curso"
    Entonces no ve «Marcar como hecho por defecto» en el menú
    Cuando abre el menú de la columna "Publicado"
    Entonces ve «Marcar como hecho por defecto» en el menú

  Escenario: El admin marca otra columna como hecho por defecto
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el flujo del proyecto "PC" también tiene la columna "Publicado" del grupo hecho
    Cuando abre el proyecto "PC"
    Y elige «Marcar como hecho por defecto» en el menú de la columna "Publicado"
    Entonces se pide marcar "Publicado" como hecho por defecto
    Y la columna "Publicado" lleva la marca de hecho por defecto
    Y la columna "Hecho" no lleva la marca de hecho por defecto

  # --- Quitar ---

  Escenario: El admin quita una columna después de confirmarlo
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el flujo del proyecto "PC" también tiene la columna "En revisión" del grupo en curso
    Cuando abre el proyecto "PC"
    Y elige «Quitar» en el menú de la columna "En revisión"
    Entonces ve el modal para quitar la columna "En revisión"
    Cuando confirma quitarla
    Entonces se pide quitar "En revisión"
    Y el modal se cierra
    Y ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"

  Escenario: Cancelar en el modal no quita la columna
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el flujo del proyecto "PC" también tiene la columna "En revisión" del grupo en curso
    Cuando abre el proyecto "PC"
    Y elige «Quitar» en el menú de la columna "En revisión"
    Y cancela el modal
    Entonces ve el tablero con las columnas "Por hacer", "En curso", "Hecho" y "En revisión"
    Y no se envía ninguna petición para cambiar el flujo

  Escenario: La columna hecho por defecto no ofrece quitarse
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre el menú de la columna "Hecho"
    Entonces «Quitar» no está disponible porque es el estado hecho por defecto

  Escenario: Quitar la única columna de un grupo se explica
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "status_group_left_empty"
    Cuando abre el proyecto "PC"
    Y elige «Quitar» en el menú de la columna "Por hacer"
    Y confirma quitarla
    Entonces el modal se cierra
    Y ve el aviso de que el grupo se quedaría sin columnas
    Y ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"

  # --- Cuando algo cambia por debajo ---

  @E3-3
  Escenario: Si a alguien le quitan el papel de admin, el tablero se recarga sin controles
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "not_allowed"
    Cuando abre el proyecto "PC"
    Y pulsa «Añadir estado»
    Y escribe el nombre "En revisión" para el estado nuevo
    Y pulsa «Añadir» en el estado nuevo
    Entonces ve el aviso de que su papel ya no le deja hacer esto
    Y el proyecto se vuelve a pedir

  Escenario: Si el servidor no responde, el tablero queda como estaba
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
    Y ve el aviso de que no pudo hablar con el servidor

  Escenario: Si la respuesta se pierde, el tablero se vuelve a pedir y muestra lo que sí se guardó
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que se pierde la respuesta al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces el tablero se vuelve a pedir
    Y ve el tablero con las columnas "Por hacer", "Hecho" y "En curso"
    Y no ve ningún aviso en el tablero

  Escenario: Si el servidor sigue sin responder, el aviso se queda y el tablero se puede volver a pedir
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que se pierde la respuesta al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y el servidor no responde a la siguiente lectura del tablero
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces ve el aviso de que no pudo hablar con el servidor
    Y ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
    Cuando pulsa «Reintentar»
    Entonces ve el tablero con las columnas "Por hacer", "Hecho" y "En curso"

  Escenario: Si la nueva lectura tras un cambio ajeno también falla, el tablero se puede volver a pedir
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "changed_meanwhile"
    Cuando abre el proyecto "PC"
    Y el servidor no responde a la siguiente lectura del tablero
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces ve el aviso de que alguien cambió el tablero mientras tanto
    Y ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
    Y el tablero se ha pedido 2 veces
    Y el tablero ofrece volver a pedirse
    Cuando otra persona mueve en el servidor la columna "Hecho" antes de "Por hacer"
    Y pulsa «Reintentar»
    Entonces el tablero se ha pedido 3 veces
    Y ve el tablero con las columnas "Hecho", "Por hacer" y "En curso"
    Y el tablero ya no ofrece volver a pedirse
    Y se envió una sola petición para cambiar el flujo
    Cuando arrastra la columna "En curso" antes de "Hecho"
    Entonces se enviaron 2 peticiones para cambiar el flujo
    Y ve el tablero con las columnas "En curso", "Hecho" y "Por hacer"

  Escenario: Si la lectura tras un cambio ajeno falla, no se acepta otro cambio hasta releer
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "changed_meanwhile"
    Cuando abre el proyecto "PC"
    Y el servidor no responde a la siguiente lectura del tablero
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces el tablero ofrece volver a pedirse
    Cuando arrastra la columna "En curso" antes de "Por hacer"
    Entonces se envió una sola petición para cambiar el flujo
    Cuando pulsa «Reintentar»
    Entonces el tablero ya no ofrece volver a pedirse
    Cuando arrastra la columna "En curso" antes de "Por hacer"
    Entonces se enviaron 2 peticiones para cambiar el flujo

  Escenario: Si la respuesta se pierde y la lectura funciona, el aviso desaparece sin pedir otra lectura
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que se pierde la respuesta al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces no ve ningún aviso en el tablero
    Y ve el tablero con las columnas "Por hacer", "Hecho" y "En curso"
    Y el tablero ya no ofrece volver a pedirse
    Cuando pulsa «Reintentar»
    Entonces el tablero se ha pedido 2 veces

  Escenario: Si la lectura no muestra el cambio sin respuesta, el aviso se queda aunque otra persona cambiara otra cosa
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y el servidor no responde a la siguiente lectura del tablero
    Y arrastra la columna "Hecho" antes de "En curso"
    Y otra persona renombra en el servidor la columna "Hecho" como "Terminado"
    Y pulsa «Reintentar»
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Terminado"
    Y ve el aviso de que no pudo hablar con el servidor

  Escenario: Si la respuesta de un cambio de nombre se pierde, el tablero muestra el nombre guardado
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que se pierde la respuesta al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "Haciendo" como nuevo nombre
    Y guarda el nombre
    Entonces no ve ningún aviso en el tablero
    Y ve el tablero con las columnas "Por hacer", "Haciendo" y "Hecho"
    Y se envió una sola petición para cambiar el flujo

  Escenario: Si la respuesta de un nombre con espacios se pierde, se reconoce el nombre guardado sin ellos
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que se pierde la respuesta al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "  Haciendo  " como nuevo nombre
    Y guarda el nombre
    Entonces no ve ningún aviso en el tablero
    Y ve el tablero con las columnas "Por hacer", "Haciendo" y "Hecho"

  Escenario: Si otra persona renombra una columna y el cambio propio se rechaza, se ve su nombre
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "changed_meanwhile"
    Cuando abre el proyecto "PC"
    Y otra persona renombra en el servidor la columna "En curso" como "Haciendo"
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces ve el aviso de que alguien cambió el tablero mientras tanto
    Y ve el tablero con las columnas "Por hacer", "Haciendo" y "Hecho"

  Escenario: Mientras el tablero se relee, no se confirma quitar una columna
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el flujo del proyecto "PC" también tiene la columna "En revisión" del grupo en curso
    Y que el servidor rechaza el siguiente cambio del flujo con "changed_meanwhile"
    Cuando abre el proyecto "PC"
    Y elige «Quitar» en el menú de la columna "En revisión"
    Y el servidor tarda en responder la lectura del tablero
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces el tablero espera su lectura y no deja cambiarlo
    Cuando confirma quitarla
    Entonces se envió una sola petición para cambiar el flujo

  Escenario: Si la lectura tras un cambio ajeno falla, no se confirma quitar una columna
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el flujo del proyecto "PC" también tiene la columna "En revisión" del grupo en curso
    Y que el servidor rechaza el siguiente cambio del flujo con "changed_meanwhile"
    Cuando abre el proyecto "PC"
    Y elige «Quitar» en el menú de la columna "En revisión"
    Y el servidor no responde a la siguiente lectura del tablero
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces ve el aviso de que alguien cambió el tablero mientras tanto
    Cuando confirma quitarla
    Entonces se envió una sola petición para cambiar el flujo

  Escenario: Mientras el tablero se vuelve a pedir, no se acepta otro cambio
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "changed_meanwhile"
    Cuando abre el proyecto "PC"
    Y el servidor tarda en responder la lectura del tablero
    Y arrastra la columna "Hecho" antes de "En curso"
    Entonces ve el aviso de que alguien cambió el tablero mientras tanto
    Y el tablero espera su lectura y no deja cambiarlo
    Cuando arrastra la columna "En curso" antes de "Por hacer"
    Entonces se envió una sola petición para cambiar el flujo
    Cuando llega la respuesta
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"

  Escenario: Al cambiar de pestaña, el modal de quitar una columna no se queda pendiente
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el flujo del proyecto "PC" también tiene la columna "En revisión" del grupo en curso
    Cuando abre el proyecto "PC"
    Y elige «Quitar» en el menú de la columna "En revisión"
    Y pulsa la pestaña «Miembros»
    Y pulsa «Quitar» en la fila de "pedro.r"
    Y confirma quitarlo
    Entonces ve el aviso de que quitó a "pedro.r" del proyecto
    Y no se envía ninguna petición para cambiar el flujo

  Escenario: Si se sale del proyecto mientras se renombra, el tablero al volver muestra el nombre nuevo
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor tarda en responder los cambios del flujo
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "Haciendo" como nuevo nombre
    Y guarda el nombre
    Y vuelve a Mis proyectos
    Y abre el proyecto "PC"
    Y llega la respuesta
    Entonces ve el tablero con las columnas "Por hacer", "Haciendo" y "Hecho"

  Escenario: Si ni el tablero ni los miembros se cargan, «Reintentar» en «Miembros» pide los miembros
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor no responde a la siguiente lectura del tablero
    Y que el servidor no responde a la siguiente lectura de los miembros del proyecto
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y pulsa «Reintentar»
    Entonces ve estos miembros del proyecto:
      | usuario | papel        |
      | lucia.m | admin        |
      | pedro.r | miembro      |
      | sofia.g | solo lectura |

  Escenario: Si ni el tablero ni los miembros se cargan, «Reintentar» en «Tablero» pide el tablero
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor no responde a la siguiente lectura del tablero
    Y que el servidor no responde a la siguiente lectura de los miembros del proyecto
    Cuando abre el proyecto "PC"
    Y pulsa «Reintentar»
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"
