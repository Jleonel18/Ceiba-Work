# language: es
@E4-1 @pendiente
Característica: No se quita un estado mientras tenga tareas
  Como admin del proyecto
  quiero que el flujo no pierda un estado que todavía tiene tareas,
  para que ninguna tarea se quede en un estado que ya no existe.

  D37 dejó esta regla para E4-1, cuando existen las tareas. El módulo
  `workflow` no importa el dominio de `issues`: le pregunta si un estado
  tiene tareas con un puerto propio, que implementa la raíz de composición
  (D40). Cuentan las tareas del proyecto que se ven; las eliminadas (E4-8)
  no. Para que nadie cree una tarea en el estado mientras se quita, `issues`
  cuenta y reserva el estado en la misma operación, y `workflow` libera la
  reserva si no llega a guardar (D41). Para quitar un estado con tareas hay que moverlas antes (E4-3). El
  resto de reglas de quitar un estado (E5-1) no cambia: quitar un estado
  sigue pidiendo `ConfigureProject`, y un grupo no se queda sin estados ni
  se quita el estado hecho por defecto.

  Antecedentes:
    Dado que "marta" creó el proyecto "APP" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "APP"
    Y que "marta" añadió al proyecto "APP" el estado "Pendiente" en el grupo por hacer
    Y que "marta" ordenó los estados del proyecto "APP" así: "Pendiente", "Por hacer", "En curso", "Hecho"

  Escenario: No se quita un estado que tiene tareas
    Dado que "luis" creó en el proyecto "APP" una tarea de tipo tarea con el título "Publicar la aplicación"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación se rechaza porque el estado tiene tareas
    Y el flujo del proyecto "APP" tiene 4 estados
    Y no se emite el evento "StatusRemoved"

  Escenario: Se quita un estado sin tareas aunque otros estados las tengan
    Dado que "luis" creó en el proyecto "APP" una tarea de tipo tarea con el título "Publicar la aplicación"
    Cuando "marta" quita el estado "Por hacer" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y se emite el evento "StatusRemoved" del proyecto "APP" por "marta" para "Por hacer"

  Escenario: Se quita un estado que nunca tuvo tareas
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados

  Escenario: Las tareas de otro proyecto no cuentan
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados

  Escenario: Cambiar de grupo un estado con tareas sí se puede
    Dado que "luis" creó en el proyecto "APP" una tarea de tipo tarea con el título "Publicar la aplicación"
    Cuando "marta" pasa el estado "Pendiente" del proyecto "APP" al grupo en curso
    Entonces el flujo del proyecto "APP" tiene el estado "Pendiente" en el grupo en curso

  Escenario: Quien no puede configurar el flujo recibe «no tiene permiso» antes de saber si hay tareas
    Dado que "luis" creó en el proyecto "APP" una tarea de tipo tarea con el título "Publicar la aplicación"
    Cuando "luis" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación se rechaza porque no tiene permiso
    Y no se pidió a issues retirar ningún estado

  # Reserva con issues (D41): issues cuenta las tareas y reserva el estado en
  # la misma operación; workflow guarda después y libera la reserva si no
  # llega a guardar.

  Escenario: Quitar un estado lo reserva antes de guardar y no libera la reserva
    Dado que el reloj marca "2026-11-20T10:00:00Z"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y se pidió a issues retirar el estado "Pendiente" del proyecto "APP"
    Y no se liberó la reserva

  Escenario: Un estado que el dominio no deja quitar no se reserva
    Cuando "marta" quita el estado "Hecho" del proyecto "APP"
    Entonces la operación se rechaza porque es el estado hecho por defecto
    Y no se pidió a issues retirar ningún estado

  Escenario: Si otro admin está quitando el mismo estado, se rechaza
    Dado que issues tiene reservado el estado "Pendiente" del proyecto "APP" por otra operación
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el flujo del proyecto "APP" tiene 4 estados

  Escenario: Si otro cambio del flujo se guarda antes, la reserva se libera
    Dado que otro admin cambia el flujo del proyecto "APP" justo después de que "marta" reserve el estado "Pendiente"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y se liberó la reserva del estado "Pendiente" del proyecto "APP"

  # El guardado tiene que confirmarse con la reserva vigente (D41): workflow
  # solo empieza a guardar si quedan al menos 30 segundos de plazo, y el
  # adaptador deshace la transacción si no se confirma en 10.

  Escenario: Si quedan menos de 30 segundos de plazo al guardar, no se guarda y se libera
    Dado que issues concede la reserva del estado "Pendiente" del proyecto "APP" hasta el "2026-11-20T10:01:00Z"
    Y que el reloj marca "2026-11-20T10:00:31Z" al guardar
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el flujo del proyecto "APP" tiene 4 estados
    Y no se emite el evento "StatusRemoved"
    Y se liberó la reserva del estado "Pendiente" del proyecto "APP"

  Escenario: Con 30 segundos de plazo al guardar, se guarda
    Dado que issues concede la reserva del estado "Pendiente" del proyecto "APP" hasta el "2026-11-20T10:01:00Z"
    Y que el reloj marca "2026-11-20T10:00:30Z" al guardar
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y no se liberó la reserva

  # Con 30 segundos de plazo al empezar, un guardado de 31 segundos se
  # confirmaría a las 10:01:01, un segundo después de que venza la reserva.
  # El límite de 10 segundos lo corta antes: no se confirma.
  Escenario: Si el plazo vencería entre la comprobación y la confirmación, el guardado no se confirma
    Dado que issues concede la reserva del estado "Pendiente" del proyecto "APP" hasta el "2026-11-20T10:01:00Z"
    Y que el reloj marca "2026-11-20T10:00:30Z" al guardar
    Y que la transacción de guardar el flujo del proyecto "APP" tardaría 31 segundos sin el límite
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación falla por la base
    Y el flujo del proyecto "APP" tiene 4 estados
    Y no se emite el evento "StatusRemoved"
    Y no se liberó la reserva

  Escenario: Si la base falla al guardar, la reserva no se libera y caduca sola
    Dado que la base falla al guardar el flujo del proyecto "APP"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación falla por la base
    Y no se liberó la reserva

  Escenario: Renombrar, cambiar de grupo u ordenar no reservan nada
    Cuando "marta" renombra el estado "Pendiente" del proyecto "APP" a "Por revisar"
    Entonces no se pidió a issues retirar ningún estado
