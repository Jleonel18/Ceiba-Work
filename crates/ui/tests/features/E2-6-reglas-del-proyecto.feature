# language: es
@E2-6
Característica: Decidir las reglas de un proyecto desde la interfaz
  Como admin del proyecto
  quiero decidir las reglas del proyecto: sprints en paralelo, qué pasa con
  las subtareas al borrar una tarea y si se puede publicar una versión con
  tareas abiertas.

  «Reglas» está en la cabecera del proyecto, junto a «Editar proyecto». Con
  varios sprints activos, el tablero enseña uno a la vez y deja elegir cuál
  (D86).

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
      | Hecho     | hecho     |
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo     | título                 | estado    | padre |
      | PC-1  | tarea    | Publicar la aplicación | Por hacer |       |
      | PC-2  | subtarea | Firmar el paquete      | Por hacer | PC-1  |
      | PC-3  | tarea    | Escribir la guía       | Por hacer |       |
    Y que "lucia.m" ya inició sesión en el navegador

  Escenario: El admin cambia las reglas
    Cuando abre el proyecto "PC"
    Y pulsa «Reglas»
    Entonces el modal de reglas tiene sprints en paralelo "no", borrar con subtareas "sí" y publicar con tareas abiertas "sí"
    Cuando elige sprints en paralelo "sí", borrar con subtareas "no" y publicar con tareas abiertas "no"
    Y guarda las reglas
    Entonces el modal del proyecto se cierra
    Y el servidor tiene en el proyecto "PC" sprints en paralelo "sí", borrar con subtareas "no" y publicar con tareas abiertas "no"

  Escenario: Si alguien cambió el proyecto antes, se muestran las reglas de ahora
    Cuando abre el proyecto "PC"
    Y pulsa «Reglas»
    Y otro admin permite los sprints en paralelo en el proyecto "PC"
    Y guarda las reglas
    Entonces el modal de reglas avisa de que el proyecto cambió
    Y el modal de reglas tiene sprints en paralelo "sí", borrar con subtareas "sí" y publicar con tareas abiertas "sí"

  Escenario: Sin respuesta, el modal lo dice y deja reintentar
    Dado que el servidor no responde al siguiente cambio de reglas
    Cuando abre el proyecto "PC"
    Y pulsa «Reglas»
    Y guarda las reglas
    Entonces el modal de reglas avisa de que no se guardaron

  Escenario: Un miembro no cambia las reglas
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Reglas»
    Entonces no hay ningún modal del proyecto

  Escenario: La confirmación dice cuántas subtareas se eliminan
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Eliminar» en la tarea
    Entonces el panel avisa de que también se elimina 1 subtarea
    Cuando confirma la eliminación
    Entonces se pide eliminar la tarea "PC-1" con 1 subtarea
    Y el panel de la tarea está cerrado
    Y el tablero ya no tiene la tarjeta "PC-1"
    Y el tablero ya no tiene la tarjeta "PC-2"
    Y el tablero tiene la tarjeta "PC-3"

  Escenario: Si le añadieron una subtarea mientras tanto, no se elimina y se vuelve a contar
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Eliminar» en la tarea
    Y otra persona añade en el servidor la subtarea "PC-4" a "PC-1"
    Y confirma la eliminación
    Entonces el panel avisa de que la tarea tiene hijas
    Cuando pulsa «Eliminar» en la tarea
    Entonces el panel avisa de que también se eliminan 2 subtareas

  Escenario: Si las reglas lo impiden, el panel lo dice sin pedir nada
    Dado que el proyecto "PC" no deja borrar tareas con subtareas
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Eliminar» en la tarea
    Entonces el panel avisa de que la tarea tiene hijas
    Y no se envía ninguna petición para eliminar una tarea

  Escenario: Si otro admin quitó la regla mientras tanto, no se vuelve a ofrecer
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Eliminar» en la tarea
    Y otro admin impide borrar tareas con subtareas en el proyecto "PC"
    Y confirma la eliminación
    Entonces el panel avisa de que la tarea tiene hijas
    Cuando pulsa «Eliminar» en la tarea
    Entonces el panel avisa de que la tarea tiene hijas
    Y el panel no pide confirmar la eliminación

  Escenario: Si otro admin impidió publicar mientras tanto, ya no se pregunta a dónde va lo abierto
    Dado que el proyecto "PC" tiene la versión "1.0"
    Y que en el proyecto "PC" las tareas "PC-3" están en la versión "1.0"
    Y que abre la pestaña «Versiones» del proyecto "PC"
    Cuando pulsa «Publicar» en la versión "1.0"
    Y otro admin impide publicar con tareas abiertas en el proyecto "PC"
    Y confirma la publicación
    Entonces ve el aviso de que la versión tiene tareas abiertas
    Cuando pulsa «Publicar» en la versión "1.0"
    Entonces la confirmación de publicar no pregunta a dónde va lo abierto

  Escenario: Si las reglas lo impiden, publicar con tareas abiertas se rechaza y se explica
    Dado que el proyecto "PC" tiene la versión "1.0"
    Y que en el proyecto "PC" las tareas "PC-3" están en la versión "1.0"
    Y que el proyecto "PC" no deja publicar con tareas abiertas
    Y que abre la pestaña «Versiones» del proyecto "PC"
    Cuando pulsa «Publicar» en la versión "1.0"
    Entonces la confirmación de publicar no pregunta a dónde va lo abierto
    Cuando confirma la publicación
    Entonces ve el aviso de que la versión tiene tareas abiertas

  Escenario: Con dos sprints activos, el tablero deja elegir cuál enseña
    Dado que el proyecto "PC" permite sprints en paralelo
    Y que el proyecto "PC" tiene los sprints activos "Equipo A, Equipo B"
    Y que en el proyecto "PC" la tarea "PC-1" está en el sprint "Equipo A"
    Y que en el proyecto "PC" la tarea "PC-3" está en el sprint "Equipo B"
    Cuando abre el proyecto "PC"
    Entonces el tablero ofrece los sprints activos "Equipo A, Equipo B"
    Y el tablero enseña las tareas del sprint "Equipo A": "PC-1, PC-2"
    Cuando elige en el tablero el sprint "Equipo B"
    Entonces el tablero enseña las tareas del sprint "Equipo B": "PC-3"
