# language: es
@E1-8
Característica: Regenerar el código del equipo
  Como owner o admin de la organización
  quiero regenerar el código del equipo,
  para que el anterior deje de servir si llegó a quien no debía.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que el próximo código del equipo generado es "P3HW-8NCE-4JUB"

  Escenario: El owner regenera el código del equipo
    Cuando "ana" regenera el código del equipo
    Entonces obtiene el código del equipo nuevo "P3HW-8NCE-4JUB"
    Y el código del equipo de la organización es "P3HW-8NCE-4JUB"
    Y se emite el evento "TeamCodeRegenerated" para la cuenta "ana"

  Escenario: Un admin regenera el código del equipo
    Dado que "marta" es admin de la organización
    Cuando "marta" regenera el código del equipo
    Entonces obtiene el código del equipo nuevo "P3HW-8NCE-4JUB"
    Y el código del equipo de la organización es "P3HW-8NCE-4JUB"

  Escenario: El owner y los admins ven el código nuevo
    Dado que "marta" es admin de la organización
    Y que "ana" regeneró el código del equipo
    Cuando "marta" consulta el código del equipo
    Entonces obtiene el código del equipo "P3HW-8NCE-4JUB"

  Escenario: Con el código anterior ya no se registra nadie
    Dado que "ana" regeneró el código del equipo
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "pedro" y la contraseña "Clave-de-Pedro"
    Entonces el registro se rechaza porque el código del equipo no es correcto
    Y no existe la cuenta "pedro"

  Escenario: Con el código nuevo se registra quien lo recibe
    Dado que "ana" regeneró el código del equipo
    Cuando una persona se registra con el código del equipo "P3HW-8NCE-4JUB", el nombre de usuario "pedro" y la contraseña "Clave-de-Pedro"
    Entonces existe una cuenta activa con el nombre de usuario "pedro"
    Y "pedro" es miembro de la organización

  Escenario: Quienes ya pertenecían siguen en la organización
    Dado que "ana" regeneró el código del equipo
    Entonces "luis" es miembro de la organización
    Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Y la organización tiene 3 miembros

  Escenario: Un miembro no puede regenerar el código del equipo
    Cuando "luis" intenta regenerar el código del equipo
    Entonces la regeneración se rechaza porque no tiene permiso
    Y el código del equipo de la organización es "K7QM-2XRD-9TFA"
    Y no se emite el evento "TeamCodeRegenerated"

  Escenario: Un admin con la cuenta desactivada no puede regenerar el código del equipo
    Dado que "marta" es admin de la organización
    Y que la cuenta "marta" está desactivada
    Cuando "marta" intenta regenerar el código del equipo
    Entonces la regeneración se rechaza porque no tiene permiso
    Y el código del equipo de la organización es "K7QM-2XRD-9TFA"

  Escenario: Un admin expulsado no puede regenerar el código del equipo
    Dado que "marta" es admin de la organización
    Y que "ana" expulsó a "marta"
    Cuando "marta" intenta regenerar el código del equipo
    Entonces la regeneración se rechaza porque no tiene permiso
    Y el código del equipo de la organización es "K7QM-2XRD-9TFA"

  Escenario: Quien no pertenece a la organización no puede regenerar su código
    Dado que "pedro" solo pertenece a otra organización
    Cuando "pedro" intenta regenerar el código del equipo
    Entonces la regeneración se rechaza porque no tiene permiso
    Y el código del equipo de la organización es "K7QM-2XRD-9TFA"

  Escenario: Dos admins regeneran el código a la vez y solo uno lo consigue
    Dado que "marta" es admin de la organización
    Y que el próximo código del equipo generado es "Q5RT-6YZG-7VKM"
    Cuando "ana" y "marta" regeneran a la vez el código del equipo
    Entonces solo una de las dos regeneraciones se acepta
    Y la otra regeneración se rechaza porque el código cambió mientras tanto
    Y el código del equipo de la organización es el de la regeneración aceptada
    Y se emite un solo evento "TeamCodeRegenerated"

  Escenario: A quien expulsan mientras regenera el código no se le guarda el código nuevo
    Dado que "marta" es admin de la organización
    Cuando "ana" expulsa a "marta" mientras "marta" regenera el código del equipo
    Entonces la regeneración se rechaza porque el código cambió mientras tanto
    Y "marta" está expulsada de la organización
    Y el código del equipo de la organización es "K7QM-2XRD-9TFA"
    Y no se emite el evento "TeamCodeRegenerated"

  Escenario: Un registro con el código anterior que termina después de regenerarlo se rechaza
    Cuando "ana" regenera el código del equipo mientras una persona se registra con el código del equipo "K7QM-2XRD-9TFA" y el nombre de usuario "pedro"
    Entonces obtiene el código del equipo nuevo "P3HW-8NCE-4JUB"
    Y el registro se rechaza porque el código del equipo no es correcto
    Y no existe la cuenta "pedro"
    Y la organización tiene 3 miembros

  Escenario: A quien le desactivan la cuenta mientras regenera el código no se le guarda el código nuevo
    Dado que "marta" es admin de la organización
    Cuando la cuenta "marta" se desactiva mientras "marta" regenera el código del equipo
    Entonces la regeneración se rechaza porque el código cambió mientras tanto
    Y el código del equipo de la organización es "K7QM-2XRD-9TFA"
    Y no se emite el evento "TeamCodeRegenerated"
