# language: es
@E3-3
Característica: La organización rechaza lo que el rol no permite y tiene un solo owner
  Como sistema
  quiero rechazar las acciones que el rol de alguien no permite,
  y que haya exactamente un owner en cada organización.

  Lo que cada rol puede hacer en una organización está en un único sitio,
  la tabla de `OrganizationRole::allows` (docs/domain.es.md), y cada caso de
  uso autoriza con ella. El owner nace al fundar la organización, no se le
  expulsa y solo deja de serlo transfiriendo la propiedad (E18-5), así que
  ninguna organización se queda sin owner ni tiene dos. Los permisos dentro
  de un proyecto los comprueban los escenarios de E3-3 del módulo de
  proyectos.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización

  # La tabla de permisos

  Esquema del escenario: Cada rol puede lo que dice la tabla y nada más
    Entonces el sistema responde que "<persona>" <respuesta> <acción> en la organización

    Ejemplos:
      | persona | respuesta | acción                                |
      | ana     | puede     | ver quién pertenece                   |
      | ana     | puede     | ver los correos de los miembros       |
      | ana     | puede     | ver el código del equipo              |
      | ana     | puede     | regenerar el código del equipo        |
      | ana     | puede     | generar códigos de restablecimiento   |
      | ana     | puede     | expulsar y readmitir miembros         |
      | ana     | puede     | crear proyectos                       |
      | ana     | puede     | trabajar en sus proyectos             |
      | ana     | puede     | elegir los plugins                    |
      | ana     | puede     | conectar la IA                        |
      | ana     | puede     | administrar cualquier proyecto        |
      | ana     | puede     | nombrar y quitar admins               |
      | ana     | puede     | transferir la propiedad               |
      | ana     | puede     | responder a una transferencia         |
      | ana     | puede     | cambiar el nombre                     |
      | ana     | puede     | salir por su cuenta                   |
      | marta   | puede     | ver quién pertenece                   |
      | marta   | puede     | ver los correos de los miembros       |
      | marta   | puede     | ver el código del equipo              |
      | marta   | puede     | regenerar el código del equipo        |
      | marta   | puede     | generar códigos de restablecimiento   |
      | marta   | puede     | expulsar y readmitir miembros         |
      | marta   | puede     | crear proyectos                       |
      | marta   | puede     | trabajar en sus proyectos             |
      | marta   | puede     | elegir los plugins                    |
      | marta   | puede     | conectar la IA                        |
      | marta   | puede     | administrar cualquier proyecto        |
      | marta   | puede     | nombrar y quitar admins               |
      | marta   | no puede  | transferir la propiedad               |
      | marta   | puede     | responder a una transferencia         |
      | marta   | puede     | cambiar el nombre                     |
      | marta   | puede     | salir por su cuenta                   |
      | luis    | puede     | ver quién pertenece                   |
      | luis    | no puede  | ver los correos de los miembros       |
      | luis    | no puede  | ver el código del equipo              |
      | luis    | no puede  | regenerar el código del equipo        |
      | luis    | no puede  | generar códigos de restablecimiento   |
      | luis    | no puede  | expulsar y readmitir miembros         |
      | luis    | puede     | crear proyectos                       |
      | luis    | puede     | trabajar en sus proyectos             |
      | luis    | no puede  | elegir los plugins                    |
      | luis    | no puede  | conectar la IA                        |
      | luis    | no puede  | administrar cualquier proyecto        |
      | luis    | no puede  | nombrar y quitar admins               |
      | luis    | no puede  | transferir la propiedad               |
      | luis    | puede     | responder a una transferencia         |
      | luis    | no puede  | cambiar el nombre                     |
      | luis    | puede     | salir por su cuenta                   |

  Esquema del escenario: Quien fue expulsado no puede nada, tuviera el rol que tuviera
    Dado que "ana" expulsó a "<persona>"
    Entonces el sistema responde que "<persona>" no puede <acción> en la organización

    Ejemplos:
      | persona | acción                          |
      | marta   | ver quién pertenece             |
      | marta   | expulsar y readmitir miembros   |
      | marta   | administrar cualquier proyecto  |
      | marta   | crear proyectos                 |
      | luis    | ver quién pertenece             |
      | luis    | trabajar en sus proyectos       |

  Escenario: Quien tiene la cuenta desactivada no puede nada
    Dado que la cuenta "marta" está desactivada
    Entonces el sistema responde que "marta" no puede ver quién pertenece en la organización
    Y el sistema responde que "marta" no puede expulsar y readmitir miembros en la organización

  Escenario: Quien no pertenece a la organización no puede nada en ella
    Dado que "pedro" solo pertenece a otra organización
    Entonces el sistema responde que "pedro" no puede ver quién pertenece en la organización
    Y el sistema responde que "pedro" no puede crear proyectos en la organización

  # Exactamente un owner

  Escenario: La organización nace con un solo owner
    Entonces la organización tiene exactamente un owner
    Y el owner de la organización es "ana"

  Escenario: Entrar con el código del equipo nunca da otro owner
    Dado que "sara" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Entonces la organización tiene exactamente un owner
    Y el owner de la organización es "ana"

  Escenario: Ni un admin expulsa al owner, y la organización lo conserva
    Cuando "marta" intenta expulsar a "ana"
    Entonces la expulsión se rechaza porque es el owner
    Y la organización tiene exactamente un owner
    Y el owner de la organización es "ana"

  Escenario: Expulsar y readmitir a otros no cambia quién es el owner
    Dado que "ana" expulsó a "marta"
    Y que "ana" readmitió a "marta"
    Entonces la organización tiene exactamente un owner
    Y el owner de la organización es "ana"

  Escenario: Cada organización tiene su propio owner
    Dado que "pedro" solo pertenece a otra organización
    Entonces la organización tiene exactamente un owner
    Y el owner de la organización es "ana"
