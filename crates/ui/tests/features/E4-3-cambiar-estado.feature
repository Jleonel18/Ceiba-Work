# language: es
@E4-3 @E13-3
Característica: Cambiar el estado de una tarea desde su panel
  Como miembro del proyecto
  quiero cambiar el estado de una tarea desde su panel.

  En el panel de la tarea (D45), quien puede escribir ve un selector con los
  estados del flujo, sin los que se están retirando, que guarda al elegir,
  sin pasar por «Editar» (D47). El origen es el estado que el panel muestra.
  Tras guardar, la tarjeta pasa a su columna sin leer el tablero. Si otra
  persona la movió entretanto, el panel avisa y las tareas se leen otra vez;
  no se reenvía solo. Arrastrar tarjetas es de E5-4.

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

  Escenario: El panel ofrece los estados del flujo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces el panel ofrece mover la tarea a "Por hacer", "En curso" y "Hecho"

  Escenario: Elegir un estado mueve la tarea y la tarjeta cambia de columna
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el estado "En curso" en el panel
    Entonces se pide mover la tarea "PC-1" de "Por hacer" a "En curso"
    Y la tarjeta "PC-1" está en la columna "En curso"
    Y las tareas se han pedido una sola vez

  Escenario: Elegir el estado en el que ya está no envía nada
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el estado "Por hacer" en el panel
    Entonces no se envía ninguna petición para mover una tarea

  Escenario: No se ofrece un estado que se está retirando
    Dado que el estado "En curso" del proyecto "PC" se está retirando
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces el panel ofrece mover la tarea a "Por hacer" y "Hecho"

  Escenario: Si otra persona la movió entretanto, el panel avisa y lee las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y otra persona mueve en el servidor la tarea "PC-1" a "Hecho"
    Y elige el estado "En curso" en el panel
    Entonces el panel avisa de que alguien movió la tarea
    Y las tareas se han pedido 2 veces
    Y la tarjeta "PC-1" está en la columna "Hecho"

  Escenario: Una lectura más reciente no se pierde con la respuesta del movimiento
    # La respuesta del movimiento trae la revisión 2; una lectura que llegó
    # antes ya trajo la 3, con el cambio de otra persona.
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la respuesta del siguiente movimiento de una tarea llega tarde
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el estado "En curso" en el panel
    Y otra persona cambia en el servidor la prioridad de la tarea "PC-1" a "alta"
    Y pulsa «Volver a intentar» en el aviso de las tareas
    Y llega la respuesta
    Entonces el panel muestra la tarea con el título "Publicar la aplicación" en la revisión 3
    Y la tarjeta "PC-1" está en la columna "En curso"

  Escenario: Con el panel reabierto, un movimiento rechazado también lee las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el estado "En curso" en el panel
    Y cierra el panel de la tarea
    Y abre la tarea "PC-1"
    Y otra persona mueve en el servidor la tarea "PC-1" a "Hecho"
    Y llega la respuesta
    Entonces las tareas se han pedido 2 veces
    Y la tarjeta "PC-1" está en la columna "Hecho"

  Escenario: Si el estado se empezó a retirar, el panel avisa y lee el tablero
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente movimiento de una tarea con "status_retiring"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el estado "En curso" en el panel
    Entonces el panel avisa de que ese estado ya no está disponible
    Y las tareas se han pedido 2 veces
    Y la tarjeta "PC-1" está en la columna "Por hacer"

  Escenario: Si no hay respuesta, el panel no reenvía el movimiento
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente movimiento de una tarea
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el estado "En curso" en el panel
    Entonces el panel avisa de que no sabemos si se movió
    Y las tareas se han pedido 2 veces
    Y se envió una sola petición para mover una tarea
    Y la tarjeta "PC-1" está en la columna "En curso"

  Escenario: Si ya no puede escribir, el panel se cierra y se pide el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente movimiento de una tarea con "not_allowed"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el estado "En curso" en el panel
    Entonces el panel de la tarea está cerrado
    Y el proyecto se ha pedido 2 veces

  Escenario: Quien solo lee no mueve
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces el panel no ofrece mover la tarea
