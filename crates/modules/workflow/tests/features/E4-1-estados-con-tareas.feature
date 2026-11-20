# language: es
@E4-1
Característica: No se quita un estado mientras tenga tareas
  Como admin del proyecto
  quiero que el flujo no pierda un estado que todavía tiene tareas,
  para que ninguna tarea se quede en un estado que ya no existe.

  D37 dejó esta regla para E4-1, cuando existen las tareas. El módulo
  `workflow` no importa el dominio de `issues`: le pregunta si un estado
  tiene tareas con un puerto propio, que implementa la raíz de composición
  (D40). Cuentan las tareas del proyecto que se ven; las eliminadas (E4-8)
  no. Para que nadie cree una tarea en el estado mientras se quita, el estado
  pasa antes por «retirándose» e `issues` cuenta y decide en la misma
  operación (D42, escenarios en `E4-1-quitar-estados-en-tres-pasos.feature`).
  Para quitar un estado con tareas hay que moverlas antes (E4-3). El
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

  # Lo que no llega a pedir nada a issues.

  Escenario: Un estado que el dominio no deja quitar no se pide a issues
    Cuando "marta" quita el estado "Hecho" del proyecto "APP"
    Entonces la operación se rechaza porque es el estado hecho por defecto
    Y no se pidió a issues retirar ningún estado

  Escenario: Renombrar, cambiar de grupo u ordenar no piden nada a issues
    Cuando "marta" renombra el estado "Pendiente" del proyecto "APP" a "Por revisar"
    Entonces no se pidió a issues retirar ningún estado
