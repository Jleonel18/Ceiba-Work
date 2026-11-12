# language: es
@E1-6
Característica: Restablecer la contraseña de un usuario
  Como admin del servidor
  quiero restablecer la contraseña de un usuario
  para que pueda volver a entrar si la olvidó.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que el reloj marca "2026-11-10T15:00:00Z"
    Y que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"

  Escenario: El admin restablece la contraseña y la nueva sirve para iniciar sesión
    Cuando "ana" restablece la contraseña de "luis" a "Clave-Nueva-1"
    Entonces "luis" puede iniciar sesión con la contraseña "Clave-Nueva-1"
    Pero "luis" no puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Y la contraseña guardada de la cuenta "luis" no es "Clave-Nueva-1"

  Escenario: Restablecer la contraseña emite un evento de dominio
    Cuando "ana" restablece la contraseña de "luis" a "Clave-Nueva-1"
    Entonces se emite el evento "PasswordReset" para la cuenta "luis"

  Escenario: Restablecer la contraseña cierra todas las sesiones de esa cuenta
    Dado que "luis" inició sesión desde "portátil"
    Y que "luis" inició sesión desde "teléfono"
    Cuando "ana" restablece la contraseña de "luis" a "Clave-Nueva-1"
    Entonces la sesión del "portátil" ya no sirve
    Y la sesión del "teléfono" ya no sirve
    Y se emiten 2 eventos "SessionRevoked" para la cuenta "luis"

  Escenario: Restablecer la contraseña no toca las sesiones de otras cuentas
    Dado que "ana" inició sesión desde "navegador"
    Cuando "ana" restablece la contraseña de "luis" a "Clave-Nueva-1"
    Entonces con la sesión del "navegador" se reconoce a "ana"

  Escenario: Quien no es admin del servidor no puede restablecer contraseñas
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" inició sesión desde "portátil"
    Cuando "marta" intenta restablecer la contraseña de "luis" a "Clave-Nueva-1"
    Entonces el restablecimiento se rechaza porque no es admin del servidor
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Y con la sesión del "portátil" se reconoce a "luis"
    Y no se emite el evento "PasswordReset"

  Escenario: Un admin del servidor desactivado no puede restablecer contraseñas
    Dado que la cuenta "ana" está desactivada
    Cuando "ana" intenta restablecer la contraseña de "luis" a "Clave-Nueva-1"
    Entonces el restablecimiento se rechaza porque no es admin del servidor
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Y no se emite el evento "PasswordReset"

  Escenario: No se puede restablecer la contraseña de una cuenta que no existe
    Cuando "ana" intenta restablecer la contraseña de "nadie" a "Clave-Nueva-1"
    Entonces el restablecimiento se rechaza porque la cuenta no existe

  Escenario: El admin no restablece su propia contraseña, la cambia
    Cuando "ana" intenta restablecer la contraseña de "ana" a "Clave-Nueva-1"
    Entonces el restablecimiento se rechaza porque es su propia cuenta
    Y "ana" puede iniciar sesión con la contraseña "Clave-de-Prueba"

  Esquema del escenario: Se rechaza una contraseña nueva que no cumple las reglas
    Dado que "luis" inició sesión desde "portátil"
    Cuando "ana" intenta restablecer la contraseña de "luis" a "<nueva>"
    Entonces el restablecimiento se rechaza porque la contraseña nueva <motivo>
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Y con la sesión del "portátil" se reconoce a "luis"
    Y no se emite el evento "PasswordReset"

    Ejemplos:
      | nueva        | motivo                       |
      | Ab-1x        | tiene menos de 8 caracteres  |
      | clave-de-ana | no tiene una letra mayúscula |
      | CLAVE-DE-ANA | no tiene una letra minúscula |
      | ClaveDeAna   | no tiene un símbolo especial |
