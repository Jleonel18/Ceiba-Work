# language: es
@E13-1
Característica: Abrir el espacio de trabajo local
  Como usuario sin servidor
  quiero trabajar en modo local, con los datos guardados en mi equipo,
  para usar el sistema sin instalar ni administrar un servidor.

  En modo local hay una sola persona y no hay inicio de sesión (D63). En el
  primer arranque se crean la cuenta local, sin email ni contraseña, y su
  organización, de la que es owner. La organización tiene un código del
  equipo generado, que nunca se muestra ni se usa.

  Antecedentes:
    Dado un espacio de trabajo local nuevo, sin cuentas

  Escenario: El primer arranque crea la cuenta local y su organización
    Cuando la persona abre el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Entonces existe una cuenta activa con el nombre de usuario "ana"
    Y la cuenta "ana" es local, sin email ni contraseña
    Y existe la organización "Mi trabajo"
    Y "ana" es owner de la organización

  Escenario: Abrir el espacio de trabajo emite eventos de dominio
    Cuando la persona abre el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Entonces se emite el evento "AccountRegistered" para la cuenta "ana"
    Y se emite el evento "OrganizationFounded" para la cuenta "ana"

  Escenario: El espacio de trabajo local se abre una sola vez
    Dado que la persona ya abrió el espacio de trabajo local como "ana"
    Cuando la persona abre el espacio de trabajo local como "luis" con la organización "Otra"
    Entonces la apertura se rechaza porque el espacio de trabajo ya está abierto
    Y no existe la cuenta "luis"
    Y existe una sola organización

  Escenario: El nombre de la organización se guarda sin espacios a los lados
    Cuando la persona abre el espacio de trabajo local como "ana" con la organización "  Mi trabajo  "
    Entonces existe la organización "Mi trabajo"

  Esquema del escenario: Se rechaza un nombre de usuario que no cumple las reglas
    Cuando la persona abre el espacio de trabajo local como "<nombre>" con la organización "Mi trabajo"
    Entonces el registro se rechaza porque el nombre de usuario <motivo>
    Y no existe ninguna cuenta

    Ejemplos:
      | nombre                            | motivo                         |
      | an                                | tiene menos de 3 caracteres    |
      | a123456789b123456789c123456789d12 | tiene más de 32 caracteres     |
      | Ana                               | tiene caracteres no permitidos |

  Escenario: Se rechaza un nombre de organización hecho solo de espacios
    Cuando la persona abre el espacio de trabajo local como "ana" con la organización "   "
    Entonces el registro se rechaza porque el nombre de la organización falta
    Y no existe ninguna cuenta

  Escenario: La cuenta local nunca inicia sesión
    Dado que la persona ya abrió el espacio de trabajo local como "ana"
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Ana"
    Entonces el inicio de sesión se rechaza porque el usuario o la contraseña no son correctos
    Y "ana" no tiene ninguna sesión

  Escenario: En un servidor ya fundado no se puede abrir un espacio de trabajo local
    Dado que "ana" ya creó la primera cuenta
    Cuando la persona abre el espacio de trabajo local como "luis" con la organización "Otra"
    Entonces la apertura se rechaza porque el espacio de trabajo ya está abierto
    Y no existe la cuenta "luis"
