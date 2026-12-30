# language: es
@E18-5
Característica: Transferir la propiedad de la organización
  Como owner
  quiero transferir la propiedad de la organización a otro miembro activo,
  que debe aceptarla
  para dejar la organización en otras manos sin que se quede nunca sin
  owner (D102).

  Hasta que el destino acepta, el owner sigue siéndolo; después queda como
  admin. Hay una transferencia a la vez y vence a los 7 días.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el reloj marca "2026-12-29T10:00:00Z"
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "marta@ejemplo.com"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "luis@ejemplo.com"

  # --- Ofrecer ---

  Escenario: Ofrecer la propiedad no cambia nada todavía
    Cuando "ana" ofrece la propiedad a "luis"
    Entonces "ana" es owner de la organización
    Y "luis" es miembro de la organización
    Y se emite el evento "OwnershipTransferOffered" para la cuenta "luis"
    Y "ana" ve una transferencia de "ana" a "luis" que vence el "2027-01-05T10:00:00Z"
    Y "luis" ve una transferencia de "ana" a "luis" que vence el "2027-01-05T10:00:00Z"

  Escenario: Los demás no saben que hay una transferencia
    Dado que "marta" es admin de la organización
    Cuando "ana" ofrece la propiedad a "luis"
    Entonces "marta" no ve ninguna transferencia

  Escenario: Quien no pertenece a la organización no puede preguntar por la transferencia
    Dado que "pedro" solo pertenece a otra organización
    Y que "ana" ofreció la propiedad a "luis"
    Entonces "pedro" no puede consultar la transferencia

  Escenario: Solo el owner ofrece la propiedad
    Dado que "marta" es admin de la organización
    Cuando "marta" intenta ofrecer la propiedad a "luis"
    Entonces la transferencia se rechaza porque no tiene permiso
    Cuando "luis" intenta ofrecer la propiedad a "luis"
    Entonces la transferencia se rechaza porque no tiene permiso
    Y no se emite el evento "OwnershipTransferOffered"

  Escenario: El owner no se la ofrece a sí mismo
    Cuando "ana" intenta ofrecer la propiedad a "ana"
    Entonces la transferencia se rechaza porque ya es el owner

  Escenario: Solo se ofrece a quien pertenece a la organización
    Dado que "pedro" solo pertenece a otra organización
    Cuando "ana" intenta ofrecer la propiedad a "pedro"
    Entonces la transferencia se rechaza porque la cuenta no existe
    Cuando "ana" intenta ofrecer la propiedad a "nadie"
    Entonces la transferencia se rechaza porque la cuenta no existe

  Escenario: No se ofrece a quien está expulsado
    Dado que "ana" expulsó a "luis"
    Cuando "ana" intenta ofrecer la propiedad a "luis"
    Entonces la transferencia se rechaza porque está expulsado

  Escenario: No se ofrece a una cuenta desactivada
    Dado que la cuenta "luis" está desactivada
    Cuando "ana" intenta ofrecer la propiedad a "luis"
    Entonces la transferencia se rechaza porque la cuenta está desactivada

  Escenario: Hay una transferencia a la vez
    Dado que "ana" ofreció la propiedad a "luis"
    Cuando "ana" intenta ofrecer la propiedad a "marta"
    Entonces la transferencia se rechaza porque ya hay una pendiente
    Cuando "ana" intenta ofrecer la propiedad a "luis"
    Entonces la transferencia se rechaza porque ya hay una pendiente
    Y "luis" ve una transferencia de "ana" a "luis" que vence el "2027-01-05T10:00:00Z"

  # --- Aceptar ---

  Escenario: El destino acepta y queda como owner
    Dado que "ana" ofreció la propiedad a "luis"
    Cuando "luis" acepta la propiedad
    Entonces "luis" es owner de la organización
    Y "ana" es admin de la organización
    Y la organización tiene exactamente un owner
    Y se emite el evento "OwnershipTransferred" para la cuenta "luis"
    Y la propiedad pasó de "ana" a "luis"
    Y no se emite el evento "OrganizationRoleChanged"
    Y "ana" no ve ninguna transferencia
    Y "luis" no ve ninguna transferencia

  Escenario: Un admin también puede recibirla
    Dado que "marta" es admin de la organización
    Y que "ana" ofreció la propiedad a "marta"
    Cuando "marta" acepta la propiedad
    Entonces "marta" es owner de la organización
    Y "ana" es admin de la organización

  Escenario: Cambiar el papel del destino no anula la transferencia
    Dado que "ana" ofreció la propiedad a "luis"
    Y que "ana" nombró admin a "luis"
    Cuando "luis" acepta la propiedad
    Entonces "luis" es owner de la organización

  Escenario: La transferencia no toca el periodo de nadie en la organización
    Dado que "ana" ofreció la propiedad a "luis"
    Cuando "luis" acepta la propiedad
    Entonces "luis" puede trabajar en la organización, con la revisión 2 y admitido desde la revisión 1
    Y "ana" puede trabajar en la organización, con la revisión 2 y admitido desde la revisión 1

  Escenario: El nuevo owner manda de inmediato y puede devolverla
    Dado que "ana" ofreció la propiedad a "luis"
    Cuando "luis" acepta la propiedad
    Y "luis" ofrece la propiedad a "ana"
    Y "ana" acepta la propiedad
    Entonces "ana" es owner de la organización
    Y "luis" es admin de la organización

  Escenario: El owner anterior ya no la controla
    Dado que "ana" ofreció la propiedad a "luis"
    Cuando "luis" acepta la propiedad
    Y "ana" intenta ofrecer la propiedad a "marta"
    Entonces la transferencia se rechaza porque no tiene permiso
    Cuando "luis" expulsa a "ana"
    Entonces "ana" está expulsada de la organización

  Escenario: Nadie más la acepta ni la rechaza
    Dado que "marta" es admin de la organización
    Y que "ana" ofreció la propiedad a "luis"
    Cuando "marta" intenta aceptar la propiedad
    Entonces la transferencia se rechaza porque no hay ninguna pendiente
    Cuando "marta" intenta rechazar la propiedad
    Entonces la transferencia se rechaza porque no hay ninguna pendiente
    Cuando "ana" intenta aceptar la propiedad
    Entonces la transferencia se rechaza porque no hay ninguna pendiente
    Y "ana" es owner de la organización

  Escenario: Un código de contraseña pendiente del nuevo owner deja de servir
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "ana" ofreció la propiedad a "luis"
    Cuando "luis" acepta la propiedad
    Y "luis" intenta usar el código para elegir la contraseña "Nueva-clave-1"
    Entonces el código se rechaza porque no sirve

  # --- Rechazar y cancelar ---

  Escenario: El destino la rechaza
    Dado que "ana" ofreció la propiedad a "luis"
    Cuando "luis" rechaza la propiedad
    Entonces "ana" es owner de la organización
    Y "luis" es miembro de la organización
    Y se emite el evento "OwnershipTransferRejected" para la cuenta "luis"
    Y "ana" no ve ninguna transferencia
    Cuando "luis" intenta aceptar la propiedad
    Entonces la transferencia se rechaza porque no hay ninguna pendiente

  Escenario: El owner la cancela
    Dado que "ana" ofreció la propiedad a "luis"
    Cuando "ana" cancela la transferencia
    Entonces se emite el evento "OwnershipTransferCancelled" para la cuenta "luis"
    Y "luis" no ve ninguna transferencia
    Cuando "luis" intenta aceptar la propiedad
    Entonces la transferencia se rechaza porque no hay ninguna pendiente
    Cuando "ana" ofrece la propiedad a "marta"
    Entonces "marta" ve una transferencia de "ana" a "marta" que vence el "2027-01-05T10:00:00Z"

  Escenario: Solo el owner la cancela
    Dado que "marta" es admin de la organización
    Y que "ana" ofreció la propiedad a "luis"
    Cuando "marta" intenta cancelar la transferencia
    Entonces la transferencia se rechaza porque no tiene permiso
    Cuando "luis" intenta cancelar la transferencia
    Entonces la transferencia se rechaza porque no tiene permiso
    Y "luis" ve una transferencia de "ana" a "luis" que vence el "2027-01-05T10:00:00Z"

  Escenario: No se cancela lo que no existe
    Cuando "ana" intenta cancelar la transferencia
    Entonces la transferencia se rechaza porque no hay ninguna pendiente

  # --- Cuándo deja de valer ---

  Escenario: Vale hasta el último instante
    Dado que "ana" ofreció la propiedad a "luis"
    Y que el reloj marca "2027-01-05T09:59:59Z"
    Cuando "luis" acepta la propiedad
    Entonces "luis" es owner de la organización

  Escenario: Vence a los 7 días
    Dado que "ana" ofreció la propiedad a "luis"
    Y que el reloj marca "2027-01-05T10:00:00Z"
    Cuando "luis" intenta aceptar la propiedad
    Entonces la transferencia se rechaza porque no hay ninguna pendiente
    Y "ana" es owner de la organización
    Y "ana" no ve ninguna transferencia
    Y "luis" no ve ninguna transferencia
    Cuando "ana" ofrece la propiedad a "marta"
    Entonces "marta" ve una transferencia de "ana" a "marta" que vence el "2027-01-12T10:00:00Z"

  Escenario: Expulsar al destino la anula, y readmitirlo no la revive
    Dado que "marta" es admin de la organización
    Y que "ana" ofreció la propiedad a "luis"
    Cuando "marta" expulsa a "luis"
    Entonces "ana" no ve ninguna transferencia
    Cuando "luis" intenta aceptar la propiedad
    Entonces la transferencia se rechaza porque no tiene permiso
    Cuando "ana" readmite a "luis"
    Y "luis" intenta aceptar la propiedad
    Entonces la transferencia se rechaza porque no hay ninguna pendiente
    Cuando "ana" ofrece la propiedad a "luis"
    Y "luis" acepta la propiedad
    Entonces "luis" es owner de la organización

  Escenario: Una cuenta desactivada no la acepta
    Dado que "ana" ofreció la propiedad a "luis"
    Y que la cuenta "luis" está desactivada
    Cuando "luis" intenta aceptar la propiedad
    Entonces la transferencia se rechaza porque no tiene permiso
    Y "ana" es owner de la organización

  Escenario: Restablecer la contraseña del destino anula la oferta
    # Quien genera el código podría usarlo y aceptar en nombre del destino.
    Dado que "marta" es admin de la organización
    Y que "ana" ofreció la propiedad a "luis"
    Y que "marta" generó un código para restablecer la contraseña de "luis"
    Y que "luis" usó el código para elegir la contraseña "Nueva-clave-1"
    Entonces "ana" no ve ninguna transferencia
    Y "luis" no ve ninguna transferencia
    Cuando "luis" intenta aceptar la propiedad
    Entonces la transferencia se rechaza porque no hay ninguna pendiente
    Y "ana" es owner de la organización
    Cuando "ana" ofrece la propiedad a "luis"
    Y "luis" acepta la propiedad
    Entonces "luis" es owner de la organización

  Escenario: Cancelar desde una ventana desactualizada no toca la oferta nueva
    Dado que "ana" ofreció la propiedad a "luis"
    Y que esa transferencia sigue a la vista en otra ventana
    Cuando "ana" cancela la transferencia
    Y "ana" ofrece la propiedad a "marta"
    Y "ana" intenta cancelar la transferencia desde esa ventana
    Entonces la transferencia se rechaza porque no hay ninguna pendiente
    Cuando "marta" acepta la propiedad
    Entonces "marta" es owner de la organización

  Esquema del escenario: Responder desde una ventana desactualizada no responde a la oferta nueva
    Dado que "ana" ofreció la propiedad a "luis"
    Y que esa transferencia sigue a la vista en otra ventana
    Cuando "ana" cancela la transferencia
    Y "ana" ofrece la propiedad a "luis"
    Y "luis" intenta <responder> la propiedad desde esa ventana
    Entonces la transferencia se rechaza porque no hay ninguna pendiente
    Y "ana" es owner de la organización
    Cuando "luis" acepta la propiedad
    Entonces "luis" es owner de la organización

    Ejemplos:
      | responder |
      | aceptar   |
      | rechazar  |

  # --- A la vez ---

  Escenario: Aceptan la propiedad justo después de comprobar un código de su contraseña
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "ana" ofreció la propiedad a "luis"
    Cuando "luis" acepta la propiedad justo después de que se compruebe su código para elegir la contraseña "Nueva-clave-1"
    Entonces el código se rechaza porque no sirve
    Y "luis" es owner de la organización
    Y no se emite el evento "PasswordResetCompleted"

  Escenario: Aceptar y cancelar a la vez deja una sola respuesta
    Dado que "ana" ofreció la propiedad a "luis"
    Cuando "luis" acepta la propiedad y "ana" la cancela a la vez
    Entonces solo una de las dos respuestas a la transferencia se acepta
    Y la otra se rechaza porque algo cambió mientras tanto
    Y la organización tiene exactamente un owner

  Escenario: Dos ofertas a la vez dejan una sola transferencia
    Cuando "ana" ofrece la propiedad a "luis" y a "marta" a la vez
    Entonces solo una de las dos respuestas a la transferencia se acepta
    Y la otra se rechaza porque algo cambió mientras tanto

  Escenario: Expulsan al destino justo cuando acepta
    Dado que "marta" es admin de la organización
    Y que "ana" ofreció la propiedad a "luis"
    Cuando "marta" expulsa a "luis" justo después de que "luis" empiece a aceptar la propiedad
    Entonces la transferencia se rechaza porque algo cambió mientras tanto
    Y "ana" es owner de la organización
    Y no se emite el evento "OwnershipTransferred"

  Escenario: Expulsan al destino justo cuando se la ofrecen
    Dado que "marta" es admin de la organización
    Cuando "marta" expulsa a "luis" justo después de que "ana" lea a "luis" para ofrecerle la propiedad
    Entonces la transferencia se rechaza porque algo cambió mientras tanto
    Y "ana" no ve ninguna transferencia
    Y no se emite el evento "OwnershipTransferOffered"
