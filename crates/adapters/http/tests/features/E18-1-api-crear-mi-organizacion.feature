# language: es
@E18-1
Característica: La API para crear mi propia organización
  Como usuario desde el navegador
  quiero crear mi propia organización
  y quedar como su owner (D107).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2027-01-02T15:00:00Z"
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que el próximo código del equipo generado es "BBBB-CCCC-DDDD"

  Escenario: La crea, la ve como owner y trabaja en ella
    Cuando el navegador "luis" crea la organización "Taller Sur"
    Entonces el servidor responde 201
    Y la respuesta trae la organización "Taller Sur"
    Y el navegador "luis" ve estas organizaciones suyas:
      | nombre     | rol    |
      | Ceiba      | member |
      | Taller Sur | owner  |
    Y "luis" puede crear un proyecto en "Taller Sur"

  Escenario: Otra persona se une a ella con su código
    Cuando el navegador "luis" crea la organización "Taller Sur"
    Y el navegador "sara" se une a una organización con el código "BBBB-CCCC-DDDD"
    Entonces el servidor responde 201
    Y la respuesta trae la organización "Taller Sur"

  Esquema del escenario: El nombre tiene que servir
    Cuando el navegador "luis" crea la organización "<nombre>"
    Entonces el servidor responde 422 con el error "<error>"

    Ejemplos:
      | nombre                                                                            | error                      |
      |                                                                                   | organization_name_missing  |
      | aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa | organization_name_too_long |

  Escenario: Al llegar al máximo recibe un conflicto
    Dado que el servidor permite 1 organización por persona
    Cuando el navegador "ana" crea la organización "Taller Sur"
    Entonces el servidor responde 409 con el error "organization_limit_reached"

  Escenario: Quien fue expulsado de su única organización puede crear la suya
    Cuando el navegador "ana" expulsa a "luis"
    Y el navegador "luis" crea la organización "Taller Sur"
    Entonces el servidor responde 201

  Escenario: Sin sesión nadie crea nada
    Cuando un navegador sin sesión crea la organización "Taller Sur"
    Entonces el servidor responde 401 con el error "invalid_session"

  # La interfaz solo ofrece crear una donde se puede (D107).

  Esquema del escenario: Cada persona sabe si el servidor deja crear organizaciones
    Dado que el servidor permite <máximo> organizaciones por persona
    Entonces el navegador "luis" <sabe> que puede crear organizaciones

    Ejemplos:
      | máximo | sabe    |
      | 5      | ve      |
      | 0      | no ve   |
