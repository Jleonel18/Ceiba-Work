# language: es
@E1-6 @E13-3
Característica: Elegir una contraseña nueva con un código de un solo uso
  Como miembro que olvidó su contraseña
  quiero usar el código de un solo uso que me dio un admin
  para elegir una contraseña nueva sin que nadie más la conozca.

  La pantalla sigue el mockup aprobado docs/mockups/codigo-un-solo-uso.html
  (D36). El inicio de sesión ya la enlaza. El código se muestra en grupos
  para leerlo mejor; los espacios no cuentan al enviarlo.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "pedro.r" pertenece a "Taller Norte"
    Y que un admin dio a "pedro.r" el código de un solo uso "9f3c1a7e0b44d2c8"
    Y que nadie ha iniciado sesión en el navegador

  Escenario: Desde el inicio de sesión se llega a usar un código
    Cuando abre la pantalla de inicio de sesión
    Y sigue el enlace «Usar un código»
    Entonces ve la pantalla para usar un código de un solo uso

  Escenario: Con el código, la persona elige una contraseña nueva y después entra con ella
    Cuando abre la pantalla para usar un código de un solo uso
    Y escribe el código "9f3c1a7e 0b44d2c8" y la contraseña nueva "Rio-Bravo-9!"
    Y pulsa «Guardar la contraseña»
    Entonces ve que la contraseña cambió
    Y se envió el código "9f3c1a7e0b44d2c8", sin espacios
    Cuando vuelve a iniciar sesión
    Y escribe el nombre de usuario "pedro.r" y la contraseña "Rio-Bravo-9!"
    Y pulsa «Entrar»
    Entonces ve Mis proyectos de "Taller Norte"

  Escenario: Un código que no vale se dice sin borrar lo escrito
    Cuando abre la pantalla para usar un código de un solo uso
    Y escribe el código "0000aaaa" y la contraseña nueva "Rio-Bravo-9!"
    Y pulsa «Guardar la contraseña»
    Entonces ve el aviso de que el código no vale
    Y lo escrito sigue en el formulario

  Esquema del escenario: Una contraseña que no cumple las reglas se señala en su campo
    Dado que el servidor responde a usar el código con el error "<error>"
    Cuando abre la pantalla para usar un código de un solo uso
    Y escribe el código "9f3c1a7e0b44d2c8" y la contraseña nueva "Rio-Bravo-9!"
    Y pulsa «Guardar la contraseña»
    Entonces el campo «Contraseña nueva» muestra el error "<error>"

    Ejemplos:
      | error                      |
      | password_too_short         |
      | password_missing_uppercase |
      | password_missing_lowercase |
      | password_missing_symbol    |

  Esquema del escenario: No se envía el formulario con un campo vacío
    Cuando abre la pantalla para usar un código de un solo uso
    Y escribe el código "<código>" y la contraseña nueva "<contraseña>"
    Y pulsa «Guardar la contraseña»
    Entonces no se envía ninguna petición para usar el código
    Y el campo «<campo>» queda señalado como obligatorio

    Ejemplos:
      | código           | contraseña   | campo                 |
      |                  | Rio-Bravo-9! | Código de un solo uso |
      | 9f3c1a7e0b44d2c8 |              | Contraseña nueva      |
