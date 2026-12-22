# language: es
@E1-12
Característica: Tokens personales
  Como usuario
  quiero crear tokens personales para mis aplicaciones y asistentes, de solo lectura o también con cambios,
  y revocarlos cuando quiera, para que entren en mi organización en mi nombre sin saber mi contraseña.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que el reloj marca "2026-11-10T15:00:00Z"
    Y que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"

  Escenario: Con el token se entra en nombre de quien lo creó
    Cuando "luis" crea el token "Claude" con el acceso "write"
    Entonces con el token "Claude" se entra como "luis" con el acceso "write"
    Y se emite el evento "AccessTokenCreated" para la cuenta "luis"

  Escenario: El token dura un año
    Dado que "luis" creó el token "Claude" con el acceso "read"
    Cuando pasan 364 días
    Entonces con el token "Claude" se entra como "luis" con el acceso "read"
    Cuando pasan 1 días
    Entonces el token "Claude" ya no deja entrar

  Escenario: El token no se guarda en texto plano
    Cuando "luis" crea el token "Claude" con el acceso "write"
    Entonces lo guardado del token "Claude" no contiene el token

  Esquema del escenario: El nombre del token tiene que decir algo
    Cuando "luis" crea el token "<nombre>" con el acceso "read"
    Entonces el token se rechaza por su nombre
    Y "luis" no tiene tokens

    Ejemplos:
      | nombre                                                        |
      |                                                               |
      | Un nombre de más de sesenta caracteres no cabe en la lista... |

  Escenario: Cada quien ve solo sus tokens, primero los que sirven
    Dado que "ana" creó el token "Informes" con el acceso "read"
    Y que "luis" creó el token "Viejo" con el acceso "read"
    Y que "luis" creó el token "Claude" con el acceso "write"
    Y que "luis" revocó el token "Viejo"
    Entonces los tokens de "luis" son "Claude: active, Viejo: revoked"

  Escenario: Un token revocado deja de servir al momento
    Dado que "luis" creó el token "Claude" con el acceso "write"
    Cuando "luis" revoca el token "Claude"
    Entonces el token "Claude" ya no deja entrar
    Y se emite el evento "AccessTokenRevoked" para la cuenta "luis"

  Escenario: Revocar dos veces no cambia nada
    Dado que "luis" creó el token "Claude" con el acceso "write"
    Y que "luis" revocó el token "Claude"
    Cuando "luis" revoca el token "Claude"
    Entonces se emite el evento "AccessTokenRevoked" para la cuenta "luis"

  Escenario: Nadie revoca el token de otra persona
    Dado que "luis" creó el token "Claude" con el acceso "write"
    Cuando "ana" revoca el token "Claude"
    Entonces la revocación se rechaza porque ese token no es suyo
    Y con el token "Claude" se entra como "luis" con el acceso "write"

  Escenario: Cambiar la contraseña cierra también los tokens
    Dado que "luis" creó el token "Claude" con el acceso "write"
    Y que "luis" inició sesión desde "portátil"
    Cuando "luis" cambia su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-Larga"
    Entonces el token "Claude" ya no deja entrar
    Y los tokens de "luis" son "Claude: password_changed"

  Escenario: Quien sale de la organización no entra con su token hasta que vuelve
    Dado que "luis" creó el token "Claude" con el acceso "write"
    Cuando "ana" expulsa a "luis"
    Entonces el token "Claude" ya no deja entrar
    Cuando "ana" readmite a "luis"
    Entonces con el token "Claude" se entra como "luis" con el acceso "write"

  Escenario: Quien no es de la organización no crea tokens en ella
    Dado que "ana" expulsó a "luis"
    Cuando "luis" crea el token "Claude" con el acceso "read"
    Entonces el token se rechaza porque no está permitido

  Escenario: Un token inventado no deja entrar
    Entonces el token personal "ceiba_inventado" no deja entrar

  Escenario: Los tokens terminados hace tiempo se olvidan
    Dado que "luis" creó el token "Viejo" con el acceso "read"
    Y que "luis" revocó el token "Viejo"
    Cuando pasan 90 días
    Y el servidor limpia los tokens terminados
    Entonces "luis" no tiene tokens
