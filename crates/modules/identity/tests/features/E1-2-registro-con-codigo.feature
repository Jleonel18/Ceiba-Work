# language: es
@E1-2
Característica: Registro con el código del equipo
  Como persona del equipo
  quiero registrarme con el código del equipo de una organización
  y entrar en ella como miembro, para que no entre cualquiera.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"

  Escenario: Fundar la organización genera su código del equipo
    Cuando una persona funda la organización "Ceiba" con el nombre de usuario "ana" y la contraseña "Clave-de-Ana"
    Entonces el código del equipo de la organización es "K7QM-2XRD-9TFA"

  Escenario: El owner puede ver el código del equipo para compartirlo
    Dado que "ana" ya creó la primera cuenta
    Cuando "ana" consulta el código del equipo
    Entonces obtiene el código del equipo "K7QM-2XRD-9TFA"

  Escenario: Un admin de la organización puede ver el código del equipo
    Dado que "ana" ya creó la primera cuenta
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Cuando "marta" consulta el código del equipo
    Entonces obtiene el código del equipo "K7QM-2XRD-9TFA"

  Escenario: Un miembro no puede ver el código del equipo
    Dado que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Cuando "luis" consulta el código del equipo
    Entonces la consulta se rechaza porque no tiene permiso

  Escenario: Un admin con la cuenta desactivada no puede ver el código del equipo
    Dado que "ana" ya creó la primera cuenta
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Y que la cuenta "marta" está desactivada
    Cuando "marta" consulta el código del equipo
    Entonces la consulta se rechaza porque no tiene permiso

  Escenario: Quien no pertenece a la organización no puede ver su código
    Dado que "ana" ya creó la primera cuenta
    Y que "pedro" solo pertenece a otra organización
    Cuando "pedro" consulta el código del equipo
    Entonces la consulta se rechaza porque no tiene permiso

  Escenario: Una persona se registra con el código del equipo y entra como miembro
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "luis" y la contraseña "Clave-de-Luis"
    Entonces existe una cuenta activa con el nombre de usuario "luis"
    Y "luis" es miembro de la organización

  Escenario: Registrarse con el código del equipo emite eventos de dominio
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "luis" y la contraseña "Clave-de-Luis"
    Entonces se emite el evento "AccountRegistered" para la cuenta "luis"
    Y se emite el evento "MemberJoinedOrganization" para la cuenta "luis"

  Esquema del escenario: El código se acepta aunque se escriba en minúsculas o sin guiones
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "<código>", el nombre de usuario "luis" y la contraseña "Clave-de-Luis"
    Entonces existe una cuenta activa con el nombre de usuario "luis"
    Y "luis" es miembro de la organización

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

  Escenario: En un servidor nuevo ningún código sirve
    Cuando una persona se registra con el código del equipo "AAAA-BBBB-CCCC", el nombre de usuario "ana" y la contraseña "Clave-de-Ana"
    Entonces el registro se rechaza porque el código del equipo no es correcto
    Y no existe ninguna cuenta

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
    Y la organización tiene 2 miembros

  Escenario: Con el código correcto se siguen aplicando las reglas del nombre de usuario
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "Luis" y la contraseña "Clave-de-Luis"
    Entonces el registro se rechaza porque el nombre de usuario tiene caracteres no permitidos

  Escenario: Con el código correcto se siguen aplicando las reglas de la contraseña
    Dado que "ana" ya creó la primera cuenta
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "luis" y la contraseña "clave"
    Entonces el registro se rechaza porque la contraseña tiene menos de 8 caracteres
    Y no existe la cuenta "luis"

  Escenario: Se rechaza un correo que ya usa otra cuenta, aunque cambien las mayúsculas
    Dado que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "luis", el correo "ANA@ejemplo.com" y la contraseña "Clave-de-Luis"
    Entonces el registro se rechaza porque el correo ya está en uso
    Y no existe la cuenta "luis"
    Y la organización tiene 1 miembro

  Escenario: Sin el código correcto no se revela si un correo existe
    Dado que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Cuando una persona se registra con el código del equipo "AAAA-BBBB-CCCC", el nombre de usuario "luis", el correo "ana@ejemplo.com" y la contraseña "Clave-de-Luis"
    Entonces el registro se rechaza porque el código del equipo no es correcto
