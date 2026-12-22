# language: es
@E1-4 @E13-3
Característica: Cambiar la contraseña desde la interfaz web
  Como usuario
  quiero cambiar mi contraseña escribiendo la actual
  y que se cierren mis demás sesiones.

  Se hace en Mi cuenta (docs/mockups/mi-cuenta.html, D36). Esta sesión
  sigue abierta.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "lucia.m" pertenece a "Taller Norte" con la contraseña "Ceiba-2026!"
    Y que "lucia.m" tiene estas sesiones:
      | dispositivo     | estado | este navegador |
      | Firefox · Linux | activa | sí             |
      | Safari · iPhone | activa | no             |

  Escenario: Cambiar la contraseña cierra las demás sesiones y deja esta abierta
    Cuando abre Mi cuenta
    Y escribe la contraseña actual "Ceiba-2026!" y la nueva "Otra-Clave-7!"
    Y pulsa «Cambiar la contraseña»
    Entonces ve el aviso de que la contraseña cambió
    Y los campos de contraseña quedan vacíos
    Y la sesión "Safari · iPhone" aparece cerrada
    Y sigue en Mi cuenta

  Escenario: Una contraseña actual incorrecta se señala en su campo
    Cuando abre Mi cuenta
    Y escribe la contraseña actual "no-es-esta" y la nueva "Otra-Clave-7!"
    Y pulsa «Cambiar la contraseña»
    Entonces el campo «Contraseña actual» muestra el error "wrong_current_password"
    Y la sesión "Safari · iPhone" aparece activa

  @E1-11
  Escenario: Tras demasiados intentos se dice que hay que esperar
    Dado que el servidor responde a cambiar la contraseña con el error "too_many_attempts"
    Cuando abre Mi cuenta
    Y escribe la contraseña actual "Ceiba-2026!" y la nueva "Otra-Clave-7!"
    Y pulsa «Cambiar la contraseña»
    Entonces ve el aviso de que hay demasiados intentos y tiene que esperar

  Esquema del escenario: Una contraseña nueva que no vale se señala en su campo
    Dado que el servidor responde a cambiar la contraseña con el error "<error>"
    Cuando abre Mi cuenta
    Y escribe la contraseña actual "Ceiba-2026!" y la nueva "Otra-Clave-7!"
    Y pulsa «Cambiar la contraseña»
    Entonces el campo «Contraseña nueva» muestra el error "<error>"

    Ejemplos:
      | error                     |
      | password_too_short        |
      | password_missing_symbol   |
      | same_as_current_password  |

  Esquema del escenario: No se envía el formulario con un campo vacío
    Cuando abre Mi cuenta
    Y escribe la contraseña actual "<actual>" y la nueva "<nueva>"
    Y pulsa «Cambiar la contraseña»
    Entonces no se envía ninguna petición para cambiar la contraseña
    Y el campo «<campo>» queda señalado como obligatorio

    Ejemplos:
      | actual      | nueva         | campo             |
      |             | Otra-Clave-7! | Contraseña actual |
      | Ceiba-2026! |               | Contraseña nueva  |
