# language: es
@E4-1 @E13-3
Característica: No se quita desde el navegador un estado que tiene tareas
  Como admin del proyecto
  quiero que el flujo no pierda un estado que todavía tiene tareas,
  también cuando lo quito desde el navegador.

  Quitar un estado tiene tres pasos (D42): `workflow` lo marca
  «retirándose», pide a `issues` que lo retire para esa marca, e `issues`
  cuenta y decide en la misma operación. Un estado con tareas vuelve al
  flujo y responde `status_has_issues` (409): hay que moverlas antes (E4-3).
  Un estado que se quedó retirándose se ve con `retiring` y se termina
  volviéndolo a quitar; mientras tanto no se renombra, ni cambia de grupo,
  ni pasa a ser el hecho por defecto (`status_retiring`, 409).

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

  @pendiente
  Escenario: Un estado con tareas vuelve al flujo sin quedarse retirándose
    Dado que hay una tarea en el estado "En revisión" del proyecto "APP"
    Cuando "luis" quita el estado "En revisión" del proyecto "APP"
    Entonces el servidor responde 409 con el error "status_has_issues"
    Y en el flujo del proyecto "APP" el estado "En revisión" tiene "retiring" a false

  Escenario: Un estado sin tareas se quita y queda retirado
    Cuando "luis" quita el estado "En revisión" del proyecto "APP"
    Entonces el servidor responde 200
    Y issues tiene reservado el estado quitado del proyecto "APP"

  @pendiente
  Escenario: Un estado que se quedó retirándose se ve así en el flujo
    Dado que el estado "En revisión" del proyecto "APP" se quedó retirándose
    Cuando "sara" consulta el flujo del proyecto "APP"
    Entonces el servidor responde 200
    Y en el flujo del proyecto "APP" el estado "En revisión" tiene "retiring" a true
    Y en el flujo del proyecto "APP" el estado "En curso" tiene "retiring" a false

  @pendiente
  Escenario: Volver a quitar un estado retirándose lo termina
    Dado que el estado "En revisión" del proyecto "APP" se quedó retirándose
    Cuando "luis" quita el estado "En revisión" del proyecto "APP"
    Entonces el servidor responde 200
    Y el flujo del proyecto "APP" ya no tiene el estado "En revisión"

  @pendiente
  Escenario: Un estado retirándose no se renombra
    Dado que el estado "En revisión" del proyecto "APP" se quedó retirándose
    Cuando "luis" renombra el estado "En revisión" del proyecto "APP" a "Revisión"
    Entonces el servidor responde 409 con el error "status_retiring"
