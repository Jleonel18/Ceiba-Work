# language: es
@E1-6
Característica: Restablecer la contraseña de un miembro
  Como owner o admin de la organización
  quiero restablecer la contraseña de un miembro
  para que pueda volver a entrar si la olvidó,
  sin que yo llegue a conocer su contraseña nueva.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que el reloj marca "2026-11-10T15:00:00Z"
    Y que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"

  Escenario: Con el código del owner, la persona elige su contraseña nueva
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Cuando "luis" usa el código para elegir la contraseña "Clave-Nueva-1"
    Entonces "luis" puede iniciar sesión con la contraseña "Clave-Nueva-1"
    Pero "luis" no puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Y la contraseña guardada de la cuenta "luis" no es "Clave-Nueva-1"

  Escenario: Un admin de la organización también genera el código
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Y que "marta" generó un código para restablecer la contraseña de "luis"
    Cuando "luis" usa el código para elegir la contraseña "Clave-Nueva-1"
    Entonces "luis" puede iniciar sesión con la contraseña "Clave-Nueva-1"

  Escenario: El código vence a las 24 horas
    Cuando "ana" genera un código para restablecer la contraseña de "luis"
    Entonces el código vence el "2026-11-11T15:00:00Z"

  Escenario: Generar y usar el código emite eventos de dominio
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Cuando "luis" usa el código para elegir la contraseña "Clave-Nueva-1"
    Entonces se emite el evento "PasswordResetIssued" para la cuenta "luis"
    Y se emite el evento "PasswordResetCompleted" para la cuenta "luis"

  Escenario: Generar el código no cambia la contraseña ni cierra sesiones
    Dado que "luis" inició sesión desde "portátil"
    Cuando "ana" genera un código para restablecer la contraseña de "luis"
    Entonces "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Y con la sesión del "portátil" se reconoce a "luis"

  Escenario: Usar el código cierra todas las sesiones de esa cuenta
    Dado que "luis" inició sesión desde "portátil"
    Y que "luis" inició sesión desde "teléfono"
    Y que "ana" inició sesión desde "navegador"
    Y que "ana" generó un código para restablecer la contraseña de "luis"
    Cuando "luis" usa el código para elegir la contraseña "Clave-Nueva-1"
    Entonces la sesión del "portátil" ya no sirve
    Y la sesión del "teléfono" ya no sirve
    Y se emiten 2 eventos "SessionRevoked" para la cuenta "luis"
    Y con la sesión del "navegador" se reconoce a "ana"

  Escenario: El código sirve una sola vez
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "luis" usó el código para elegir la contraseña "Clave-Nueva-1"
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-2"
    Entonces el código se rechaza porque no sirve
    Y "luis" puede iniciar sesión con la contraseña "Clave-Nueva-1"

  Escenario: Un código vencido no sirve
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que pasan 1 días
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"

  Escenario: Si la persona cambia su contraseña antes de usar el código, el código deja de servir
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "luis" inició sesión desde "portátil"
    Y que "luis" cambió su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-1"
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve
    Y "luis" puede iniciar sesión con la contraseña "Otra-Clave-1"

  Escenario: Si la persona pasa a ser owner antes de usar el código, el código deja de servir
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "luis" también es owner de otra organización
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"

  Escenario: Un código inventado no sirve
    Cuando alguien intenta usar el código "codigo-inventado" para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve

  Escenario: El código de una cuenta desactivada no sirve
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que la cuenta "luis" está desactivada
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve

  Esquema del escenario: Se rechaza una contraseña nueva que no cumple las reglas y el código sigue sirviendo
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Cuando "luis" intenta usar el código para elegir la contraseña "<nueva>"
    Entonces el código se rechaza porque la contraseña nueva <motivo>
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Y "luis" puede usar el código para elegir la contraseña "Clave-Nueva-1"

    Ejemplos:
      | nueva        | motivo                       |
      | Ab-1x        | tiene menos de 8 caracteres  |
      | clave-de-ana | no tiene una letra mayúscula |
      | CLAVE-DE-ANA | no tiene una letra minúscula |
      | ClaveDeAna   | no tiene un símbolo especial |

  Escenario: Un miembro no puede generar códigos
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Cuando "marta" intenta generar un código para restablecer la contraseña de "luis"
    Entonces la generación del código se rechaza porque no tiene permiso
    Y no se emite el evento "PasswordResetIssued"

  Escenario: Un admin con la cuenta desactivada no puede generar códigos
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Y que la cuenta "marta" está desactivada
    Cuando "marta" intenta generar un código para restablecer la contraseña de "luis"
    Entonces la generación del código se rechaza porque no tiene permiso

  Escenario: Quien no pertenece a la organización no puede generar códigos para sus miembros
    Dado que "pedro" solo pertenece a otra organización
    Cuando "pedro" intenta generar un código para restablecer la contraseña de "luis"
    Entonces la generación del código se rechaza porque no tiene permiso

  Escenario: No se genera un código para una cuenta que no existe
    Cuando "ana" intenta generar un código para restablecer la contraseña de "nadie"
    Entonces la generación del código se rechaza porque la cuenta no existe

  Escenario: No se genera un código para quien no pertenece a la organización, sin revelar que existe
    Dado que "pedro" solo pertenece a otra organización
    Cuando "ana" intenta generar un código para restablecer la contraseña de "pedro"
    Entonces la generación del código se rechaza porque la cuenta no existe
    Y no se emite el evento "PasswordResetIssued"

  Escenario: No se genera un código para quien también pertenece a otra organización
    Dado que "luis" también es miembro de otra organización
    Cuando "ana" intenta generar un código para restablecer la contraseña de "luis"
    Entonces la generación del código se rechaza porque pertenece a otra organización
    Y no se emite el evento "PasswordResetIssued"

  Escenario: No se genera un código para quien es owner de otra organización
    Dado que "luis" también es owner de otra organización
    Cuando "ana" intenta generar un código para restablecer la contraseña de "luis"
    Entonces la generación del código se rechaza porque es owner de una organización

  Escenario: Un admin no genera un código para el owner
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Cuando "marta" intenta generar un código para restablecer la contraseña de "ana"
    Entonces la generación del código se rechaza porque es owner de una organización
    Y no se emite el evento "PasswordResetIssued"

  Escenario: Un admin genera un código para otro admin
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Y que "luis" es admin de la organización
    Cuando "marta" genera un código para restablecer la contraseña de "luis"
    Entonces se emite el evento "PasswordResetIssued" para la cuenta "luis"

  Escenario: No se genera un código para una cuenta desactivada
    Dado que la cuenta "luis" está desactivada
    Cuando "ana" intenta generar un código para restablecer la contraseña de "luis"
    Entonces la generación del código se rechaza porque la cuenta está desactivada
    Y no se emite el evento "PasswordResetIssued"

  Escenario: Si se usa el mismo código dos veces a la vez, solo un uso cuenta
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Cuando "luis" usa el código dos veces a la vez, para elegir "Clave-Nueva-1" y "Clave-Nueva-2"
    Entonces solo uno de los dos usos del código se acepta
    Y el otro uso se rechaza porque el código no sirve
    Y se emite un solo evento "PasswordResetCompleted" para la cuenta "luis"

  Escenario: Nadie genera un código para sí mismo, cambia su contraseña
    Cuando "ana" intenta generar un código para restablecer la contraseña de "ana"
    Entonces la generación del código se rechaza porque es su propia cuenta

  # Mientras tanto: el permiso de quien genera el código se vuelve a comprobar
  # al guardarlo, en la misma operación atómica.

  Escenario: A quien expulsan mientras genera un código no se le guarda el código
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Cuando "ana" expulsa a "marta" justo después de que "marta" empiece a generar un código para restablecer la contraseña de "luis"
    Entonces la generación del código se rechaza porque algo cambió mientras tanto
    Y no se guarda ningún código para restablecer la contraseña de "luis"
    Y no se emite el evento "PasswordResetIssued"

  Escenario: A quien le desactivan la cuenta mientras genera un código no se le guarda el código
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Cuando la cuenta "marta" se desactiva justo después de que "marta" empiece a generar un código para restablecer la contraseña de "luis"
    Entonces la generación del código se rechaza porque algo cambió mientras tanto
    Y no se guarda ningún código para restablecer la contraseña de "luis"
    Y no se emite el evento "PasswordResetIssued"

  # El código solo sirve mientras quien lo generó pueda seguir generándolos en
  # una organización de la persona (D101).

  @E18-4
  Escenario: El código de quien dejó de ser admin no sirve
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Y que "marta" generó un código para restablecer la contraseña de "luis"
    Y que "ana" quitó como admin a "marta"
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"

  @E18-4
  Escenario: El código de quien fue expulsado no sirve
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Y que "marta" generó un código para restablecer la contraseña de "luis"
    Y que "ana" expulsó a "marta"
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve

  @E18-4
  Escenario: El código de quien tiene la cuenta desactivada no sirve
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Y que "marta" generó un código para restablecer la contraseña de "luis"
    Y que la cuenta "marta" está desactivada
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve

  @E18-4
  Escenario: Si quien generó el código vuelve a ser admin, el código vuelve a servir
    Dado que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Y que "marta" generó un código para restablecer la contraseña de "luis"
    Y que "ana" quitó como admin a "marta"
    Y que "ana" nombró admin a "marta"
    Cuando "luis" usa el código para elegir la contraseña "Clave-Nueva-1"
    Entonces "luis" puede iniciar sesión con la contraseña "Clave-Nueva-1"

  @E18-4
  Escenario: Expulsar a quien va a usar el código no lo invalida
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "ana" expulsó a "luis"
    Cuando "luis" usa el código para elegir la contraseña "Clave-Nueva-1"
    Entonces "luis" puede iniciar sesión con la contraseña "Clave-Nueva-1"

  # Limpieza (D67)

  Escenario: Los códigos usados o vencidos hace 90 días se olvidan del almacenamiento
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "luis" usó el código para elegir la contraseña "Otra-Clave-Nueva"
    Y que "ana" generó un código para restablecer la contraseña de "luis"
    Y que pasan 90 días
    Cuando el sistema olvida los códigos terminados para restablecer la contraseña
    Entonces quedan guardados 1 códigos para restablecer la contraseña
    Dado que pasan 1 días
    Cuando el sistema olvida los códigos terminados para restablecer la contraseña
    Entonces quedan guardados 0 códigos para restablecer la contraseña
