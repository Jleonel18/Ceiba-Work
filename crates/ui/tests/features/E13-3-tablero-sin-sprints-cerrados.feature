# language: es
@E13-3
Característica: El tablero no muestra las tareas de los sprints cerrados
  Como miembro del proyecto
  quiero que el tablero no se llene, sprint tras sprint, de las tareas que
  ya se terminaron en sprints cerrados.

  El tablero sigue la regla del backlog (D57.2): con «Sprint activo», con
  «Todas» o sin sprint activo, no muestra las tareas que están en un sprint
  cerrado, ni las subtareas de ellas, que están donde está su padre (D55).
  La lista de sprints solo trae los planificados y el activo (D52). Un sprint
  se sabe cerrado cuando una lista que lo tenía deja de tenerlo, o cuando una
  lista pedida después de leer las tareas no lo tiene; uno que la lista no
  tiene porque se creó después de leerla no esconde sus tareas, y el tablero
  vuelve a leer la lista. Mientras la lista no se ha leído no se esconde
  ninguna tarea (D58). Lo terminado en un sprint se queda en él al cerrarlo
  (D56) y deja de verse; lo pendiente se ve en su sitio nuevo en cuanto el
  servidor lo mueve, aunque tarde, y una subtarea nueva no puede colgar de
  una tarea de un sprint cerrado.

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
      | PC-4  | tarea    | Revisar los textos     | Hecho     |       |
      | PC-5  | tarea    | Preparar la demo       | Por hacer |       |
    Y que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Y que el proyecto "PC" tiene un sprint planificado llamado "Sprint 2"
    Y que en el proyecto "PC" la tarea "PC-2" está en el sprint "Sprint 1"
    Y que en el proyecto "PC" la tarea "PC-4" está en el sprint "Sprint 1"

  Escenario: «Todas» no muestra las tareas de un sprint cerrado
    Dado que en el proyecto "PC" la tarea "PC-5" está en un sprint cerrado
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige ver todas las tareas en el tablero
    Entonces la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2" y "PC-3"
    Y la columna "Hecho" tiene la tarjeta "PC-4"

  Escenario: Sin sprint activo tampoco se muestran
    Dado que el sprint "Sprint 1" del proyecto "PC" ya no está activo
    Y que en el proyecto "PC" la tarea "PC-4" está en un sprint cerrado
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces el tablero no tiene sprint activo
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2", "PC-3" y "PC-5"
    Y la columna "Hecho" no tiene tarjetas

  Escenario: Las subtareas de una tarea de un sprint cerrado tampoco se muestran
    Dado que en el proyecto "PC" la tarea "PC-2" está en un sprint cerrado
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige ver todas las tareas en el tablero
    Entonces la columna "Por hacer" tiene las tarjetas "PC-1" y "PC-5"

  Escenario: Sin la lista de sprints no se esconde ninguna tarea
    Dado que en el proyecto "PC" la tarea "PC-5" está en un sprint cerrado
    Y que el servidor responde "internal" al pedir la lista de sprints
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces el tablero no tiene sprint activo
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2", "PC-3" y "PC-5"

  Escenario: Al cerrar el sprint, lo terminado deja de verse y lo pendiente sigue a la vista
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Sprints»
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y elige llevar lo pendiente a "Sprint 2"
    Y confirma «Cerrar sprint»
    Entonces el tablero no tiene sprint activo
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2", "PC-3" y "PC-5"
    Y la columna "Hecho" no tiene tarjetas

  Escenario: Lo pendiente vuelve a verse cuando el servidor lo mueve
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor mueve lo pendiente de un sprint cerrado después de 2 lecturas de las tareas
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Sprints»
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y elige llevar lo pendiente a "Sprint 2"
    Y confirma «Cerrar sprint»
    Entonces la columna "Por hacer" tiene las tarjetas "PC-1" y "PC-5"
    Cuando pasa un momento
    Y pasa un momento
    Entonces la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2", "PC-3" y "PC-5"
    Y la columna "Hecho" no tiene tarjetas

  Escenario: Si el servidor tarda más en mover lo pendiente, el tablero sigue esperando
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor mueve lo pendiente de un sprint cerrado después de 7 lecturas de las tareas
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Sprints»
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y elige llevar lo pendiente a "Sprint 2"
    Y confirma «Cerrar sprint»
    Y pasa un momento
    Y pasa un momento
    Y pasa un momento
    Y pasa un momento
    Y pasa un momento
    Entonces la columna "Por hacer" tiene las tarjetas "PC-1" y "PC-5"
    Cuando pasa un momento
    Y pasa un momento
    Entonces la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2", "PC-3" y "PC-5"

  Escenario: Una tarea de un sprint creado después de leer la lista no se esconde
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige ver todas las tareas en el tablero
    Y otra persona crea en el proyecto "PC" el sprint "Sprint 3" y planifica en él la tarea "PC-5"
    Y el tablero vuelve a leer las tareas
    Entonces se vuelve a pedir la lista de sprints
    Y la columna "Por hacer" tiene las tarjetas "PC-1", "PC-2", "PC-3" y "PC-5"
    Y la tarjeta "PC-5" está en el sprint "Sprint 3"

  Escenario: Una tarea de un sprint cerrado no se ofrece como padre de una subtarea
    Dado que en el proyecto "PC" la tarea "PC-5" está en un sprint cerrado
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y elige el tipo Subtarea
    Entonces se ofrecen como padre "PC-2" y "PC-4"
