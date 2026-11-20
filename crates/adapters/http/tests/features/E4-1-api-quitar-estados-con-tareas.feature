# language: es
@E4-1 @E13-3
Característica: No se quita desde el navegador un estado que tiene tareas
  Como admin del proyecto
  quiero que el flujo no pierda un estado que todavía tiene tareas,
  también cuando lo quito desde el navegador.

  Antes de quitar un estado, `workflow` pide a `issues` que lo reserve si no
  tiene tareas; `issues` cuenta y reserva en la misma operación (D41). Un
  estado con tareas responde `status_has_issues` (409): hay que moverlas
  antes (E4-3). Si otro admin lo está quitando a la vez, la reserva ya está
  tomada y se responde `changed_meanwhile` (409), como cualquier cambio a la
  vez del flujo (D38).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-19T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió al flujo del proyecto "APP" el estado "En revisión" en el grupo "in_progress"

  Escenario: Un estado con tareas no se quita
    Dado que hay una tarea en el estado "En revisión" del proyecto "APP"
    Cuando "luis" quita el estado "En revisión" del proyecto "APP"
    Entonces el servidor responde 409 con el error "status_has_issues"
    Y el flujo del proyecto "APP" sigue teniendo el estado "En revisión"

  Escenario: Si otro admin está quitando el mismo estado, se responde que cambió mientras tanto
    Dado que otro admin está quitando el estado "En revisión" del proyecto "APP"
    Cuando "luis" quita el estado "En revisión" del proyecto "APP"
    Entonces el servidor responde 409 con el error "changed_meanwhile"
    Y el flujo del proyecto "APP" sigue teniendo el estado "En revisión"

  Escenario: Un estado sin tareas se quita y queda retirado
    Cuando "luis" quita el estado "En revisión" del proyecto "APP"
    Entonces el servidor responde 200
    Y issues tiene reservado el estado quitado del proyecto "APP"
