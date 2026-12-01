# language: es
@E6-2 @E13-3
Característica: Planificar tareas en sprints desde el tablero
  Como miembro del proyecto
  quiero poner cada tarea en un sprint desde su panel, y ver en el tablero
  las tareas del sprint activo o todas.

  El tablero lee los sprints del proyecto junto con el flujo y las tareas
  (D55). Con un sprint activo, empieza mostrando solo sus tareas, y las
  subtareas de ellas, que están donde está su padre; «Todas» muestra también
  las del backlog y las de otros sprints. Sin sprint activo muestra todas y
  no ofrece elegir. Cada tarjeta dice en qué sprint está.

  El sprint se edita con los demás campos de la tarea (E4-2): el formulario
  ofrece los sprints planificados y el activo, y «Backlog» para dejarla sin
  sprint. Una épica y una subtarea no tienen sprint propio, así que su
  formulario no lo ofrece.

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
      | clave | tipo     | título                 | estado    | padre |
      | PC-1  | épica    | Acceso                 | Por hacer |       |
      | PC-2  | tarea    | Publicar la aplicación | Por hacer | PC-1  |
      | PC-3  | subtarea | Firmar el paquete      | Por hacer | PC-2  |
      | PC-4  | tarea    | Revisar los textos     | Por hacer |       |
    Y que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Y que el proyecto "PC" tiene un sprint planificado llamado "Sprint 2"
    Y que en el proyecto "PC" la tarea "PC-2" está en el sprint "Sprint 1"

  Escenario: Con un sprint activo el tablero muestra sus tareas y sus subtareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces el tablero muestra el sprint activo "Sprint 1"
    Y la columna "Por hacer" tiene las tarjetas "PC-2" y "PC-3"

  Escenario: «Todas» muestra también las tareas del backlog
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige ver todas las tareas en el tablero
    Entonces la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2", "PC-3" y "PC-4"

  Escenario: Volver al sprint activo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige ver todas las tareas en el tablero
    Y elige ver el sprint activo en el tablero
    Entonces la columna "Por hacer" tiene las tarjetas "PC-2" y "PC-3"

  Escenario: Sin sprint activo el tablero muestra todas las tareas
    Dado que el sprint "Sprint 1" del proyecto "PC" ya no está activo
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces el tablero no tiene sprint activo
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2", "PC-3" y "PC-4"

  Escenario: Cada tarjeta dice en qué sprint está
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces la tarjeta "PC-2" está en el sprint "Sprint 1"
    Y la tarjeta "PC-3" está en el sprint "Sprint 1"
    Y la tarjeta "PC-4" no tiene sprint

  Escenario: Planificar una tarea del backlog en el sprint activo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige ver todas las tareas en el tablero
    Y abre la tarea "PC-4"
    Y pulsa «Editar» en la tarea
    Entonces el formulario ofrece los sprints "Sprint 1" y "Sprint 2"
    Cuando elige el sprint "Sprint 1"
    Y pulsa «Guardar» en la tarea
    Y elige ver el sprint activo en el tablero
    Entonces se pide editar la tarea "PC-4" con el sprint "Sprint 1"
    Y la columna "Por hacer" tiene las tarjetas "PC-2", "PC-3" y "PC-4"

  Escenario: Sacar una tarea del sprint la deja en el backlog
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Editar» en la tarea
    Y elige el backlog como sprint
    Y pulsa «Guardar» en la tarea
    Entonces se pide editar la tarea "PC-2" sin sprint
    Y la columna "Por hacer" no tiene tarjetas

  Escenario: Una épica y una subtarea no ofrecen sprint
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces la tarea "PC-1" no lleva sprint propio
    Y la tarea "PC-3" no lleva sprint propio
    Y la tarea "PC-2" lleva sprint propio

  Escenario: Un sprint que se cerró mientras tanto ya no vale
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente edición de una tarea con "sprint_closed"
    Cuando abre el proyecto "PC"
    Y elige ver todas las tareas en el tablero
    Y abre la tarea "PC-4"
    Y pulsa «Editar» en la tarea
    Y elige el sprint "Sprint 2"
    Y pulsa «Guardar» en la tarea
    Entonces ve bajo el sprint el aviso de que ya no vale
    Y el formulario vuelve al sprint que la tarea tenía
    Y se vuelve a pedir la lista de sprints

  Escenario: Una tarea recién creada no se esconde detrás del sprint activo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Preparar la demo"
    Y pulsa «Crear» en el modal de la tarea
    Entonces el tablero muestra todas las tareas
    Y el tablero muestra la tarjeta "PC-5"

  Escenario: Sin la lista de sprints ninguna tarjeta se da por cerrada
    Dado que el servidor responde "internal" al pedir la lista de sprints
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces de la tarjeta "PC-2" no se dice en qué sprint está

  Escenario: Si falla volver a leer los sprints, se conserva la lista leída
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y el servidor responde "internal" al pedir la lista de sprints
    Y pulsa la pestaña «Sprints»
    Entonces la tarjeta "PC-2" está en el sprint "Sprint 1"
    Y el tablero muestra el sprint activo "Sprint 1"

