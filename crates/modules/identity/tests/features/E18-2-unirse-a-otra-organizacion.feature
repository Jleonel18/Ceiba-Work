# language: es
@E18-2
Característica: Unirse a otra organización con su código
  Como usuario
  quiero unirme a otra organización con su código del equipo
  y entrar en ella como miembro, sin dejar las que ya tengo.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que existe la organización "Otra" con el código del equipo "BBBB-CCCC-DDDD"

  Escenario: Entra como miembro y conserva la que ya tenía
    Cuando "luis" se une a otra organización con el código "BBBB-CCCC-DDDD"
    Entonces "luis" queda en la organización "Otra"
    Y al consultar "luis" sus organizaciones ve "Ceiba" y "Otra" como miembro
    Y se emite el evento "MemberJoinedOrganization" para la cuenta "luis"

  Esquema del escenario: El código se acepta aunque se escriba en minúsculas o sin guiones
    Cuando "luis" se une a otra organización con el código "<código>"
    Entonces "luis" queda en la organización "Otra"

    Ejemplos:
      | código         |
      | bbbb-cccc-dddd |
      | BBBBCCCCDDDD   |
      | bbbb cccc dddd |

  Escenario: El papel que tiene en su organización no pasa a la nueva
    Cuando "ana" se une a otra organización con el código "BBBB-CCCC-DDDD"
    Entonces "ana" es miembro de la organización "Otra" con el rol "miembro"

  Esquema del escenario: Un código incorrecto no une a nadie
    Cuando "luis" intenta unirse a otra organización con el código "<código>"
    Entonces no se une porque el código del equipo no es correcto
    Y "luis" solo pertenece a "Ceiba"

    Ejemplos:
      | código          |
      | AAAA-BBBB-CCCC  |
      | BBBB-CCCC       |
      | no-es-un-codigo |

  Escenario: Quien ya es miembro no cambia de papel
    Cuando "ana" intenta unirse a otra organización con el código "K7QM-2XRD-9TFA"
    Entonces no se une porque ya es miembro
    Y "ana" es miembro de la organización "Ceiba" con el rol "owner"

  Escenario: El código no readmite a quien fue expulsado
    Dado que "ana" expulsó a "luis"
    Cuando "luis" intenta unirse a otra organización con el código "K7QM-2XRD-9TFA"
    Entonces no se une porque lo expulsaron de esa organización

  Escenario: Quien fue expulsado de su única organización puede unirse a otra
    Dado que "ana" expulsó a "luis"
    Cuando "luis" se une a otra organización con el código "BBBB-CCCC-DDDD"
    Entonces "luis" queda en la organización "Otra"

  Escenario: Con la cuenta desactivada no se une a nada
    Dado que la cuenta "luis" está desactivada
    Cuando "luis" intenta unirse a otra organización con el código "BBBB-CCCC-DDDD"
    Entonces no se une porque no tiene permiso

  Escenario: Si el código se regenera mientras se une, ya no sirve
    Cuando el código de "Otra" se regenera justo después de que "luis" lo use para unirse
    Entonces no se une porque el código del equipo no es correcto
    Y "luis" solo pertenece a "Ceiba"

  Escenario: Si la cuenta se desactiva mientras se une, no se guarda nada
    Cuando "luis" se desactiva justo antes de guardar su entrada con el código "BBBB-CCCC-DDDD"
    Entonces no se une porque algo cambió mientras tanto
    Y "luis" solo pertenece a "Ceiba"

  Escenario: Unirse dos veces a la vez solo cuenta una
    Cuando "luis" se une dos veces a la vez con el código "BBBB-CCCC-DDDD"
    Entonces solo una de las dos veces se une
    Y la otra se rechaza porque ya es miembro

  # Un código para restablecer la contraseña da el control de la cuenta en
  # todas sus organizaciones, así que solo sirve mientras la persona no
  # trabaje en otra (D22, D105).

  @E1-6
  Escenario: Unirse a otra organización anula el código para restablecer la contraseña
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "luis" se unió a otra organización con el código "BBBB-CCCC-DDDD"
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"

  @E1-6
  Escenario: Tampoco sirve el código de la organización que lo expulsó
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "ana" expulsó a "luis"
    Y que "luis" se unió a otra organización con el código "BBBB-CCCC-DDDD"
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve

  @E1-6
  Escenario: Si se une mientras alguien usa el código, la contraseña no cambia
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Cuando "luis" se une con el código "BBBB-CCCC-DDDD" mientras se usa el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"
