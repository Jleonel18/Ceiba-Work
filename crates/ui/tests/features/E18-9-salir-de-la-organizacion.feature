# language: es
@E18-9
Característica: Salir de la organización desde la interfaz web
  Como miembro de la organización
  quiero salir de ella por mi cuenta,
  conservando mi cuenta y el historial de lo que hice (D109).

  Antecedentes:
    Dado la organización "Taller" con el código del equipo "ABCD-EFGH-JKLM"
    Y que en "Taller" están estas personas:
      | usuario  | papel   | correo            | expulsado |
      | lucia.m  | owner   | lucia@taller.mx   | no        |
      | andres.v | admin   | andres@taller.mx  | no        |
      | pedro.r  | miembro | pedro@taller.mx   | no        |
      | marta.g  | miembro | marta@taller.mx   | no        |

  Regla: Sale cualquiera menos el owner

    Escenario: Sale de la única que tiene y se le dice, sin hablar de expulsión
      Dado que "pedro.r" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Entonces la ventana de salir avisa de que es la única organización que tiene
      Cuando confirma que sale
      Entonces ve la pantalla de quien salió de "Taller"
      Y "pedro.r" salió de "Taller" en el servidor
      Cuando abre Mi cuenta
      Entonces ve la pantalla de quien salió de "Taller"

    Escenario: Si tiene otra, se abre y un aviso dice de cuál salió
      Dado la organización "Otra"
      Y que "pedro.r" pertenece a "Otra"
      Y que "pedro.r" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Cuando elige la organización "Taller"
      Y abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Entonces la ventana de salir no avisa de que es la única organización que tiene
      Cuando confirma que sale
      Entonces trabaja en "Otra" como miembro
      Y ve el aviso de que salió de "Taller"
      Y el menú no ofrece cambiar de organización

    Escenario: Un admin también sale
      Dado que "andres.v" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y confirma que sale
      Entonces ve la pantalla de quien salió de "Taller"

    Escenario: El owner no puede abrir la ventana
      Dado que "lucia.m" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Entonces el modal se cierra

    Escenario: Cancelar no cambia nada
      Dado que "pedro.r" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y pulsa «Cancelar»
      Entonces el modal se cierra
      Y no se envía ninguna petición para salir

    Escenario: Al recargar sin ninguna organización se ofrece unirse, no un error
      Dado que "pedro.r" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y confirma que sale
      Y vuelve a abrir la interfaz en este navegador
      Entonces ve la pantalla de quien no tiene organización
      Cuando pulsa «Unirse a otra organización»
      Y escribe el código de la organización "ABCD-EFGH-JKLM"
      Y confirma que se une a la organización
      Entonces trabaja en "Taller" como miembro

  Regla: La ventana dice qué proyectos pasan al owner

    Antecedentes:
      Dado que en "Taller" existe el proyecto "SOL" · "Solo mío" con estos miembros:
        | usuario | papel   |
        | pedro.r | Admin   |
        | marta.g | Miembro |
      Y que en "Taller" existe el proyecto "DOS" · "De dos" con estos miembros:
        | usuario | papel |
        | pedro.r | Admin |
        | marta.g | Admin |
      Y que en "Taller" existe el proyecto "AJE" · "Ajeno" con estos miembros:
        | usuario | papel   |
        | marta.g | Admin   |
        | pedro.r | Miembro |

    Escenario: Nombra solo aquellos donde es el único admin
      Dado que "pedro.r" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Entonces la ventana de salir dice que pasan al owner los proyectos "SOL"

    Escenario: Un admin que desactivó su cuenta no cuenta
      Dado que "marta.g" desactivó su cuenta en el servidor
      Y que "pedro.r" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Entonces la ventana de salir dice que pasan al owner los proyectos "DOS, SOL"

    Escenario: Si no es el único admin de ninguno, no nombra ninguno
      Dado que "andres.v" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Entonces la ventana de salir dice que no pasa ningún proyecto

    Escenario: Si no se pueden consultar, lo dice y se puede salir igual
      Dado que el servidor falla una vez al consultar mis proyectos
      Y que "pedro.r" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Entonces la ventana de salir dice que no pudo consultar los proyectos
      Cuando confirma que sale
      Entonces ve la pantalla de quien salió de "Taller"

  Regla: Nadie queda sin saber si salió

    Escenario: Si se pierde la respuesta, se comprueba y ve que salió
      Dado que "pedro.r" ya inició sesión en el navegador
      Y que la respuesta a la salida se pierde
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y confirma que sale
      Entonces ve la pantalla de quien salió de "Taller"

    Escenario: Si la petición no llegó, la ventana lo dice y puede reintentar
      Dado que "pedro.r" ya inició sesión en el navegador
      Y que la petición de salir no llega al servidor
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y confirma que sale
      Entonces la ventana de salir avisa de que algo falló
      Cuando confirma que sale
      Entonces ve la pantalla de quien salió de "Taller"

    Escenario: Si tampoco se puede comprobar, la ventana sigue abierta
      Dado que "pedro.r" ya inició sesión en el navegador
      Y que la respuesta a la salida se pierde
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y el servidor falla una vez al decir quién soy
      Y confirma que sale
      Entonces la ventana de salir avisa de que algo falló
      Cuando confirma que sale
      Entonces ve la pantalla de quien salió de "Taller"

    Escenario: Si su membresía cambió a la vez, se le dice y sigue dentro
      Dado que "andres.v" ya inició sesión en el navegador
      Y que el servidor responde a la salida con el error "changed_meanwhile"
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y confirma que sale
      Entonces la ventana de salir avisa de que algo cambió
      Y trabaja en "Taller" como admin

    Escenario: Si lo expulsaron mientras tanto, ve que lo expulsaron
      Dado que "pedro.r" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y en el servidor expulsan a "pedro.r" de "Taller"
      Y confirma que sale
      Entonces ve el aviso de que ya no pertenece a "Taller"

    Escenario: Si mientras tanto pasó a ser owner, se le dice que transfiera antes
      Dado que "andres.v" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y "andres.v" pasa a ser owner en el servidor en lugar de "lucia.m"
      Y confirma que sale
      Entonces el modal se cierra
      Y ve el aviso de que antes tiene que transferir la propiedad

    Escenario: Si le quitan el papel de admin con la ventana abierta, puede salir igual
      Dado que "andres.v" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y le quitan el papel de admin a "andres.v" en el servidor
      Y abre el menú de la persona
      Y confirma que sale
      Entonces ve la pantalla de quien salió de "Taller"

    Escenario: Mientras se envía no se cierra ni se envía otra vez
      Dado que "pedro.r" ya inició sesión en el navegador
      Y que el servidor tarda en responder
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y confirma que sale
      Y confirma que sale
      Y pulsa «Cancelar»
      Y llega la respuesta
      Entonces ve la pantalla de quien salió de "Taller"
      Y se envía una sola petición para salir

    Escenario: Si se va a otra página mientras se envía, sale igual
      Dado que "pedro.r" ya inició sesión en el navegador
      Y que el servidor tarda en responder
      Cuando abre la pestaña Organización
      Y pulsa «Salir de la organización»
      Y confirma que sale
      Y abre Mi cuenta
      Y llega la respuesta
      Entonces ve la pantalla de quien salió de "Taller"

    Escenario: Otra pestaña abierta dice que salió, no que lo expulsaron
      Dado la organización "Otra"
      Y que "pedro.r" pertenece a "Otra"
      Y que "pedro.r" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Cuando "pedro.r" sale de "Otra" en otra pestaña
      Y abre el menú de la persona
      Entonces trabaja en "Taller" como miembro
      Y ve el aviso de que salió de "Otra"

  Regla: Quien administra ve quién salió y puede impedir que vuelva

    Antecedentes:
      Dado que "pedro.r" salió antes de "Taller" en el servidor

    Escenario: Está en «Salieron», sin su correo y sin otras acciones
      Dado que "lucia.m" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Entonces "pedro.r" no aparece entre los activos
      Y el filtro «Salieron» tiene 1
      Cuando elige el filtro de estado «Salieron»
      Entonces ve a "pedro.r" entre quienes salieron, sin su correo
      Y la fila de "pedro.r" solo ofrece impedir que vuelva

    Escenario: Impide que vuelva y se le ofrece un código nuevo del equipo
      Dado que "lucia.m" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y elige el filtro de estado «Salieron»
      Y elige «Impedir que vuelva» en la fila de "pedro.r"
      Y confirma la expulsión
      Entonces "pedro.r" está expulsado de "Taller" en el servidor
      Y ve el aviso de que "pedro.r" puede tener aún el código del equipo

    Escenario: Al expulsar a un miembro también se recuerda el código del equipo
      Dado que "andres.v" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Y elige «Expulsar» en la fila de "marta.g"
      Y confirma la expulsión
      Entonces ve el aviso de que "marta.g" puede tener aún el código del equipo

    Escenario: Un miembro no sabe quién salió
      Dado que "marta.g" ya inició sesión en el navegador
      Cuando abre la pestaña Organización
      Entonces el filtro «Salieron» tiene 0
