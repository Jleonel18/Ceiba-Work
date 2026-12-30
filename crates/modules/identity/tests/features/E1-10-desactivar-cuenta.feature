# language: es
@E1-10
Característica: Desactivar y reactivar mi cuenta
  Como usuario
  quiero desactivar mi propia cuenta en todo el servidor y poder reactivarla
  con mi nombre de usuario y mi contraseña
  para dejar de usar Ceiba sin perder lo que hice (D103).

  Si soy owner de una organización, antes tengo que transferir la propiedad.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que el reloj marca "2026-12-30T10:00:00Z"
    Y que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" inició sesión desde "portátil"

  # --- Desactivar ---

  Escenario: Un miembro desactiva su cuenta con su contraseña
    Cuando "luis" desactiva su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces la cuenta "luis" queda desactivada
    Y se emite un solo evento "AccountDeactivated" para la cuenta "luis"
    Y "luis" no puede trabajar en los proyectos de la organización

  Escenario: Con una contraseña equivocada no se desactiva
    Cuando "luis" intenta desactivar su cuenta desde "portátil" con la contraseña "Clave-de-Otra"
    Entonces la desactivación se rechaza porque la contraseña no es correcta
    Y la cuenta "luis" sigue activa
    Y no se emite el evento "AccountDeactivated"

  Escenario: Las contraseñas equivocadas cuentan como intentos seguidos
    Dado que "luis" falló 5 veces seguidas la contraseña al desactivar su cuenta desde "portátil"
    Cuando "luis" intenta desactivar su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces la desactivación se rechaza porque hay demasiados intentos
    Y la cuenta "luis" sigue activa

  Escenario: Con una sesión cerrada no se desactiva
    Dado que "luis" cerró la sesión del "portátil"
    Cuando "luis" intenta desactivar su cuenta con la sesión cerrada del "portátil"
    Entonces la desactivación se rechaza porque la sesión ya no sirve
    Y la cuenta "luis" sigue activa

  # --- El owner ---

  Escenario: El owner tiene que transferir antes la propiedad
    Dado que "ana" inició sesión desde "torre"
    Cuando "ana" intenta desactivar su cuenta desde "torre" con la contraseña "Clave-de-Prueba"
    Entonces la desactivación se rechaza porque es owner de "Ceiba"
    Y la cuenta "ana" sigue activa

  Escenario: Ser owner de otra organización también lo impide
    Dado que "luis" también es owner de otra organización
    Cuando "luis" intenta desactivar su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces la desactivación se rechaza porque es owner de "Otra"

  Escenario: Quien transfirió la propiedad ya puede desactivarse
    Dado que "ana" inició sesión desde "torre"
    Y que "ana" ofreció la propiedad a "luis"
    Cuando "luis" acepta la propiedad
    Y "ana" desactiva su cuenta desde "torre" con la contraseña "Clave-de-Prueba"
    Entonces la cuenta "ana" queda desactivada
    Y el owner de la organización es "luis"

  Escenario: Aceptar la propiedad y desactivarse a la vez
    Dado que "ana" ofreció la propiedad a "luis"
    Cuando "luis" acepta la propiedad y desactiva su cuenta desde "portátil" a la vez
    Entonces solo se guarda una de las dos cosas
    Y la organización tiene un owner con la cuenta activa

  # --- Lo que se cierra ---

  Escenario: Se cierran las sesiones de todos los dispositivos
    Dado que "luis" inició sesión desde "móvil"
    Cuando "luis" desactiva su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces la sesión del "portátil" ya no sirve
    Y la sesión del "móvil" ya no sirve
    Y se emiten 2 eventos "SessionRevoked" para la cuenta "luis"

  Escenario: Las sesiones cerradas no vuelven al reactivar la cuenta
    Dado que "luis" inició sesión desde "móvil"
    Y que "luis" desactivó su cuenta desde "portátil"
    Cuando "luis" reactiva su cuenta desde "tableta" con la contraseña "Clave-de-Prueba"
    Entonces la sesión del "portátil" ya no sirve
    Y la sesión del "móvil" ya no sirve
    Y con la sesión del "tableta" se reconoce a "luis"

  Escenario: Los tokens personales quedan revocados
    Dado que "luis" creó el token "Asistente" con el acceso "write"
    Cuando "luis" desactiva su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Y "luis" reactiva su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el token "Asistente" ya no deja entrar
    Y los tokens de "luis" son "Asistente: revoked"
    Y se emite un solo evento "AccessTokenRevoked" para la cuenta "luis"

  Escenario: La oferta de propiedad que tenía pendiente termina
    Dado que "ana" ofreció la propiedad a "luis"
    Cuando "luis" desactiva su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Y "luis" reactiva su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces "ana" no ve ninguna transferencia
    Y "luis" no ve ninguna transferencia

  Escenario: El código de un solo uso que tenía pendiente deja de servir
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "luis" desactivó su cuenta desde "portátil"
    Cuando "luis" reactiva su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Y "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-de-Luis"
    Entonces el código se rechaza porque no sirve

  # --- Entrar con la cuenta desactivada ---

  Escenario: Con la contraseña correcta se ofrece reactivarla
    Dado que "luis" desactivó su cuenta desde "portátil"
    Cuando "luis" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque la cuenta está desactivada
    Y la cuenta "luis" queda desactivada

  Escenario: Con una contraseña equivocada nadie sabe que está desactivada
    Dado que "luis" desactivó su cuenta desde "portátil"
    Cuando "luis" inicia sesión desde "portátil" con la contraseña "Clave-de-Otra"
    Entonces el inicio de sesión se rechaza porque el usuario o la contraseña no son correctos

  # --- Reactivar ---

  Escenario: Se reactiva con el nombre de usuario y la contraseña
    Dado que "luis" desactivó su cuenta desde "portátil"
    Cuando "luis" reactiva su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces la cuenta "luis" sigue activa
    Y con la sesión del "portátil" se reconoce a "luis"
    Y se emite un solo evento "AccountReactivated" para la cuenta "luis"
    Y "luis" puede trabajar en los proyectos de la organización

  Escenario: Con una contraseña equivocada no se reactiva
    Dado que "luis" desactivó su cuenta desde "portátil"
    Cuando "luis" intenta reactivar su cuenta desde "portátil" con la contraseña "Clave-de-Otra"
    Entonces la reactivación se rechaza porque el usuario o la contraseña no son correctos
    Y la cuenta "luis" queda desactivada

  Escenario: Reactivar también tiene los intentos limitados
    Dado que "luis" desactivó su cuenta desde "portátil"
    Y que "luis" falló 5 veces seguidas la contraseña al reactivar su cuenta
    Cuando "luis" intenta reactivar su cuenta desde "móvil" con la contraseña "Clave-de-Prueba"
    Entonces la reactivación se rechaza porque hay demasiados intentos
    Y la cuenta "luis" queda desactivada

  Escenario: Reactivar una cuenta que ya está activa solo inicia sesión
    Cuando "luis" reactiva su cuenta desde "móvil" con la contraseña "Clave-de-Prueba"
    Entonces con la sesión del "móvil" se reconoce a "luis"
    Y no se emite el evento "AccountReactivated"

  Escenario: Al volver conserva su rol en la organización
    Dado que "ana" nombró admin a "luis"
    Y que "luis" desactivó su cuenta desde "portátil"
    Cuando "luis" reactiva su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces "luis" es admin de la organización

  Escenario: Quien fue expulsado mientras tanto sigue expulsado al volver
    Dado que "luis" desactivó su cuenta desde "portátil"
    Y que "ana" expulsó a "luis"
    Cuando "luis" reactiva su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces "luis" está expulsado de la organización
    Y "luis" no puede trabajar en los proyectos de la organización
