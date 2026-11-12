# language: es
@E1-2
Característica: Registro con el código del equipo
  Como persona del equipo
  quiero registrarme con el código del equipo
  para que no entre cualquiera.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"

  Escenario: Crear la primera cuenta genera el código del equipo
    Cuando una persona se registra sin código del equipo con el nombre de usuario "ana" y la contraseña "Clave-de-Ana"
    Entonces el código del equipo del servidor es "K7QM-2XRD-9TFA"

  Escenario: El admin del servidor puede ver el código del equipo para compartirlo
    Dado que "ana" ya creó la primera cuenta
    Cuando "ana" consulta el código del equipo
    Entonces obtiene el código del equipo "K7QM-2XRD-9TFA"

  Escenario: Quien no es admin del servidor no puede ver el código del equipo
    Dado que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Cuando "luis" consulta el código del equipo
    Entonces la consulta se rechaza porque no es admin del servidor

  Escenario: Una persona se registra con el código del equipo y queda como usuario
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "luis" y la contraseña "Clave-de-Luis"
    Entonces existe una cuenta activa con el nombre de usuario "luis"
    Y la cuenta "luis" tiene el rol de servidor "user"

  Escenario: Registrarse con el código del equipo emite un evento de dominio
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "luis" y la contraseña "Clave-de-Luis"
    Entonces se emite el evento "AccountRegistered" para la cuenta "luis"

  Esquema del escenario: El código se acepta aunque se escriba en minúsculas o sin guiones
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "<código>", el nombre de usuario "luis" y la contraseña "Clave-de-Luis"
    Entonces existe una cuenta activa con el nombre de usuario "luis"

    Ejemplos:
      | código         |
      | k7qm-2xrd-9tfa |
      | K7QM2XRD9TFA   |
      | k7qm 2xrd 9tfa |

  Esquema del escenario: Se rechaza un código del equipo incorrecto
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "<código>", el nombre de usuario "luis" y la contraseña "Clave-de-Luis"
    Entonces el registro se rechaza porque el código del equipo no es correcto
    Y no existe la cuenta "luis"

    Ejemplos:
      | código          |
      | AAAA-BBBB-CCCC  |
      | K7QM-2XRD       |
      | no-es-un-codigo |

  Escenario: Se rechaza un nombre de usuario que ya está en uso
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "ana" y la contraseña "Clave-de-Otra"
    Entonces el registro se rechaza porque el nombre de usuario ya está en uso
    Y existe una sola cuenta

  Escenario: Sin el código correcto no se revela si un nombre de usuario existe
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "AAAA-BBBB-CCCC", el nombre de usuario "ana" y la contraseña "Clave-de-Otra"
    Entonces el registro se rechaza porque el código del equipo no es correcto

  Escenario: Dos personas se registran a la vez con el mismo nombre de usuario y solo una lo consigue
    Dado que "ana" ya creó la primera cuenta
    Cuando dos personas se registran a la vez con el código del equipo "K7QM-2XRD-9TFA" y el nombre de usuario "luis"
    Entonces solo uno de los dos registros se acepta
    Y el otro registro se rechaza porque el nombre de usuario ya está en uso
    Y existen 2 cuentas

  Escenario: Con el código correcto se siguen aplicando las reglas del nombre de usuario
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "Luis" y la contraseña "Clave-de-Luis"
    Entonces el registro se rechaza porque el nombre de usuario tiene caracteres no permitidos

  Escenario: Con el código correcto se siguen aplicando las reglas de la contraseña
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "luis" y la contraseña "clave"
    Entonces el registro se rechaza porque la contraseña tiene menos de 8 caracteres
    Y no existe la cuenta "luis"

  Escenario: En un servidor nuevo el código enviado se ignora y la persona queda como admin
    Cuando una persona se registra con el código del equipo "AAAA-BBBB-CCCC", el nombre de usuario "ana" y la contraseña "Clave-de-Ana"
    Entonces existe una cuenta activa con el nombre de usuario "ana"
    Y la cuenta "ana" tiene el rol de servidor "admin"

  Escenario: Se rechaza un correo que ya usa otra cuenta, aunque cambien las mayúsculas
    Dado que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "luis", el correo "ANA@ejemplo.com" y la contraseña "Clave-de-Luis"
    Entonces el registro se rechaza porque el correo ya está en uso
    Y no existe la cuenta "luis"

  Escenario: Sin el código correcto no se revela si un correo existe
    Dado que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Cuando una persona se registra con el código del equipo "AAAA-BBBB-CCCC", el nombre de usuario "luis", el correo "ana@ejemplo.com" y la contraseña "Clave-de-Luis"
    Entonces el registro se rechaza porque el código del equipo no es correcto
