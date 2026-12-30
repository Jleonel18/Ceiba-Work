# language: es
@E18-5
Característica: La API para transferir la propiedad de la organización
  Como owner desde el navegador
  quiero ofrecer la propiedad a otro miembro, que la acepta o la rechaza
  para que la organización tenga otro owner sin quedarse nunca sin uno (D102).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-30T10:00:00Z"
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que "marta" inició sesión desde el navegador "teléfono"

  Escenario: El owner la ofrece, la otra persona la acepta y cambian los papeles
    Cuando el navegador "portátil" ofrece la propiedad a "marta"
    Entonces el servidor responde 204
    Cuando el navegador "teléfono" consulta la transferencia de la propiedad
    Entonces la respuesta trae la transferencia de "ana" a "marta" que vence el "2027-01-06T10:00:00Z"
    Y la respuesta no se puede guardar en caché
    Cuando el navegador "teléfono" acepta la propiedad
    Entonces el servidor responde 204
    Cuando el navegador "teléfono" consulta los miembros de la organización
    Entonces la respuesta trae estos miembros:
      | nombre | rol    | estado | correo            |
      | ana    | admin  | activa | ana@ejemplo.com   |
      | luis   | member | activa | luis@ejemplo.com  |
      | marta  | owner  | activa | marta@ejemplo.com |
    Cuando el navegador "teléfono" consulta la transferencia de la propiedad
    Entonces la respuesta dice que no hay transferencia

  Escenario: La otra persona la rechaza
    Cuando el navegador "portátil" ofrece la propiedad a "marta"
    Y el navegador "teléfono" rechaza la propiedad
    Entonces el servidor responde 204
    Cuando el navegador "portátil" consulta la transferencia de la propiedad
    Entonces la respuesta dice que no hay transferencia

  Escenario: El owner la cancela
    Cuando el navegador "portátil" ofrece la propiedad a "marta"
    Y el navegador "portátil" cancela la transferencia de la propiedad
    Entonces el servidor responde 204
    Cuando el navegador "teléfono" acepta la propiedad
    Entonces el servidor responde 404 con el error "ownership_transfer_not_found"

  Escenario: A los demás se les responde que no hay ninguna
    Dado que "luis" es admin de la organización
    Y que "luis" inició sesión desde el navegador "tableta"
    Cuando el navegador "portátil" ofrece la propiedad a "marta"
    Y el navegador "tableta" consulta la transferencia de la propiedad
    Entonces la respuesta dice que no hay transferencia
    Cuando el navegador "tableta" acepta la propiedad
    Entonces el servidor responde 404 con el error "ownership_transfer_not_found"
    Cuando el navegador "tableta" cancela la transferencia de la propiedad
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Una vencida ya no se puede aceptar
    Cuando el navegador "portátil" ofrece la propiedad a "marta"
    Y pasan 7 días en el servidor
    Y el navegador "teléfono" acepta la propiedad
    Entonces el servidor responde 404 con el error "ownership_transfer_not_found"

  Escenario: Solo el owner la ofrece
    Dado que "marta" es admin de la organización
    Cuando el navegador "teléfono" ofrece la propiedad a "luis"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Con una pendiente no se ofrece otra
    Cuando el navegador "portátil" ofrece la propiedad a "marta"
    Y el navegador "portátil" ofrece la propiedad a "luis"
    Entonces el servidor responde 409 con el error "ownership_transfer_pending"

  Esquema del escenario: A quién no se le puede ofrecer
    Cuando el navegador "portátil" ofrece la propiedad a "<persona>"
    Entonces el servidor responde <estado> con el error "<error>"

    Ejemplos:
      | persona | estado | error             |
      | nadie   | 404    | account_not_found |
      | ana     | 422    | target_is_owner   |

  Escenario: No se ofrece a quien está expulsado
    Cuando el navegador "portátil" expulsa a "luis"
    Y el navegador "portátil" ofrece la propiedad a "luis"
    Entonces el servidor responde 409 con el error "member_expelled"

  Escenario: No se ofrece a una cuenta desactivada
    Dado que la cuenta de "luis" está desactivada en el servidor
    Cuando el navegador "portátil" ofrece la propiedad a "luis"
    Entonces el servidor responde 422 con el error "account_deactivated"

  Escenario: Aceptar y cancelar a la vez deja pasar solo una
    Cuando el navegador "portátil" ofrece la propiedad a "marta"
    Y el navegador "teléfono" acepta la propiedad a la vez que el navegador "portátil" la cancela
    Entonces una de las dos respuestas es 204
    Y la otra respuesta no es 204

  Escenario: Un cuerpo sin la persona se rechaza sin llegar al dominio
    Cuando el navegador "portátil" envía una oferta de la propiedad sin la persona
    Entonces el servidor responde 400 con el error "malformed_request"

  Esquema del escenario: Cancelar o responder solo vale para la transferencia nombrada
    Cuando el navegador "portátil" ofrece la propiedad a "marta"
    Y esa transferencia sigue a la vista en otra ventana
    Y el navegador "portátil" cancela la transferencia de la propiedad
    Y el navegador "portátil" ofrece la propiedad a "marta"
    Y el navegador "<navegador>" pide <petición> sobre la transferencia que tenía a la vista
    Entonces el servidor responde 404 con el error "ownership_transfer_not_found"
    Cuando el navegador "<navegador>" pide <petición> sobre una transferencia con un identificador mal formado
    Entonces el servidor responde 404 con el error "ownership_transfer_not_found"
    Cuando el navegador "teléfono" consulta la transferencia de la propiedad
    Entonces la respuesta trae la transferencia de "ana" a "marta" que vence el "2027-01-06T10:00:00Z"

    Ejemplos:
      | navegador | petición |
      | portátil  | cancelar |
      | teléfono  | aceptar  |
      | teléfono  | rechazar |
