# language: es
@E18-8
Característica: La API para cambiar el nombre de la organización
  Como owner o admin desde el navegador
  quiero cambiar el nombre de mi organización
  para que diga lo que es ahora (D108).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" es admin de la organización

  Escenario: Un admin lo cambia y los demás lo ven
    Cuando el navegador "luis" cambia el nombre "Ceiba" por "Taller Norte"
    Entonces el servidor responde 200
    Y la respuesta trae la organización "Taller Norte"
    Y el navegador "sara" ve estas organizaciones suyas:
      | nombre       | rol    |
      | Taller Norte | member |

  Escenario: Un miembro no puede cambiarlo
    Cuando el navegador "sara" cambia el nombre "Ceiba" por "Taller Norte"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Sin sesión nadie lo cambia
    Cuando un navegador sin sesión cambia el nombre "Ceiba" por "Taller Norte"
    Entonces el servidor responde 401 con el error "invalid_session"

  Esquema del escenario: El nombre tiene que servir
    Cuando el navegador "ana" cambia el nombre "Ceiba" por "<nombre>"
    Entonces el servidor responde 422 con el error "<error>"

    Ejemplos:
      | nombre                                                                            | error                      |
      |                                                                                   | organization_name_missing  |
      | aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa | organization_name_too_long |

  Escenario: A un admin se le avisa si el nombre ya no es el que veía
    Cuando el navegador "ana" cambia el nombre "Ceiba" por "Taller Norte"
    Y el navegador "luis" cambia el nombre "Ceiba" por "Taller Sur"
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: El nombre del owner queda aunque un admin lo cambiara antes
    Cuando el navegador "luis" cambia el nombre "Ceiba" por "Taller Sur"
    Y el navegador "ana" cambia el nombre "Ceiba" por "Taller Norte"
    Entonces el servidor responde 200
    Y la respuesta trae la organización "Taller Norte"

  Escenario: Sin decir qué nombre se veía se rechaza sin llegar al dominio
    Cuando el navegador "ana" cambia el nombre sin decir cuál veía
    Entonces el servidor responde 400 con el error "malformed_request"
