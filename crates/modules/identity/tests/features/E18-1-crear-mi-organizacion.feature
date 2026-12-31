# language: es
@E18-1
Característica: Crear mi propia organización
  Como usuario
  quiero crear mi propia organización y quedar como su owner,
  sin dejar las que ya tengo.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que el próximo código del equipo generado es "MMMM-NNNN-PPPP"

  Escenario: Queda como owner y conserva la que ya tenía
    Cuando "luis" crea la organización "Taller Sur"
    Entonces "luis" es miembro de la organización "Taller Sur" con el rol "owner"
    Y "luis" es miembro de la organización "Ceiba" con el rol "miembro"
    Y se emite el evento "OrganizationFounded" para la cuenta "luis"

  Escenario: Nadie más entra en ella al crearla
    Cuando "luis" crea la organización "Taller Sur"
    Entonces "ana" no pertenece a "Taller Sur"

  Escenario: Tiene su propio código del equipo
    Dado que "luis" creó la organización "Taller Sur"
    Cuando "ana" se une a "Taller Sur" con el código "MMMM-NNNN-PPPP"
    Entonces "ana" es miembro de la organización "Taller Sur" con el rol "miembro"

  Escenario: Dos organizaciones pueden llamarse igual
    Cuando "luis" crea la organización "Ceiba"
    Entonces "luis" pertenece a 2 organizaciones llamadas "Ceiba"

  Esquema del escenario: El nombre tiene que servir
    Cuando "luis" intenta crear una organización con el nombre <nombre>
    Entonces no se crea porque <motivo>
    Y "luis" solo pertenece a "Ceiba"

    Ejemplos:
      | nombre           | motivo                   |
      | vacío            | falta el nombre          |
      | de 81 caracteres | el nombre es muy largo   |

  Escenario: Quien fue expulsado de su única organización puede crear la suya
    Dado que "ana" expulsó a "luis"
    Cuando "luis" crea la organización "Taller Sur"
    Entonces "luis" es miembro de la organización "Taller Sur" con el rol "owner"

  Escenario: Con la cuenta desactivada no se crea nada
    Dado que la cuenta "luis" está desactivada
    Cuando "luis" intenta crear la organización "Taller Sur"
    Entonces no se crea porque no tiene permiso

  # El máximo es de organizaciones de las que se es owner, no de aquellas en
  # las que se trabaja (D107).

  Escenario: Cada persona crea hasta el máximo del servidor
    Dado que el servidor permite 2 organizaciones por persona
    Y que "luis" creó la organización "Taller Sur"
    Y que el próximo código del equipo generado es "PPPP-QQQQ-RRRR"
    Y que "luis" creó la organización "Taller Este"
    Cuando "luis" intenta crear la organización "Taller Oeste"
    Entonces no se crea porque ya tiene el máximo

  Escenario: La primera del servidor también cuenta para su owner
    Dado que el servidor permite 1 organización por persona
    Cuando "ana" intenta crear la organización "Taller Sur"
    Entonces no se crea porque ya tiene el máximo

  Escenario: Las organizaciones de otras personas no cuentan
    Dado que el servidor permite 1 organización por persona
    Cuando "luis" crea la organización "Taller Sur"
    Entonces "luis" es miembro de la organización "Taller Sur" con el rol "owner"

  Escenario: Con un máximo de 0 nadie crea organizaciones
    Dado que el servidor permite 0 organizaciones por persona
    Cuando "luis" intenta crear la organización "Taller Sur"
    Entonces no se crea porque ya tiene el máximo

  Escenario: Crear dos a la vez no pasa del máximo
    Dado que el servidor permite 1 organización por persona
    Y que el próximo código del equipo generado es "PPPP-QQQQ-RRRR"
    Cuando "luis" crea dos organizaciones a la vez
    Entonces solo se crea una de las dos
    Y la otra no se crea porque ya tiene el máximo

  Escenario: Si la cuenta se desactiva mientras la crea, no se guarda nada
    Cuando "luis" se desactiva justo antes de guardar su organización "Taller Sur"
    Entonces no se crea porque algo cambió mientras tanto
    Y "luis" solo pertenece a "Ceiba"

  # Nadie más que el propio owner cambia su contraseña (D22).

  @E1-6
  Escenario: Crear una organización anula el código para restablecer la contraseña
    Dado que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "luis" creó la organización "Taller Sur"
    Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
    Entonces el código se rechaza porque no sirve
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"

  @E1-10
  Escenario: Quien crea una organización no puede desactivar su cuenta
    Dado que "luis" inició sesión desde "portátil"
    Y que "luis" creó la organización "Taller Sur"
    Cuando "luis" intenta desactivar su cuenta desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces la desactivación se rechaza porque es owner de "Taller Sur"
