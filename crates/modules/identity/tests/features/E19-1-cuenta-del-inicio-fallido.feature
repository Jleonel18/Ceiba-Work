# language: es
@E19-1
Característica: La cuenta de un inicio de sesión fallido
  Como quien opera el servidor
  quiero saber de qué cuenta era la contraseña equivocada
  para registrar el inicio de sesión fallido con su cuenta (D64).

  Quien inicia sesión recibe el mismo rechazo de siempre, exista o no la
  cuenta: solo el registro del servidor la nombra, por su id.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que el reloj marca "2026-12-16T15:00:00Z"
    Y que "ana" ya creó la primera cuenta

  Escenario: Una contraseña equivocada dice de qué cuenta era
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Otra"
    Entonces el inicio de sesión se rechaza porque el usuario o la contraseña no son correctos
    Y el rechazo dice que la cuenta era la de "ana"

  Escenario: Un nombre de usuario sin cuenta no dice ninguna
    Cuando "luis" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque el usuario o la contraseña no son correctos
    Y el rechazo no dice ninguna cuenta

  Escenario: Una cuenta desactivada también dice de qué cuenta era
    Dado que la cuenta "ana" está desactivada
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque el usuario o la contraseña no son correctos
    Y el rechazo dice que la cuenta era la de "ana"

  Escenario: Un nombre de usuario que no cumple las reglas no dice ninguna
    Cuando "a b" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque el usuario o la contraseña no son correctos
    Y el rechazo no dice ninguna cuenta
