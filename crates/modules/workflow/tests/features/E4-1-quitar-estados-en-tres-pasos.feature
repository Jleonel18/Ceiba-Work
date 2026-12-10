# language: es
@E4-1
Característica: Quitar un estado pasa por «retirándose»
  Como admin del proyecto
  quiero que quitar un estado no deje nunca una tarea en un estado quitado,
  aunque el proceso que lo quita se detenga a mitad,
  para que el flujo y las tareas no se contradigan.

  Quitar un estado tiene tres pasos (D42). Primero `workflow` guarda el
  estado como «retirándose», con una revisión nueva del flujo: desde ese
  guardado no es el estado inicial de ninguna tarea nueva. Después pide a
  `issues` que lo retire para esa marca, e `issues` cuenta las tareas y
  decide en la misma operación, una sola vez por marca: «retirado» o «tiene
  tareas». Al final, con «retirado», `workflow` quita el estado; con «tiene
  tareas», lo devuelve al flujo. Ningún paso depende de un plazo.

  Si el proceso se detiene a mitad, el estado se queda «retirándose» un
  momento: la reacción a `StatusRetiring` (suscriptor
  `workflow.status-retirement`) termina lo empezado con la decisión que ya
  tomó `issues`, y volver a quitarlo hace lo mismo en el acto.

  Antecedentes:
    Dado que "marta" creó el proyecto "APP" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "APP"
    Y que "marta" añadió al proyecto "APP" el estado "Pendiente" en el grupo por hacer
    Y que "marta" ordenó los estados del proyecto "APP" así: "Pendiente", "Por hacer", "En curso", "Hecho"

  # El camino normal

  Escenario: Quitar un estado lo marca, lo retira en issues y lo quita
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y se emiten, en este orden, los eventos "StatusRetiring" y "StatusRemoved" del proyecto "APP" por "marta" para "Pendiente"
    Y se pidió a issues retirar el estado "Pendiente" del proyecto "APP" con la revisión de su marca
    Y cuando se pidió a issues, el flujo guardado ya tenía el estado "Pendiente" retirándose

  Escenario: Un estado con tareas vuelve al flujo
    Dado que issues tiene tareas en el estado "Pendiente" del proyecto "APP"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación se rechaza porque el estado tiene tareas
    Y el flujo del proyecto "APP" tiene 4 estados
    Y el estado "Pendiente" del proyecto "APP" no se está retirando
    Y se emiten, en este orden, los eventos "StatusRetiring" y "StatusRetirementCancelled" del proyecto "APP" por "marta" para "Pendiente"
    Y no se emite el evento "StatusRemoved"

  Escenario: Si el guardado de la marca pierde contra otro cambio, no se pide nada a issues
    Dado que otro admin cambia el flujo del proyecto "APP" justo antes de que "marta" marque el estado "Pendiente"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el estado "Pendiente" del proyecto "APP" no se está retirando
    Y no se pidió a issues retirar ningún estado

  Escenario: Si otro cambio se guarda entre la retirada y el guardado final, se quita igualmente
    Dado que otro admin renombra el estado "En curso" del proyecto "APP" a "Haciendo" justo después de que issues retire el estado "Pendiente"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene estos estados:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | Haciendo  | en curso  |
      | Hecho     | hecho     |
    Y se emite el evento "StatusRemoved" del proyecto "APP" por "marta" para "Pendiente"

  Escenario: Si issues ya decidió sobre una marca más reciente, no se toca nada
    Dado que issues responde que la marca del estado "Pendiente" del proyecto "APP" es antigua
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y no se emite el evento "StatusRemoved"
    Y no se emite el evento "StatusRetirementCancelled"

  # Hallazgo de la revisión del PR #42: la reacción a «StatusRetiring» puede
  # deshacer la retirada antes de que la petición vuelva a leer el flujo. La
  # petición pregunta entonces a issues por su marca, que responde lo mismo.
  Escenario: Si la reacción devuelve el estado al flujo antes que la petición, la petición responde que tiene tareas
    Dado que issues tiene tareas en el estado "Pendiente" del proyecto "APP"
    Y que la reacción a «StatusRetiring» devuelve el estado "Pendiente" al flujo justo después de que "marta" lo marque
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación se rechaza porque el estado tiene tareas
    Y el estado "Pendiente" del proyecto "APP" no se está retirando
    Y no se emite el evento "StatusRemoved"

  # Mientras se retira

  Escenario: Un estado retirándose no es el estado inicial de las tareas nuevas
    Dado que el proceso de "marta" se detuvo después de marcar el estado "Pendiente" del proyecto "APP"
    Entonces el estado inicial del proyecto "APP" es "Por hacer"
    Y el flujo del proyecto "APP" tiene 4 estados
    Y el estado "Pendiente" del proyecto "APP" se está retirando

  Esquema del escenario: Un estado retirándose no se renombra, ni cambia de grupo, ni pasa a ser el hecho por defecto
    Dado que "marta" añadió al proyecto "APP" el estado "Validado" en el grupo hecho
    Y que el proceso de "marta" se detuvo después de marcar el estado "Validado" del proyecto "APP"
    Cuando "marta" <cambio>
    Entonces la operación se rechaza porque el estado se está retirando
    Y el estado "Validado" del proyecto "APP" se está retirando

    Ejemplos:
      | cambio                                                               |
      | renombra el estado "Validado" del proyecto "APP" a "Aprobado"        |
      | pasa el estado "Validado" del proyecto "APP" al grupo en curso       |
      | marca el estado "Validado" del proyecto "APP" como hecho por defecto |

  Escenario: Un grupo no se queda sin estados contando los que se retiran
    Dado que el proceso de "marta" se detuvo después de marcar el estado "Pendiente" del proyecto "APP"
    Cuando "marta" quita el estado "Por hacer" del proyecto "APP"
    Entonces la operación se rechaza porque el grupo por hacer se quedaría sin estados
    Y el estado "Por hacer" del proyecto "APP" no se está retirando

  Escenario: Un estado retirándose sigue ocupando su nombre
    Dado que el proceso de "marta" se detuvo después de marcar el estado "Pendiente" del proyecto "APP"
    Cuando "marta" añade al proyecto "APP" el estado "pendiente" en el grupo en curso
    Entonces la operación se rechaza porque ya hay un estado con ese nombre

  Escenario: Ordenar los estados incluye los que se retiran
    Dado que el proceso de "marta" se detuvo después de marcar el estado "Pendiente" del proyecto "APP"
    Cuando "marta" ordena los estados del proyecto "APP" así: "Por hacer", "Pendiente", "En curso", "Hecho"
    Entonces el flujo del proyecto "APP" tiene 4 estados
    Y el estado "Pendiente" del proyecto "APP" se está retirando

  Escenario: Quien ve el flujo ve qué estado se está retirando
    Dado que el proceso de "marta" se detuvo después de marcar el estado "Pendiente" del proyecto "APP"
    Cuando "luis" consulta el flujo del proyecto "APP"
    Entonces ve el estado "Pendiente" retirándose

  # El proceso congelado (riesgo de la revisión de CodeRabbit en 41b2f5d):
  # en D41, el proceso que quitaba el estado se detenía tras comprobar el
  # margen, la reserva caducaba, otro usuario creaba una tarea en el estado y
  # el proceso despertaba y lo quitaba. Con D42 no hay plazo que caduque.

  Escenario: Un proceso congelado una hora después de la retirada quita el estado sin dejar tareas en él
    Dado que el reloj marca "2026-11-20T10:00:00Z"
    Y que el proceso de "marta" se detiene después de que issues retire el estado "Pendiente" del proyecto "APP"
    Y que el reloj marca "2026-11-20T11:00:00Z"
    Y que el estado inicial del proyecto "APP" es "Por hacer"
    Cuando el proceso de "marta" despierta y termina de quitar el estado
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y se emite el evento "StatusRemoved" del proyecto "APP" por "marta" para "Pendiente"

  # Recuperación: volver a quitarlo

  Escenario: Volver a quitar un estado retirándose lo termina con la misma marca
    Dado que el proceso de "marta" se detuvo después de marcar el estado "Pendiente" del proyecto "APP"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y se pidió a issues retirar el estado "Pendiente" del proyecto "APP" con la revisión de su marca
    Y se emite una sola vez el evento "StatusRetiring"
    Y se emite el evento "StatusRemoved" del proyecto "APP" por "marta" para "Pendiente"

  Escenario: Otro admin termina de quitar un estado que se quedó retirándose
    Dado que "sara" es admin del proyecto "APP"
    Y que el proceso de "marta" se detuvo después de que issues retire el estado "Pendiente" del proyecto "APP"
    Cuando "sara" quita el estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y se emite el evento "StatusRemoved" del proyecto "APP" por "sara" para "Pendiente"

  Escenario: Volver a quitar un estado retirándose con tareas lo devuelve al flujo
    Dado que issues tiene tareas en el estado "Pendiente" del proyecto "APP"
    Y que el proceso de "marta" se detuvo después de marcar el estado "Pendiente" del proyecto "APP"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación se rechaza porque el estado tiene tareas
    Y el estado "Pendiente" del proyecto "APP" no se está retirando
    Y se emite el evento "StatusRetirementCancelled" del proyecto "APP" por "marta" para "Pendiente"

  Escenario: Si el proceso despierta después de que otra petición terminara, responde el flujo sin quitarlo dos veces
    Dado que el proceso de "marta" se detiene después de que issues retire el estado "Pendiente" del proyecto "APP"
    Y que "marta" vuelve a quitar el estado "Pendiente" del proyecto "APP" desde otra pestaña
    Cuando el proceso de "marta" despierta y termina de quitar el estado
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y se emite una sola vez el evento "StatusRemoved"

  Escenario: Si la base falla al pedir la retirada, el estado se queda retirándose
    Dado que la base de issues falla al retirar el estado "Pendiente" del proyecto "APP"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces la operación falla por la base
    Y el estado "Pendiente" del proyecto "APP" se está retirando

  Escenario: Si la base falla al guardar la eliminación, volver a quitarlo la termina
    Dado que la base falla al guardar el flujo del proyecto "APP" después de que issues retire el estado "Pendiente"
    Y que "marta" quitó el estado "Pendiente" del proyecto "APP"
    Cuando "marta" quita el estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados

  # Recuperación automática: la reacción a «StatusRetiring»

  Escenario: La reacción a «StatusRetiring» termina una retirada que se quedó a medias
    Dado que el proceso de "marta" se detuvo después de marcar el estado "Pendiente" del proyecto "APP"
    Cuando se entrega el evento "StatusRetiring" del estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y se emite el evento "StatusRemoved" del proyecto "APP" por "marta" para "Pendiente"

  Escenario: La reacción a «StatusRetiring» devuelve al flujo un estado con tareas
    Dado que issues tiene tareas en el estado "Pendiente" del proyecto "APP"
    Y que el proceso de "marta" se detuvo después de marcar el estado "Pendiente" del proyecto "APP"
    Cuando se entrega el evento "StatusRetiring" del estado "Pendiente" del proyecto "APP"
    Entonces el estado "Pendiente" del proyecto "APP" no se está retirando
    Y se emite el evento "StatusRetirementCancelled" del proyecto "APP" por "marta" para "Pendiente"

  Escenario: Entregar otra vez «StatusRetiring» de una retirada ya terminada no cambia nada
    Dado que "marta" quitó el estado "Pendiente" del proyecto "APP"
    Cuando se entrega otra vez el evento "StatusRetiring" del estado "Pendiente" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y se emite una sola vez el evento "StatusRemoved"
    Y no se pidió otra vez a issues retirar el estado "Pendiente"

  Escenario: Una reacción de una marca antigua no toca una retirada más reciente
    Dado que issues tiene tareas en el estado "Pendiente" del proyecto "APP"
    Y que "marta" quitó el estado "Pendiente" del proyecto "APP"
    Y que issues ya no tiene tareas en el estado "Pendiente" del proyecto "APP"
    Y que el proceso de "marta" se detuvo después de marcar otra vez el estado "Pendiente" del proyecto "APP"
    Cuando se entrega el primer evento "StatusRetiring" del estado "Pendiente" del proyecto "APP"
    Entonces el estado "Pendiente" del proyecto "APP" se está retirando
    Y no se emite el evento "StatusRemoved"

  Escenario: Si la reacción falla, el evento queda pendiente para reintentarlo
    Dado que el proceso de "marta" se detuvo después de marcar el estado "Pendiente" del proyecto "APP"
    Y que la base de issues falla al retirar el estado "Pendiente" del proyecto "APP"
    Cuando se entrega el evento "StatusRetiring" del estado "Pendiente" del proyecto "APP"
    Entonces la reacción falla por la base
    Y el estado "Pendiente" del proyecto "APP" se está retirando
