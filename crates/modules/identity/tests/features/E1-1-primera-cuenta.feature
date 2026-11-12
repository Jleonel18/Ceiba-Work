# language: es
@E1-1
Característica: Primera cuenta del servidor
  Como primera persona en un servidor nuevo
  quiero crear mi cuenta
  para quedar como admin del servidor.

  Antecedentes:
    Dado un servidor nuevo sin cuentas

  Escenario: La primera cuenta se crea sin código del equipo y queda como admin del servidor
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "Clave-de-Ana"
    Entonces existe una cuenta activa con el nombre de usuario "ana"
    Y la cuenta "ana" tiene el rol de servidor "admin"

  Escenario: Registrar la primera cuenta emite un evento de dominio
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "Clave-de-Ana"
    Entonces se emite el evento "AccountRegistered" para la cuenta "ana"

  Escenario: La cuenta recibe el identificador generado para ella
    Dado que el próximo identificador generado es "019a6e5c-0000-7000-8000-000000000001"
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "Clave-de-Ana"
    Entonces la cuenta "ana" tiene el identificador "019a6e5c-0000-7000-8000-000000000001"

  Escenario: El evento de registro lleva el identificador de la cuenta y el momento
    Dado que el próximo identificador generado es "019a6e5c-0000-7000-8000-000000000001"
    Y que el reloj marca "2026-11-10T15:00:00Z"
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "Clave-de-Ana"
    Entonces el evento "AccountRegistered" lleva el identificador "019a6e5c-0000-7000-8000-000000000001"
    Y el evento "AccountRegistered" lleva el momento "2026-11-10T15:00:00Z"

  Escenario: La contraseña no se guarda en texto plano
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "Clave-de-Ana"
    Entonces la contraseña guardada de la cuenta "ana" no es "Clave-de-Ana"

  Escenario: Solo la primera persona se registra sin código del equipo
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra sin código del equipo con el nombre de usuario "luis" y la contraseña "Clave-de-Luis"
    Entonces el registro se rechaza porque falta el código del equipo
    Y no existe la cuenta "luis"

  Escenario: Dos personas se registran a la vez en un servidor nuevo y solo una queda como admin
    Cuando "ana" y "luis" se registran a la vez sin código del equipo
    Entonces solo uno de los dos registros se acepta
    Y el otro registro se rechaza porque falta el código del equipo
    Y existe una sola cuenta
    Y se emite un solo evento "AccountRegistered"

  Escenario: Dos personas se registran a la vez con el mismo nombre de usuario y solo una lo consigue
    Cuando "ana" y "ana" se registran a la vez sin código del equipo
    Entonces solo uno de los dos registros se acepta
    Y el otro registro se rechaza porque falta el código del equipo
    Y existe una sola cuenta
    Y se emite un solo evento "AccountRegistered"

  Esquema del escenario: Se rechaza una contraseña que no cumple las reglas
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "<contraseña>"
    Entonces el registro se rechaza porque la contraseña <motivo>
    Y no existe ninguna cuenta

    Ejemplos:
      | contraseña   | motivo                       |
      | Ab-1x        | tiene menos de 8 caracteres  |
      | clave-de-ana | no tiene una letra mayúscula |
      | CLAVE-DE-ANA | no tiene una letra minúscula |
      | ClaveDeAna   | no tiene un símbolo especial |

  Esquema del escenario: Se acepta un nombre de usuario que cumple las reglas
    Cuando una persona se registra sin código del equipo con el nombre de usuario "<nombre>" y la contraseña "Clave-de-Ana"
    Entonces existe una cuenta activa con el nombre de usuario "<nombre>"

    Ejemplos:
      | nombre                           |
      | ana                              |
      | ana.lopez_99-dev                 |
      | ana123                           |
      | ana.123                          |
      | a123456789b123456789c123456789d1 |

  Esquema del escenario: Se rechaza un nombre de usuario que no cumple las reglas
    Cuando una persona se registra sin código del equipo con el nombre de usuario "<nombre>" y la contraseña "Clave-de-Ana"
    Entonces el registro se rechaza porque el nombre de usuario <motivo>
    Y no existe ninguna cuenta

    Ejemplos:
      | nombre                            | motivo                               |
      | an                                | tiene menos de 3 caracteres          |
      | a123456789b123456789c123456789d12 | tiene más de 32 caracteres           |
      | Ana                               | tiene caracteres no permitidos       |
      | ana lopez                         | tiene caracteres no permitidos       |
      | ana@lopez                         | tiene caracteres no permitidos       |
      | añasco                            | tiene caracteres no permitidos       |
      | -ana123                           | no empieza por una letra             |
      | .ana                              | no empieza por una letra             |
      | _ana                              | no empieza por una letra             |
      | 123ana                            | no empieza por una letra             |
      | 123                               | no empieza por una letra             |
      | ana.                              | no termina en letra o dígito         |
      | ana_                              | no termina en letra o dígito         |
      | ana-                              | no termina en letra o dígito         |
      | ana..lopez                        | tiene caracteres especiales seguidos |
      | ana__lopez                        | tiene caracteres especiales seguidos |
      | ana-_lopez                        | tiene caracteres especiales seguidos |

  Escenario: La cuenta guarda el correo, sin espacios y en minúsculas
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana", el correo " Ana@Ejemplo.COM " y la contraseña "Clave-de-Ana"
    Entonces la cuenta "ana" tiene el correo "ana@ejemplo.com"

  Esquema del escenario: Se rechaza un registro sin un correo válido
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana", el correo "<correo>" y la contraseña "Clave-de-Ana"
    Entonces el registro se rechaza porque el correo <motivo>
    Y no existe ninguna cuenta

    Ejemplos:
      | correo                 | motivo                     |
      |                        | falta                      |
      | ana                    | no tiene un formato válido |
      | ana@ejemplo            | no tiene un formato válido |
      | ana@@ejemplo.com       | no tiene un formato válido |
      | ana@ejem/plo.com       | no tiene un formato válido |
      | ana..lopez@ejemplo.com | no tiene un formato válido |
