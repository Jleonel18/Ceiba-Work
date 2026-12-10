# language: es
@E4-2 @E13-3
Característica: Editar los campos de una tarea desde el tablero
  Como miembro del proyecto
  quiero abrir una tarea del tablero y editar su asignado, su prioridad, sus
  puntos, su épica, sus etiquetas y sus fechas.

  La tarjeta abre el panel de la tarea (E4-2): muestra sus campos y, para
  quien puede escribir en el proyecto, ofrece «Editar». La edición se envía
  con la revisión que se leyó; si la tarea cambió mientras tanto, el panel
  conserva lo escrito y las tareas se leen otra vez. Las reglas de los campos
  las responde la API (E4-2); la interfaz solo comprueba que el título no
  esté vacío, que una subtarea tenga padre y que los puntos sean un número.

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
      | clave | tipo     | título                    | estado    | padre |
      | PC-1  | épica    | Acceso                    | Por hacer |       |
      | PC-2  | tarea    | Publicar la aplicación    | Por hacer | PC-1  |
      | PC-3  | subtarea | Pantalla de acceso        | Por hacer | PC-2  |

  Escenario: Abrir una tarea muestra sus campos
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Entonces ve el panel de la tarea "PC-2" con el título "Publicar la aplicación"
    Y el panel ofrece editar

  Escenario: Un miembro edita todos los campos y se guardan
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Editar» en la tarea
    Y cambia el título a "Publicar la versión"
    Y elige la prioridad "alta"
    Y escribe en los puntos "5"
    Y elige la épica "PC-1"
    Y escribe en las etiquetas "backend, urgente"
    Y escribe el inicio "2026-12-01"
    Y escribe el vencimiento "2026-12-31"
    Y pulsa «Guardar» en la tarea
    Entonces se pide editar la tarea "PC-2" con prioridad "alta", 5 puntos, la épica "PC-1", las etiquetas "backend" y "urgente", inicio "2026-12-01" y vencimiento "2026-12-31"
    Y el panel muestra la tarea con el título "Publicar la versión" en la revisión 2
    Y el panel ya no está editando

  Escenario: Guardar sin cambiar nada no sube la revisión
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Editar» en la tarea
    Y pulsa «Guardar» en la tarea
    Entonces el panel muestra la tarea con el título "Publicar la aplicación" en la revisión 1
    Y el panel ya no está editando

  Escenario: Una épica no lleva puntos
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente edición de una tarea con "epic_with_points"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Editar» en la tarea
    Y escribe en los puntos "3"
    Y pulsa «Guardar» en la tarea
    Entonces ve bajo los puntos que una épica no lleva puntos
    Y el panel sigue abierto y editando

  Escenario: Si la tarea cambió mientras tanto, el panel conserva lo escrito
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente edición de una tarea con "changed_meanwhile"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Editar» en la tarea
    Y cambia el título a "Publicar la versión"
    Y pulsa «Guardar» en la tarea
    Entonces el panel avisa de que alguien cambió la tarea
    Y el panel conserva el título "Publicar la versión"
    Y las tareas se han pedido 2 veces

  Escenario: Una lectura de las tareas no cambia la revisión desde la que se edita
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la siguiente edición de una tarea no llega al servidor
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Editar» en la tarea
    Y cambia el título a "Publicar la versión"
    Y otra persona cambia en el servidor la prioridad de la tarea "PC-2" a "alta"
    Y pulsa «Guardar» en la tarea
    Entonces el panel avisa de que no sabemos si se guardó
    Y las tareas se han pedido 2 veces
    Cuando pulsa «Guardar» en la tarea
    Entonces la última edición se envió con la revisión 1
    Y el panel avisa de que alguien cambió la tarea
    Y en el servidor la tarea "PC-2" conserva la prioridad "alta"

  Escenario: Tras un cambio de otra persona, el formulario lo recoge y se guarda sin pisarlo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Editar» en la tarea
    Y cambia el título a "Publicar la versión"
    Y otra persona cambia en el servidor la prioridad de la tarea "PC-2" a "alta"
    Y pulsa «Guardar» en la tarea
    Entonces el panel avisa de que alguien cambió la tarea
    Y el panel conserva el título "Publicar la versión"
    Y el formulario muestra la prioridad "alta" en la revisión 2
    Cuando pulsa «Guardar» en la tarea
    Entonces la última edición se envió con la revisión 2
    Y el panel muestra la tarea con el título "Publicar la versión" en la revisión 3
    Y en el servidor la tarea "PC-2" conserva la prioridad "alta"

  Escenario: Si no hay respuesta, el panel no reenvía la edición
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde a la siguiente edición de una tarea
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Editar» en la tarea
    Y cambia el título a "Publicar la versión"
    Y pulsa «Guardar» en la tarea
    Entonces el panel avisa de que no sabemos si se guardó
    Y las tareas se han pedido 2 veces
    Y se envió una sola petición para editar la tarea

  Escenario: Una etiqueta con coma se rechaza
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente edición de una tarea con "label_invalid_character"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Editar» en la tarea
    Y escribe en las etiquetas "backend, urgente"
    Y pulsa «Guardar» en la tarea
    Entonces ve bajo las etiquetas que una etiqueta no puede llevar comas

  Escenario: Quien solo lee no edita
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Entonces el panel no ofrece editar
