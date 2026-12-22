# language: es
@E1-3
Característica: Iniciar y cerrar sesión
  Como usuario
  quiero iniciar sesión con mi nombre de usuario y cerrarla
  y que la sesión dure 30 días.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que el reloj marca "2026-11-10T15:00:00Z"
    Y que "ana" ya creó la primera cuenta

  Escenario: Iniciar sesión con el nombre de usuario y la contraseña
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces recibe una sesión que vence el "2026-12-10T15:00:00Z"
    Y con la sesión del "portátil" se reconoce a "ana"

  Escenario: Iniciar sesión emite un evento de dominio
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces se emite el evento "SessionStarted" para la cuenta "ana"

  Escenario: El token de la sesión no se guarda en texto plano
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces la sesión guardada no contiene el token del "portátil"

  Esquema del escenario: Se rechaza el inicio de sesión con datos incorrectos
    Cuando "<nombre>" inicia sesión desde "portátil" con la contraseña "<contraseña>"
    Entonces el inicio de sesión se rechaza porque el usuario o la contraseña no son correctos
    Y "ana" no tiene ninguna sesión

    Ejemplos:
      | nombre | contraseña      |
      | ana    | Clave-de-Otra   |
      | ana    | clave-de-prueba |
      | Ana    | Clave-de-Prueba |
      | luis   | Clave-de-Prueba |

  Escenario: La sesión sirve durante 30 días
    Dado que "ana" inició sesión desde "portátil"
    Cuando pasan 29 días
    Entonces con la sesión del "portátil" se reconoce a "ana"

  Escenario: A los 30 días la sesión vence
    Dado que "ana" inició sesión desde "portátil"
    Cuando pasan 30 días
    Entonces la sesión del "portátil" ya no sirve

  Escenario: Si se activa la renovación, usar la sesión la extiende 30 días desde ese uso
    Dado que las sesiones se renuevan con el uso
    Y que "ana" inició sesión desde "portátil"
    Y que pasan 20 días
    Cuando "ana" usa la sesión del "portátil"
    Y pasan 20 días
    Entonces con la sesión del "portátil" se reconoce a "ana"
    Y se emite el evento "SessionRenewed" para la cuenta "ana"

  Escenario: Si se activa la renovación, una sesión sin usar vence igual a los 30 días
    Dado que las sesiones se renuevan con el uso
    Y que "ana" inició sesión desde "portátil"
    Cuando pasan 30 días
    Entonces la sesión del "portátil" ya no sirve

  Escenario: Un token que no corresponde a ninguna sesión no sirve
    Entonces el token "token-inventado" no sirve

  Escenario: Cerrar sesión la revoca y emite un evento de dominio
    Dado que "ana" inició sesión desde "portátil"
    Cuando "ana" cierra la sesión del "portátil"
    Entonces la sesión del "portátil" ya no sirve
    Y se emite el evento "SessionRevoked" para la cuenta "ana"

  Escenario: Cerrar una sesión no cierra las demás
    Dado que "ana" inició sesión desde "portátil"
    Y que "ana" inició sesión desde "teléfono"
    Cuando "ana" cierra la sesión del "portátil"
    Entonces la sesión del "portátil" ya no sirve
    Y con la sesión del "teléfono" se reconoce a "ana"

  Escenario: Ver las sesiones propias, activas, revocadas y vencidas
    Dado que "ana" inició sesión desde "portátil"
    Y que pasan 10 días
    Y que "ana" inició sesión desde "teléfono"
    Y que "ana" inició sesión desde "navegador"
    Y que "ana" cerró la sesión del "navegador"
    Y que pasan 25 días
    Cuando "ana" consulta sus sesiones
    Entonces ve estas sesiones:
      | dispositivo | estado    | inicio               | vence                |
      | teléfono    | activa    | 2026-11-20T15:00:00Z | 2026-12-20T15:00:00Z |
      | navegador   | revocada  | 2026-11-20T15:00:00Z | 2026-12-20T15:00:00Z |
      | portátil    | vencida   | 2026-11-10T15:00:00Z | 2026-12-10T15:00:00Z |

  Escenario: Cada usuario ve solo sus sesiones
    Dado que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "ana" inició sesión desde "portátil"
    Y que "luis" inició sesión desde "teléfono"
    Cuando "luis" consulta sus sesiones
    Entonces ve estas sesiones:
      | dispositivo | estado | inicio               | vence                |
      | teléfono    | activa | 2026-11-10T15:00:00Z | 2026-12-10T15:00:00Z |

  Escenario: Nadie puede cerrar la sesión de otra persona
    Dado que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "ana" inició sesión desde "portátil"
    Cuando "luis" intenta cerrar la sesión del "portátil"
    Entonces el cierre se rechaza porque la sesión no es suya
    Y con la sesión del "portátil" se reconoce a "ana"

  Escenario: Si se cierra la misma sesión dos veces a la vez, se emite un solo evento
    Dado que "ana" inició sesión desde "portátil"
    Cuando "ana" cierra la sesión del "portátil" dos veces a la vez
    Entonces la sesión del "portátil" ya no sirve
    Y se emite un solo evento "SessionRevoked" para la cuenta "ana"

  Escenario: Las sesiones que terminaron hace 90 días se olvidan del almacenamiento
    Dado que "ana" inició sesión desde "portátil"
    Y que "ana" inició sesión desde "teléfono"
    Y que "ana" cerró la sesión del "teléfono"
    Y que pasan 90 días
    Cuando el sistema olvida las sesiones terminadas
    Entonces "ana" tiene guardada solo la sesión del "portátil"
    Dado que pasan 30 días
    Cuando el sistema olvida las sesiones terminadas
    Entonces "ana" no tiene guardada ninguna sesión
