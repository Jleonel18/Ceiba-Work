# language: es
@E4-8 @E13-3
Característica: Eliminar una tarea desde su panel
  Como miembro del proyecto
  quiero eliminar una tarea desde su panel.

  En el panel de la tarea, quien puede eliminar ve «Eliminar» y una
  confirmación (D48). Al confirmar, el panel espera la respuesta; con 204 el
  panel se cierra y la tarjeta desaparece sin leer el tablero. Una tarea con
  hijas no se elimina, y el panel lo avisa. Sin respuesta, avisa de que no
  sabe si se eliminó, no la reenvía y vuelve a leer las tareas.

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
      | clave | tipo     | título                 | estado    | padre |
      | PC-1  | épica    | Acceso                 | Por hacer |       |
      | PC-2  | historia | Iniciar sesión         | Por hacer | PC-1  |
      | PC-3  | tarea    | Publicar la aplicación | Por hacer |       |

  Escenario: Eliminar pide confirmación y no envía nada hasta confirmar
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-3"
    Y pulsa «Eliminar» en la tarea
    Entonces el panel pide confirmar la eliminación
    Y no se envía ninguna petición para eliminar una tarea

  Escenario: Cancelar la confirmación no elimina nada
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-3"
    Y pulsa «Eliminar» en la tarea
    Y cancela la eliminación
    Entonces el panel ya no pide confirmar la eliminación
    Y no se envía ninguna petición para eliminar una tarea

  Escenario: Al confirmar, el panel se cierra y la tarjeta desaparece
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-3"
    Y pulsa «Eliminar» en la tarea
    Y confirma la eliminación
    Entonces se pide eliminar la tarea "PC-3"
    Y el panel de la tarea está cerrado
    Y el tablero ya no tiene la tarjeta "PC-3"
    Y las tareas se han pedido una sola vez

  Escenario: Una tarea con hijas no se elimina y el panel lo avisa
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Eliminar» en la tarea
    Y confirma la eliminación
    Entonces el panel avisa de que la tarea tiene hijas
    Y el tablero tiene la tarjeta "PC-1"

  Escenario: Si no hay respuesta, el panel no reenvía la eliminación
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde a la siguiente eliminación de una tarea
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-3"
    Y pulsa «Eliminar» en la tarea
    Y confirma la eliminación
    Entonces el panel avisa de que no sabemos si se eliminó
    Y las tareas se han pedido 2 veces
    Y se envió una sola petición para eliminar una tarea
    Y el tablero ya no tiene la tarjeta "PC-3"

  Escenario: Si otra persona ya la eliminó, el panel se cierra y lee las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente eliminación de una tarea con "issue_not_found"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-3"
    Y pulsa «Eliminar» en la tarea
    Y confirma la eliminación
    Entonces el panel de la tarea está cerrado
    Y las tareas se han pedido 2 veces

  Escenario: Con el proyecto abierto de nuevo, una eliminación que llega tarde también lee las tareas
    # Otra persona eliminó la tarea antes de que llegara esta petición: la
    # respuesta es issue_not_found, y el tablero abierto ahora la mostraba.
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-3"
    Y pulsa «Eliminar» en la tarea
    Y confirma la eliminación
    Y vuelve a Mis proyectos
    Y abre el proyecto "PC"
    Y otra persona elimina en el servidor la tarea "PC-3"
    Y llega la respuesta
    Entonces el tablero ya no tiene la tarjeta "PC-3"

  Escenario: Si ya no puede eliminar, el panel se cierra y se pide el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente eliminación de una tarea con "not_allowed"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-3"
    Y pulsa «Eliminar» en la tarea
    Y confirma la eliminación
    Entonces el panel de la tarea está cerrado
    Y el proyecto se ha pedido 2 veces

  Escenario: Quien solo lee no elimina
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-3"
    Y pulsa «Eliminar» en la tarea
    Entonces el panel no pide confirmar la eliminación
