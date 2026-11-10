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

  Escenario: La contraseña no se guarda en texto plano
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "Clave-de-Ana"
    Entonces la contraseña guardada de la cuenta "ana" no es "Clave-de-Ana"

  Escenario: Solo la primera persona se registra sin código del equipo
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra sin código del equipo con el nombre de usuario "luis" y la contraseña "Clave-de-Luis"
    Entonces el registro se rechaza porque falta el código del equipo
    Y no existe la cuenta "luis"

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
