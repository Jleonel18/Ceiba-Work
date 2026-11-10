# language: es
@E1-1
Característica: Primera cuenta del servidor
  Como primera persona en un servidor nuevo
  quiero crear mi cuenta
  para quedar como admin del servidor.

  Antecedentes:
    Dado un servidor nuevo sin cuentas

  Escenario: La primera cuenta se crea sin código del equipo y queda como admin del servidor
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "clave-larga-de-ana"
    Entonces existe una cuenta activa con el nombre de usuario "ana"
    Y la cuenta "ana" tiene el rol de servidor "admin"

  Escenario: Registrar la primera cuenta emite un evento de dominio
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "clave-larga-de-ana"
    Entonces se emite el evento "AccountRegistered" para la cuenta "ana"

  Escenario: La contraseña no se guarda en texto plano
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "clave-larga-de-ana"
    Entonces la contraseña guardada de la cuenta "ana" no es "clave-larga-de-ana"
