# language: es
@E4-1 @E13-3
Característica: Una columna que se está quitando se ve en el tablero
  Como miembro del proyecto
  quiero ver qué columna se está quitando,
  para no contar con ella ni intentar cambiarla mientras tanto.

  Quitar un estado pasa por «retirándose» (D42). Normalmente dura un
  instante; si el proceso que lo quitaba se detuvo, el servidor lo termina
  solo en un momento, o el admin lo termina desde el menú de la columna. El
  flujo de la API marca esos estados con `retiring`.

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
      | Revisión  | en curso  |
      | Hecho     | hecho     |
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el estado "Revisión" del proyecto "PC" se está retirando

  Escenario: La columna que se está quitando lleva la etiqueta «Retirándose»
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces ve el tablero con las columnas "Por hacer", "En curso", "Revisión" y "Hecho"
    Y la columna "Revisión" lleva la etiqueta «Retirándose»
    Y la columna "En curso" no lleva la etiqueta «Retirándose»

  Escenario: El admin solo puede terminar de quitar una columna que se está quitando
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre el menú de la columna "Revisión"
    Entonces el menú solo ofrece «Terminar de quitar»
    Y la columna "Revisión" no se puede arrastrar

  Escenario: Terminar de quitar una columna no pide confirmación
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Terminar de quitar» en el menú de la columna "Revisión"
    Entonces se pidió al servidor quitar el estado "Revisión"
    Y ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"

  Escenario: Si la columna tenía tareas, vuelve al tablero con el aviso
    Dado que el servidor responde que el estado "Revisión" tiene tareas al quitarlo
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Terminar de quitar» en el menú de la columna "Revisión"
    Entonces ve el aviso de que la columna todavía tiene tareas
    Y la columna "Revisión" no lleva la etiqueta «Retirándose»

  Escenario: Mientras una columna se está quitando, el tablero se vuelve a pedir solo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y el servidor termina de quitar el estado "Revisión" del proyecto "PC"
    Y pasa un momento
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"

  Escenario: Tras cinco lecturas con la columna todavía quitándose, el tablero deja de pedirlo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pasan seis momentos
    Entonces el tablero se ha pedido 6 veces
    Y la columna "Revisión" lleva la etiqueta «Retirándose»

  Escenario: Si otra persona empieza a quitar una columna, un cambio sobre ella se explica
    Dado que el servidor responde que el estado "En curso" se está retirando al renombrarlo
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "Haciendo" como nuevo nombre
    Y guarda el nombre
    Entonces ve el aviso de que el estado se está quitando
    Y la columna "En curso" lleva la etiqueta «Retirándose»

  # Hallazgos de la revisión del PR #42.

  Escenario: Mientras se termina de quitar una columna, el tablero no se vuelve a pedir
    Dado que el servidor tarda en responder los cambios del flujo
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Terminar de quitar» en el menú de la columna "Revisión"
    Y pasa un momento
    Entonces el tablero se ha pedido 1 veces
    Cuando llegan las respuestas del servidor
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"

  Escenario: Si la columna que se renombra empieza a quitarse, el editor se cierra
    Dado que el servidor responde que el estado "En curso" se está retirando al renombrarlo
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "Haciendo" como nuevo nombre
    Y guarda el nombre
    Entonces ninguna columna se está renombrando

  Escenario: Si una lectura automática falla, el tablero se vuelve a pedir
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y el servidor no responde a la siguiente lectura del tablero
    Y pasa un momento
    Y el servidor termina de quitar el estado "Revisión" del proyecto "PC"
    Y pasa un momento
    Entonces ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"

  Escenario: Un nombre rechazado mientras una columna se está quitando no detiene las lecturas
    Dado que el servidor tarda en responder los cambios del flujo
    Y que el servidor rechaza el siguiente cambio del flujo con "status_name_taken"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "Hecho" como nuevo nombre
    Y guarda el nombre
    Y pasa un momento
    Y llegan las respuestas del servidor
    Y pasa un momento
    Entonces el tablero se ha pedido 2 veces

  Escenario: Tras un aviso, una lectura que falla no detiene las lecturas automáticas
    Dado que el servidor responde que el estado "En curso" se está retirando al renombrarlo
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige «Renombrar» en el menú de la columna "En curso"
    Y escribe "Haciendo" como nuevo nombre
    Y el servidor no responde a la siguiente lectura del tablero
    Y guarda el nombre
    Y pasa un momento
    Entonces el tablero se ha pedido 3 veces
