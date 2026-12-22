# language: es
@E1-4
Característica: Cambiar la contraseña
  Como usuario
  quiero cambiar mi contraseña.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que el reloj marca "2026-11-10T15:00:00Z"
    Y que "ana" ya creó la primera cuenta
    Y que "ana" inició sesión desde "portátil"

  Escenario: Cambiar la contraseña
    Cuando "ana" cambia su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Entonces "ana" puede iniciar sesión con la contraseña "Otra-Clave-Nueva"
    Pero "ana" no puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Y la contraseña guardada de la cuenta "ana" no es "Otra-Clave-Nueva"

  Escenario: Cambiar la contraseña emite un evento de dominio
    Cuando "ana" cambia su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Entonces se emite el evento "PasswordChanged" para la cuenta "ana"

  Escenario: Cambiar la contraseña cierra las demás sesiones y deja la actual
    Dado que "ana" inició sesión desde "teléfono"
    Y que "ana" inició sesión desde "navegador"
    Cuando "ana" cambia su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Entonces la sesión del "teléfono" ya no sirve
    Y la sesión del "navegador" ya no sirve
    Y con la sesión del "portátil" se reconoce a "ana"
    Y el cambio indica que la sesión actual sigue abierta
    Y se emiten 2 eventos "SessionRevoked" para la cuenta "ana"

  Escenario: Cambiar la contraseña no toca las sesiones de otra persona
    Dado que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" inició sesión desde "teléfono"
    Cuando "ana" cambia su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Entonces con la sesión del "teléfono" se reconoce a "luis"
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"

  Escenario: Se rechaza el cambio si la contraseña actual no es correcta
    Dado que "ana" inició sesión desde "teléfono"
    Cuando "ana" intenta cambiar su contraseña desde "portátil" de "Clave-de-Otra" a "Otra-Clave-Nueva"
    Entonces el cambio se rechaza porque la contraseña actual no es correcta
    Y no se emite el evento "PasswordChanged"
    Y con la sesión del "teléfono" se reconoce a "ana"
    Y "ana" puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Pero "ana" no puede iniciar sesión con la contraseña "Otra-Clave-Nueva"

  Escenario: Tras cinco contraseñas actuales equivocadas hay que esperar, aunque la siguiente sea la buena
    Dado que "ana" falló 5 veces seguidas la contraseña actual desde "portátil" al cambiarla
    Cuando "ana" intenta cambiar su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Entonces el cambio se rechaza porque hay demasiados intentos hasta el "2026-11-10T15:01:00Z"
    Y no se emite el evento "PasswordChanged"
    Y con la sesión del "portátil" se reconoce a "ana"

  Escenario: Pasada la espera se puede cambiar la contraseña
    Dado que "ana" falló 5 veces seguidas la contraseña actual desde "portátil" al cambiarla
    Y que pasan 60 segundos
    Cuando "ana" cambia su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Entonces "ana" puede iniciar sesión con la contraseña "Otra-Clave-Nueva"

  Escenario: Acertar la contraseña actual pone la cuenta de fallos a cero
    Dado que "ana" falló 4 veces seguidas la contraseña actual desde "portátil" al cambiarla
    Y que "ana" acierta la contraseña actual desde "portátil" con una nueva que no cumple las reglas
    Y que "ana" falló 4 veces seguidas la contraseña actual desde "portátil" al cambiarla
    Cuando "ana" cambia su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Entonces "ana" puede iniciar sesión con la contraseña "Otra-Clave-Nueva"

  Escenario: Sin dispositivo conocido, los fallos al cambiarla cuentan con los de iniciar sesión
    Dado que "ana" falló 3 veces seguidas la contraseña actual sin dispositivo conocido al cambiarla
    Cuando "ana" falla 2 veces seguidas al iniciar sesión
    Y "ana" inicia sesión desde "otro equipo" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos hasta el "2026-11-10T15:01:00Z"

  Esquema del escenario: Se rechaza una contraseña nueva que no cumple las reglas
    Dado que "ana" inició sesión desde "teléfono"
    Cuando "ana" intenta cambiar su contraseña desde "portátil" de "Clave-de-Prueba" a "<nueva>"
    Entonces el cambio se rechaza porque la contraseña nueva <motivo>
    Y no se emite el evento "PasswordChanged"
    Y con la sesión del "teléfono" se reconoce a "ana"
    Y "ana" puede iniciar sesión con la contraseña "Clave-de-Prueba"

    Ejemplos:
      | nueva        | motivo                       |
      | Ab-1x        | tiene menos de 8 caracteres  |
      | clave-de-ana | no tiene una letra mayúscula |
      | CLAVE-DE-ANA | no tiene una letra minúscula |
      | ClaveDeAna   | no tiene un símbolo especial |

  Escenario: Se rechaza una contraseña nueva igual a la actual
    Dado que "ana" inició sesión desde "teléfono"
    Cuando "ana" intenta cambiar su contraseña desde "portátil" de "Clave-de-Prueba" a "Clave-de-Prueba"
    Entonces el cambio se rechaza porque la contraseña nueva es igual a la actual
    Y no se emite el evento "PasswordChanged"
    Y con la sesión del "teléfono" se reconoce a "ana"

  Escenario: Una sesión que se cuela con la contraseña anterior durante el cambio no sirve
    Cuando "ana" cambia su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-Nueva" mientras alguien inicia sesión desde "otro equipo" con la contraseña anterior
    Entonces la sesión del "otro equipo" ya no sirve
    Y con la sesión del "portátil" se reconoce a "ana"

  Escenario: Dos cambios de contraseña a la vez no se pisan
    Dado que "ana" inició sesión desde "teléfono"
    Cuando "ana" cambia su contraseña a la vez desde "portátil" a "Otra-Clave-Nueva" y desde "teléfono" a "Clave-Distinta-2"
    Entonces solo uno de los dos cambios se acepta
    Y el otro cambio se rechaza porque la contraseña cambió mientras tanto
    Y el cambio aceptado indica que hay que volver a iniciar sesión
    Y se emite un solo evento "PasswordChanged" para la cuenta "ana"
    Y "ana" puede iniciar sesión con una sola de las contraseñas "Otra-Clave-Nueva" y "Clave-Distinta-2"
    Y "ana" no puede iniciar sesión con la contraseña "Clave-de-Prueba"
