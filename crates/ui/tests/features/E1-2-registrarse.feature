# language: es
@E1-2 @E13-3
Característica: Registrarse con el código del equipo desde la interfaz web
  Como persona del equipo
  quiero crear mi cuenta con el código del equipo desde el navegador
  para entrar en la organización como miembro.

  La pantalla sigue el mockup aprobado docs/mockups/registro.html (D36). El
  inicio de sesión ya la enlaza. Registrarse deja la sesión abierta.

  Antecedentes:
    Dado la organización "Taller Norte" con el código del equipo "H4NP-7WQC-3MXE"
    Y que nadie ha iniciado sesión en el navegador

  Escenario: Desde el inicio de sesión se llega al registro
    Cuando abre la pantalla de inicio de sesión
    Y sigue el enlace «Registrarme con el código del equipo»
    Entonces ve la pantalla de registro

  Escenario: Registrarse abre Mis proyectos de la organización como miembro
    Cuando abre la pantalla de registro
    Y escribe el código del equipo "h4np7wqc3mxe", el nombre de usuario "pedro.r", el correo "pedro@tallernorte.mx" y la contraseña "Tallado-77!"
    Y pulsa «Crear mi cuenta»
    Entonces ve Mis proyectos de "Taller Norte"
    Y la cabecera muestra a "pedro.r"
    Y "pedro.r" es miembro de "Taller Norte" en el servidor

  Escenario: Con una sesión abierta, el registro lleva a Mis proyectos
    Dado que "lucia.m" pertenece a "Taller Norte"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pantalla de registro
    Entonces ve Mis proyectos de "Taller Norte"

  Escenario: Un código del equipo que no es correcto se dice sin borrar lo escrito
    Cuando abre la pantalla de registro
    Y escribe el código del equipo "AAAA-BBBB-CCCC", el nombre de usuario "pedro.r", el correo "pedro@tallernorte.mx" y la contraseña "Tallado-77!"
    Y pulsa «Crear mi cuenta»
    Entonces ve el aviso de que el código del equipo no es correcto
    Y lo escrito sigue en el formulario

  Esquema del escenario: Un nombre de usuario o un correo que ya existen se señalan en su campo
    Dado que "<usuario existente>" pertenece a "Taller Norte" con el correo "<correo existente>"
    Cuando abre la pantalla de registro
    Y escribe el código del equipo "H4NP-7WQC-3MXE", el nombre de usuario "pedro.r", el correo "pedro@tallernorte.mx" y la contraseña "Tallado-77!"
    Y pulsa «Crear mi cuenta»
    Entonces el campo «<campo>» muestra el error "<error>"

    Ejemplos:
      | usuario existente | correo existente      | campo             | error          |
      | pedro.r           | otro@tallernorte.mx   | Nombre de usuario | username_taken |
      | otro.p            | pedro@tallernorte.mx  | Correo            | email_taken    |

  Esquema del escenario: No se envía el formulario con un campo vacío
    Cuando abre la pantalla de registro
    Y escribe el código del equipo "<código>", el nombre de usuario "<usuario>", el correo "<correo>" y la contraseña "<contraseña>"
    Y pulsa «Crear mi cuenta»
    Entonces no se envía ninguna petición de registro
    Y el campo «<campo>» queda señalado como obligatorio

    Ejemplos:
      | código         | usuario | correo               | contraseña  | campo             |
      |                | pedro.r | pedro@tallernorte.mx | Tallado-77! | Código del equipo |
      | H4NP-7WQC-3MXE |         | pedro@tallernorte.mx | Tallado-77! | Nombre de usuario |
      | H4NP-7WQC-3MXE | pedro.r |                      | Tallado-77! | Correo            |
      | H4NP-7WQC-3MXE | pedro.r | pedro@tallernorte.mx |             | Contraseña        |

