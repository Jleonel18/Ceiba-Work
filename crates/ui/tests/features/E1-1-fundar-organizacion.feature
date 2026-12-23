# language: es
@E1-1 @E13-3
Característica: Fundar la organización desde la interfaz web
  Como primera persona en un servidor nuevo
  quiero crear mi cuenta y la organización de mi equipo desde el navegador
  para quedar como su owner y empezar a trabajar.

  La pantalla sigue el mockup aprobado docs/mockups/fundar-organizacion.html
  (D36). Al arrancar, la interfaz pregunta al servidor si ya tiene
  organización: si no la tiene, cualquier dirección lleva a fundar, después
  de las preguntas de E11-4; si ya la tiene, fundar lleva al inicio de sesión. Fundar deja la sesión abierta.

  # Llegar

  Escenario: En un servidor nuevo, cualquier dirección lleva a fundar la organización
    Dado un servidor sin organización
    Cuando abre Mis proyectos
    Entonces ve la pregunta de cómo usará Ceiba

  Escenario: En un servidor nuevo, el inicio de sesión también lleva a fundar
    Dado un servidor sin organización
    Cuando abre la pantalla de inicio de sesión
    Entonces ve la pregunta de cómo usará Ceiba

  Escenario: En un servidor nuevo, el registro también lleva a fundar
    Dado un servidor sin organización
    Cuando abre la pantalla de registro
    Entonces ve la pregunta de cómo usará Ceiba

  Escenario: En un servidor que ya tiene organización, fundar lleva al inicio de sesión
    Dado la organización "Taller Norte"
    Y que nadie ha iniciado sesión en el navegador
    Cuando abre la pantalla para fundar la organización
    Entonces ve la pantalla de inicio de sesión

  Escenario: Si no se supo si el servidor es nuevo, volver a fundar lo pregunta otra vez
    Dado un servidor sin organización
    Y que el servidor falla una vez al decir si tiene organización
    Cuando abre la pantalla para fundar la organización
    Entonces ve la pantalla de inicio de sesión
    Cuando abre la pantalla para fundar la organización
    Entonces ve la pregunta de cómo usará Ceiba

  Escenario: Si no se supo si el servidor es nuevo, intentar entrar lo pregunta otra vez
    Dado un servidor sin organización
    Y que el servidor falla una vez al decir si tiene organización
    Cuando abre la pantalla para fundar la organización
    Entonces ve la pantalla de inicio de sesión
    Cuando escribe el nombre de usuario "lucia.m" y la contraseña "Ceiba-2026!"
    Y pulsa «Entrar»
    Entonces ve la pregunta de cómo usará Ceiba

  Escenario: Si no se supo si el servidor es nuevo, pulsar «Entrar» sin escribir nada también lo pregunta
    Dado un servidor sin organización
    Y que el servidor falla una vez al decir si tiene organización
    Cuando abre la pantalla para fundar la organización
    Entonces ve la pantalla de inicio de sesión
    Cuando pulsa «Entrar»
    Entonces ve la pregunta de cómo usará Ceiba

  # Fundar

  Escenario: Fundar crea la organización y abre Mis proyectos con la sesión abierta
    Dado un servidor sin organización
    Cuando abre la pantalla para fundar la organización
    Y responde que usará Ceiba en equipo, sin plugins
    Y escribe la organización "Taller Norte", el nombre de usuario "lucia.m", el correo "lucia@tallernorte.mx" y la contraseña "Ceiba-2026!"
    Y pulsa «Crear la organización»
    Entonces ve Mis proyectos de "Taller Norte"
    Y la cabecera muestra a "lucia.m"
    Y "lucia.m" es owner de "Taller Norte" en el servidor

  Escenario: Mientras se funda, el botón no se puede pulsar otra vez
    Dado un servidor sin organización
    Y que el servidor tarda en responder
    Cuando abre la pantalla para fundar la organización
    Y responde que usará Ceiba en equipo, sin plugins
    Y escribe la organización "Taller Norte", el nombre de usuario "lucia.m", el correo "lucia@tallernorte.mx" y la contraseña "Ceiba-2026!"
    Y pulsa «Crear la organización»
    Y pulsa «Crear la organización»
    Entonces el formulario está enviándose
    Y se envía una sola petición para fundar la organización

  # Datos del formulario

  Esquema del escenario: No se envía el formulario con un campo vacío
    Dado un servidor sin organización
    Cuando abre la pantalla para fundar la organización
    Y responde que usará Ceiba en equipo, sin plugins
    Y escribe la organización "<organización>", el nombre de usuario "<usuario>", el correo "<correo>" y la contraseña "<contraseña>"
    Y pulsa «Crear la organización»
    Entonces no se envía ninguna petición para fundar la organización
    Y el campo «<campo>» queda señalado como obligatorio

    Ejemplos:
      | organización | usuario | correo               | contraseña  | campo                     |
      |              | lucia.m | lucia@tallernorte.mx | Ceiba-2026! | Nombre de la organización |
      | Taller Norte |         | lucia@tallernorte.mx | Ceiba-2026! | Nombre de usuario         |
      | Taller Norte | lucia.m |                      | Ceiba-2026! | Correo                    |
      | Taller Norte | lucia.m | lucia@tallernorte.mx |             | Contraseña                |

  Esquema del escenario: Un dato que no cumple las reglas se señala en su campo
    Dado un servidor sin organización
    Y que el servidor responde a fundar la organización con el error "<error>"
    Cuando abre la pantalla para fundar la organización
    Y responde que usará Ceiba en equipo, sin plugins
    Y escribe la organización "Taller Norte", el nombre de usuario "lucia.m", el correo "lucia@tallernorte.mx" y la contraseña "Ceiba-2026!"
    Y pulsa «Crear la organización»
    Entonces el campo «<campo>» muestra el error "<error>"
    Y lo escrito sigue en el formulario

    Ejemplos:
      | error                      | campo                     |
      | organization_name_too_long | Nombre de la organización |
      | username_invalid_start     | Nombre de usuario         |
      | username_too_short         | Nombre de usuario         |
      | email_malformed            | Correo                    |
      | password_too_short         | Contraseña                |
      | password_missing_symbol    | Contraseña                |

  Escenario: Si otra persona fundó la organización mientras tanto, se dice
    Dado un servidor sin organización
    Y que el servidor responde a fundar la organización con el error "registration_closed"
    Cuando abre la pantalla para fundar la organización
    Y responde que usará Ceiba en equipo, sin plugins
    Y escribe la organización "Taller Norte", el nombre de usuario "lucia.m", el correo "lucia@tallernorte.mx" y la contraseña "Ceiba-2026!"
    Y pulsa «Crear la organización»
    Entonces ve el aviso de que el servidor ya tiene organización
    Cuando vuelve a iniciar sesión
    Entonces ve la pantalla de inicio de sesión
