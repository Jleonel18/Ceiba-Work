# language: es
@E1-3 @E13-3
Característica: Iniciar sesión desde la interfaz web
  Como usuario
  quiero iniciar sesión con mi nombre de usuario y mi contraseña
  para trabajar en los proyectos de mi organización.

  La pantalla sigue el mockup aprobado docs/mockups/login.html (D32). La
  interfaz habla con el sistema solo por el puerto Gateway (D31) y pone ella
  los textos de cada código de error. Las credenciales incorrectas,
  too_many_attempts y too_many_requests llevan el mismo aviso genérico, sin
  decir cuál fue la causa; solo server_busy tiene un aviso propio, porque no
  depende de lo que escribió la persona (D32, «Cerrado después»).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "lucia.m" pertenece a "Taller Norte" con la contraseña "correcta-larga-1"

  # Entrar

  Escenario: Entrar lleva a Mis proyectos de su organización
    Dado que nadie ha iniciado sesión en el navegador
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Entonces ve Mis proyectos de "Taller Norte"
    Y la cabecera muestra a "lucia.m"

  Escenario: Sin sesión, Mis proyectos lleva al inicio de sesión
    Dado que nadie ha iniciado sesión en el navegador
    Cuando abre Mis proyectos
    Entonces ve la pantalla de inicio de sesión

  Escenario: Con una sesión abierta, el inicio de sesión lleva a Mis proyectos
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pantalla de inicio de sesión
    Entonces ve Mis proyectos de "Taller Norte"

  Escenario: Una sesión que vence mientras se usa devuelve al inicio de sesión
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que su sesión vence
    Cuando abre Mis proyectos
    Entonces ve la pantalla de inicio de sesión

  Escenario: Al volver tras una sesión vencida se explica por qué
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que su sesión vence
    Cuando abre Mis proyectos
    Entonces ve el aviso de sesión terminada

  Escenario: Quien fue expulsado de su única organización no entra en ella
    Dado que "lucia.m" fue expulsada de "Taller Norte"
    Y que nadie ha iniciado sesión en el navegador
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Entonces ve el aviso de que ya no pertenece a "Taller Norte"
    Y no ve Mis proyectos

  # Datos del formulario

  Esquema del escenario: No se envía el formulario con un campo vacío
    Dado que nadie ha iniciado sesión en el navegador
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "<usuario>" y la contraseña "<contraseña>"
    Y pulsa «Entrar»
    Entonces no se envía ninguna petición de inicio de sesión
    Y el campo «<campo>» queda señalado como obligatorio

    Ejemplos:
      | usuario | contraseña       | campo             |
      |         | correcta-larga-1 | Nombre de usuario |
      | lucia.m |                  | Contraseña        |

  Escenario: Mientras se comprueba la contraseña no se puede volver a enviar
    Dado que nadie ha iniciado sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Entonces el botón «Entrar» no se puede pulsar hasta que llega la respuesta
    Y se envía una sola petición de inicio de sesión

  # Errores (D28, D32)

  @E1-11
  Esquema del escenario: Un mismo aviso genérico sin decir la causa
    Dado que nadie ha iniciado sesión en el navegador
    Y que el servidor responde al inicio de sesión con el error "<código>"
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "<contraseña>"
    Y pulsa «Entrar»
    Entonces ve el aviso genérico de inicio de sesión
    Y sigue en la pantalla de inicio de sesión
    Y el nombre de usuario sigue escrito y la contraseña está vacía

    Ejemplos:
      | código              | contraseña       |
      | invalid_credentials | incorrecta-1234  |
      | too_many_attempts   | correcta-larga-1 |
      | too_many_requests   | correcta-larga-1 |

  Escenario: El servidor ocupado tiene su propio aviso
    Dado que nadie ha iniciado sesión en el navegador
    Y que el servidor responde al inicio de sesión con el error "server_busy"
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Entonces ve el aviso de servidor ocupado
    Y sigue en la pantalla de inicio de sesión
    Y el nombre de usuario y la contraseña siguen escritos

  Escenario: Volver a intentarlo quita el aviso anterior
    Dado que nadie ha iniciado sesión en el navegador
    Y que el servidor responde al inicio de sesión con el error "invalid_credentials"
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "incorrecta-1234"
    Y pulsa «Entrar»
    Y escribe la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Entonces ve Mis proyectos de "Taller Norte"

  # Enlaces de la pantalla

  Escenario: La pantalla dice en qué servidor se entra
    Dado que nadie ha iniciado sesión en el navegador
    Y que la interfaz se sirve desde "ceiba.tallernorte.local"
    Cuando abre la pantalla de inicio de sesión
    Entonces ve que entra en "ceiba.tallernorte.local" con su nombre de usuario

  Escenario: La pantalla ofrece registrarse y recuperar la contraseña
    Dado que nadie ha iniciado sesión en el navegador
    Cuando abre la pantalla de inicio de sesión
    Entonces ve el enlace «Registrarme con el código del equipo» (E1-2)
    Y ve el enlace «Usar un código» para restablecer la contraseña (E1-6)
