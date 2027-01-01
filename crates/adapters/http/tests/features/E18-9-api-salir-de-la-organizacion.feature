# language: es
@E18-9
Característica: La API para salir de una organización
  Como miembro desde el navegador
  quiero salir de la organización por mi cuenta
  sin perder mi cuenta ni mis demás organizaciones (D109).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-30T15:00:00Z"
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador

  Escenario: Sale, deja de verla entre las suyas y sigue con la sesión abierta
    Cuando el navegador "luis" sale de la organización
    Entonces el servidor responde 204
    Y el navegador "luis" ve estas organizaciones suyas:
      | nombre | rol |
    Cuando el navegador "luis" consulta los miembros de la organización
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Al owner se le pide que transfiera antes la propiedad
    Cuando el navegador "ana" sale de la organización
    Entonces el servidor responde 409 con el error "owner_must_transfer"

  Escenario: No se sale dos veces
    Cuando el navegador "luis" sale de la organización
    Y el navegador "luis" sale de la organización
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Sin sesión nadie sale
    Cuando un navegador sin sesión pide salir de la organización
    Entonces el servidor responde 401 con el error "invalid_session"

  Escenario: Vuelve con el código del equipo
    Cuando el navegador "luis" sale de la organización
    Y el navegador "luis" se une a una organización con el código "K7QM-2XRD-9TFA"
    Entonces el servidor responde 201
    Y el navegador "luis" ve estas organizaciones suyas:
      | nombre | rol    |
      | Ceiba  | member |

  Escenario: El owner ve quién salió, sin su correo; los demás miembros, no
    Cuando el navegador "luis" sale de la organización
    Entonces el navegador "ana" ve a "luis" como quien salió, sin su correo
    Y el navegador "sara" no ve a "luis" entre los miembros

  Escenario: El owner le impide volver, y el código ya no le sirve
    Cuando el navegador "luis" sale de la organización
    Y el navegador "ana" expulsa a "luis"
    Entonces el servidor responde 204
    Cuando el navegador "luis" se une a una organización con el código "K7QM-2XRD-9TFA"
    Entonces el servidor responde 403 con el error "expelled_from_organization"
