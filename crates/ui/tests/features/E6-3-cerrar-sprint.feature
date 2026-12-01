# language: es
@E6-3 @E13-3
Característica: Cerrar el sprint activo desde la pestaña Sprints
  Como miembro del proyecto
  quiero cerrar el sprint activo y elegir a dónde va lo que quedó sin
  terminar: a un sprint planificado o al backlog.

  «Cerrar» está en el sprint activo, para quien gestiona la planificación.
  Abre una confirmación con el nombre del sprint y un selector «Lo que no
  se terminó va a», con «Backlog» y los sprints planificados (D56). Al
  confirmar se envía una sola vez, con la revisión listada; al responder se
  vuelven a leer los sprints y las tareas del tablero. Sin respuesta, avisa
  de que no sabe si se cerró, relee y no reenvía.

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
      | PC-2  | tarea | Revisar textos         | Hecho     |       |
    Y que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Y que el proyecto "PC" tiene un sprint planificado llamado "Sprint 2"
    Y que en el proyecto "PC" la tarea "PC-1" está en el sprint "Sprint 1"
    Y que en el proyecto "PC" la tarea "PC-2" está en el sprint "Sprint 1"

  Escenario: Quien gestiona ve «Cerrar» solo en el sprint activo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Entonces ve «Cerrar» en el sprint "Sprint 1"
    Y no ve «Cerrar» en el sprint "Sprint 2"

  Escenario: Quien solo lee no ve «Cerrar»
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Entonces no ve «Cerrar» en el sprint "Sprint 1"

  Escenario: La confirmación ofrece el backlog y los sprints planificados
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Entonces se abre la confirmación «Cerrar sprint» del sprint "Sprint 1"
    Y lo pendiente va al backlog
    Y se ofrece llevar lo pendiente a "Sprint 2"

  Escenario: Cerrar llevando lo pendiente al sprint siguiente, con la revisión listada
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Sprints»
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y elige llevar lo pendiente a "Sprint 2"
    Y confirma «Cerrar sprint»
    Entonces se pide cerrar el sprint "Sprint 1" en la revisión 2 llevando lo pendiente a "Sprint 2"
    Y se cierra la confirmación de cierre
    Y ya no ve el sprint "Sprint 1"
    Y la tarea "PC-1" leída por el tablero está en el sprint "Sprint 2"
    Y se vuelve a pedir la lista de sprints

  Escenario: Cerrar llevando lo pendiente al backlog
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y confirma «Cerrar sprint»
    Entonces se pide cerrar el sprint "Sprint 1" en la revisión 2 llevando lo pendiente al backlog

  Escenario: Cancelar no envía nada
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y cancela «Cerrar sprint»
    Entonces se cierra la confirmación de cierre
    Y no se pidió cerrar ningún sprint

  Esquema del escenario: Cada rechazo avisa y vuelve a cargar la lista
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cierre de sprint con "<código>"
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y confirma «Cerrar sprint»
    Entonces ve el aviso de cierre "<aviso>"
    Y se vuelve a pedir la lista de sprints

    Ejemplos:
      | código                  | aviso                      |
      | sprint_not_active       | el sprint no está activo   |
      | sprint_closed           | el sprint ya está cerrado  |
      | changed_meanwhile       | el sprint cambió           |
      | destination_not_planned | el destino ya no vale      |

  Escenario: Sin respuesta avisa, relee y no reenvía
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente cierre de sprint
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y confirma «Cerrar sprint»
    Entonces ve el aviso de cierre "no se sabe si se cerró"
    Y se vuelve a pedir la lista de sprints
    Y se envió una sola petición para cerrar un sprint

  Escenario: Con el papel cambiado se vuelve a pedir el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cierre de sprint con "not_allowed"
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y confirma «Cerrar sprint»
    Entonces se vuelve a pedir el proyecto "PC"

  Escenario: Si el servidor tarda en mover lo pendiente, el tablero vuelve a leer las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor mueve lo pendiente de un sprint cerrado después de 2 lecturas de las tareas
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Sprints»
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y elige llevar lo pendiente a "Sprint 2"
    Y confirma «Cerrar sprint»
    Y pasa un momento
    Y pasa un momento
    Entonces la tarea "PC-1" leída por el tablero está en el sprint "Sprint 2"
    Y el tablero muestra la tarjeta "PC-1"
    Y la tarea "PC-2" leída por el tablero está en el sprint "Sprint 1"
    Y el tablero no muestra la tarjeta "PC-2"

  Escenario: Sin respuesta, el tablero también espera a que se mueva lo pendiente
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente cierre de sprint
    Y que el servidor mueve lo pendiente de un sprint cerrado después de 2 lecturas de las tareas
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Sprints»
    Y pulsa «Cerrar» en el sprint "Sprint 1"
    Y elige llevar lo pendiente a "Sprint 2"
    Y confirma «Cerrar sprint»
    Y pasa un momento
    Y pasa un momento
    Entonces la tarea "PC-1" leída por el tablero está en el sprint "Sprint 2"

