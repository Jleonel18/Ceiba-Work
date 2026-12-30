# language: es
@E18-2
Característica: La API para unirse a otra organización
  Como usuario desde el navegador
  quiero unirme a otra organización con su código del equipo
  para trabajar también en ella (D105).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-30T15:00:00Z"
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que en el servidor existe también la organización "Otra" con el código "BBBB-CCCC-DDDD"

  Escenario: Se une, la ve entre las suyas y trabaja en ella
    Cuando el navegador "luis" se une a una organización con el código "bbbb-cccc-dddd"
    Entonces el servidor responde 201
    Y la respuesta trae la organización "Otra"
    Y el navegador "luis" ve estas organizaciones suyas:
      | nombre | rol    |
      | Ceiba  | member |
      | Otra   | member |
    Y "luis" puede crear un proyecto en "Otra"

  Esquema del escenario: Un código que no sirve no une a nadie
    Cuando el navegador "luis" se une a una organización con el código "<código>"
    Entonces el servidor responde 422 con el error "invalid_team_code"

    Ejemplos:
      | código         |
      | AAAA-BBBB-CCCC |
      | hola           |

  Escenario: Quien ya es miembro recibe un conflicto
    Cuando el navegador "ana" se une a una organización con el código "K7QM-2XRD-9TFA"
    Entonces el servidor responde 409 con el error "already_organization_member"

  Escenario: A quien expulsaron el código no lo readmite, pero otra organización sí lo admite
    Cuando el navegador "ana" expulsa a "luis"
    Y el navegador "luis" se une a una organización con el código "K7QM-2XRD-9TFA"
    Entonces el servidor responde 403 con el error "expelled_from_organization"
    Cuando el navegador "luis" se une a una organización con el código "BBBB-CCCC-DDDD"
    Entonces el servidor responde 201

  Escenario: Sin sesión nadie se une
    Cuando un navegador sin sesión se une a una organización con el código "BBBB-CCCC-DDDD"
    Entonces el servidor responde 401 con el error "invalid_session"
