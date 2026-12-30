# language: es
@E1-10 @E13-3
Característica: Desactivar y reactivar mi cuenta desde la interfaz web
  Como usuario
  quiero desactivar mi propia cuenta en todo el servidor
  y poder volver con mi nombre de usuario y mi contraseña.

  Se desactiva al final de Mi cuenta, en una ventana que explica lo que
  pasa y pide la contraseña; se reactiva desde el inicio de sesión (D103).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario  | papel   | correo                | expulsado |
      | lucia.m  | owner   | lucia@tallernorte.mx  | no        |
      | andres.v | admin   | andres@tallernorte.mx | no        |
      | pedro.r  | miembro | pedro@tallernorte.mx  | no        |
      | sofia.t  | miembro | sofia@tallernorte.mx  | no        |
    Y que "pedro.r" pertenece a "Taller Norte" con la contraseña "Ceiba-2026!"

  # Desactivar

  Escenario: Se desactiva con la contraseña y se sale
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mi cuenta
    Y pulsa «Desactivar mi cuenta»
    Entonces ve la ventana para desactivar su cuenta
    Cuando escribe la contraseña "Ceiba-2026!" en la ventana para desactivar
    Y confirma que desactiva su cuenta
    Entonces ve la pantalla de inicio de sesión
    Y ve el aviso de que su cuenta quedó desactivada
    Y la cuenta de "pedro.r" está desactivada en el servidor

  Escenario: Cancelar no desactiva nada
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mi cuenta
    Y pulsa «Desactivar mi cuenta»
    Y escribe la contraseña "Ceiba-2026!" en la ventana para desactivar
    Y cancela el modal
    Entonces no ve la ventana para desactivar su cuenta
    Y no se envía ninguna petición para desactivar la cuenta
    Cuando pulsa «Desactivar mi cuenta»
    Entonces la contraseña de la ventana para desactivar está vacía

  Escenario: Sin contraseña no se envía
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mi cuenta
    Y pulsa «Desactivar mi cuenta»
    Y confirma que desactiva su cuenta
    Entonces no se envía ninguna petición para desactivar la cuenta
    Y la ventana para desactivar pide la contraseña

  Escenario: Una contraseña incorrecta se señala en la ventana
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mi cuenta
    Y pulsa «Desactivar mi cuenta»
    Y escribe la contraseña "no-es-esta" en la ventana para desactivar
    Y confirma que desactiva su cuenta
    Entonces la ventana para desactivar dice que la contraseña no es correcta
    Y la cuenta de "pedro.r" está activa en el servidor

  @E1-11
  Escenario: Tras demasiados intentos se dice que hay que esperar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor responde a desactivar la cuenta con el error "too_many_attempts"
    Cuando abre Mi cuenta
    Y pulsa «Desactivar mi cuenta»
    Y escribe la contraseña "Ceiba-2026!" en la ventana para desactivar
    Y confirma que desactiva su cuenta
    Entonces la ventana para desactivar dice que hay que esperar

  Escenario: Sin respuesta del servidor se dice y se puede reintentar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor falla una vez al desactivar la cuenta
    Cuando abre Mi cuenta
    Y pulsa «Desactivar mi cuenta»
    Y escribe la contraseña "Ceiba-2026!" en la ventana para desactivar
    Y confirma que desactiva su cuenta
    Entonces la ventana para desactivar dice que el servidor no respondió
    Cuando confirma que desactiva su cuenta
    Entonces ve el aviso de que su cuenta quedó desactivada

  Escenario: Mientras se envía no se cierra ni se repite
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre Mi cuenta
    Y pulsa «Desactivar mi cuenta»
    Y escribe la contraseña "Ceiba-2026!" en la ventana para desactivar
    Y confirma que desactiva su cuenta
    Y confirma que desactiva su cuenta
    Y cancela el modal
    Entonces ve la ventana para desactivar su cuenta
    Y se envía una sola petición para desactivar la cuenta

  # El owner

  Escenario: El owner ve qué organización tiene que transferir antes
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre Mi cuenta
    Entonces ve que antes tiene que transferir la propiedad de "Taller Norte"
    Cuando pulsa «Desactivar mi cuenta»
    Entonces no ve la ventana para desactivar su cuenta

  Escenario: Quien se volvió owner mientras tanto se entera al confirmar
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre Mi cuenta
    Y pulsa «Desactivar mi cuenta»
    Y en el servidor "lucia.m" le pasa la propiedad a "andres.v"
    Y escribe su contraseña en la ventana para desactivar
    Y confirma que desactiva su cuenta
    Entonces no ve la ventana para desactivar su cuenta
    Y ve que antes tiene que transferir la propiedad de "Taller Norte"
    Y la cuenta de "andres.v" está activa en el servidor

  # Reactivar

  Escenario: Al entrar se le dice que está desactivada y puede reactivarla
    Dado que "pedro.r" desactivó su cuenta
    Y que nadie ha iniciado sesión en el navegador
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "pedro.r" y la contraseña "Ceiba-2026!"
    Y pulsa «Entrar»
    Entonces ve que su cuenta está desactivada y puede reactivarla
    Y la cuenta de "pedro.r" está desactivada en el servidor
    Cuando pulsa «Reactivar y entrar»
    Entonces ve Mis proyectos de "Taller Norte"
    Y la cuenta de "pedro.r" está activa en el servidor

  Escenario: Con la contraseña equivocada no se sabe que está desactivada
    Dado que "pedro.r" desactivó su cuenta
    Y que nadie ha iniciado sesión en el navegador
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "pedro.r" y la contraseña "no-es-esta"
    Y pulsa «Entrar»
    Entonces ve el aviso genérico de inicio de sesión
    Y no puede reactivar ninguna cuenta

  Escenario: Cambiar lo escrito retira la oferta de reactivarla
    Dado que "pedro.r" desactivó su cuenta
    Y que nadie ha iniciado sesión en el navegador
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "pedro.r" y la contraseña "Ceiba-2026!"
    Y pulsa «Entrar»
    Y escribe la contraseña "otra"
    Entonces no puede reactivar ninguna cuenta
    Cuando pulsa «Reactivar y entrar»
    Entonces no se envía ninguna petición para reactivar la cuenta

  Escenario: Si algo cambió mientras tanto lo dice y se puede reintentar
    Dado que "pedro.r" desactivó su cuenta
    Y que nadie ha iniciado sesión en el navegador
    Y que el servidor responde a reactivar la cuenta con el error "changed_meanwhile"
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "pedro.r" y la contraseña "Ceiba-2026!"
    Y pulsa «Entrar»
    Y pulsa «Reactivar y entrar»
    Entonces ve en el inicio de sesión que algo cambió mientras tanto
    Cuando pulsa «Entrar»
    Entonces ve que su cuenta está desactivada y puede reactivarla

  # En Organización

  Escenario: Quien desactivó su cuenta aparece como tal, con lo que aún se puede hacer
    Dado que "pedro.r" desactivó su cuenta
    Y que "andres.v" desactivó su cuenta
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces "pedro.r" aparece como desactivada en Organización
    Y "sofia.t" aparece como activa en Organización
    Y la fila de "pedro.r" no ofrece un código de un solo uso
    Y la fila de "pedro.r" no ofrece cambiar el papel
    Y la fila de "pedro.r" no ofrece «Transferir la propiedad»
    Y la fila de "pedro.r" tiene acciones
    Y la fila de "andres.v" ofrece «Quitar como admin»
    Y la fila de "sofia.t" ofrece un código de un solo uso

  Escenario: A quien desactivó su cuenta no se le ofrece para un proyecto
    Dado que en "Taller Norte" existe el proyecto "PC" · "Pintura" con estos miembros:
      | usuario | papel |
      | lucia.m | admin |
    Y que "pedro.r" desactivó su cuenta
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y pulsa «Añadir miembro»
    Entonces puede elegir entre "andres.v" y "sofia.t"
