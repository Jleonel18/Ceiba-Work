# language: es
@E1-11
Característica: Limitar los intentos de inicio de sesión
  Como sistema
  quiero limitar los intentos de inicio de sesión de cada cuenta
  para que nadie adivine una contraseña a fuerza de probar.

  Cada intento se cuenta antes de comprobar la contraseña. Tras 5 intentos
  fallidos seguidos hay que esperar 1 minuto; cada intento fallido más
  duplica la espera, hasta 15 minutos. Entrar bien, o pasar una hora sin
  intentos, pone la cuenta a cero. La espera nunca es permanente.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que el reloj marca "2026-11-16T15:00:00Z"
    Y que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"

  Escenario: Los cinco primeros intentos fallidos se rechazan como siempre
    Cuando "ana" falla 5 veces seguidas al iniciar sesión
    Entonces los 5 intentos se rechazan porque el usuario o la contraseña no son correctos

  Escenario: Tras cinco fallos seguidos hay que esperar un minuto, aunque la contraseña sea la buena
    Dado que "ana" falló 5 veces seguidas al iniciar sesión
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos hasta el "2026-11-16T15:01:00Z"
    Y "ana" no tiene ninguna sesión

  Escenario: Durante la espera no se comprueba ninguna contraseña
    Dado que "ana" falló 5 veces seguidas al iniciar sesión
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces durante ese intento no se comprobó ninguna contraseña

  Escenario: Pasada la espera se puede volver a entrar
    Dado que "ana" falló 5 veces seguidas al iniciar sesión
    Y que pasan 60 segundos
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces recibe una sesión que vence el "2026-12-16T15:01:00Z"

  Esquema del escenario: Cada fallo más duplica la espera, hasta 15 minutos
    Dado que "ana" falló <fallos> veces seguidas al iniciar sesión, esperando cada vez que hizo falta
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos durante <espera> minutos

    Ejemplos:
      | fallos | espera |
      | 5      | 1      |
      | 6      | 2      |
      | 7      | 4      |
      | 8      | 8      |
      | 9      | 15     |
      | 12     | 15     |

  Escenario: Los intentos hechos durante la espera no la alargan
    Dado que "ana" falló 5 veces seguidas al iniciar sesión
    Y que pasan 30 segundos
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Otra"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos hasta el "2026-11-16T15:01:00Z"

  Escenario: Entrar bien pone la cuenta de fallos a cero
    Dado que "ana" falló 4 veces seguidas al iniciar sesión
    Y que "ana" inició sesión desde "portátil"
    Cuando "ana" falla 4 veces seguidas al iniciar sesión
    Entonces los 4 intentos se rechazan porque el usuario o la contraseña no son correctos

  Escenario: Una hora sin intentos pone la cuenta de fallos a cero
    Dado que "ana" falló 4 veces seguidas al iniciar sesión
    Y que pasan 60 minutos
    Cuando "ana" falla 4 veces seguidas al iniciar sesión
    Entonces los 4 intentos se rechazan porque el usuario o la contraseña no son correctos

  Escenario: La espera no cierra las sesiones que ya estaban abiertas
    Dado que "ana" inició sesión desde "teléfono"
    Y que "ana" falló 5 veces seguidas al iniciar sesión
    Entonces con la sesión del "teléfono" se reconoce a "ana"

  Escenario: Los fallos de una cuenta no afectan a otra
    Dado que "ana" falló 5 veces seguidas al iniciar sesión
    Cuando "luis" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces recibe una sesión que vence el "2026-12-16T15:00:00Z"

  Escenario: Un nombre de usuario que no existe recibe las mismas respuestas, para no revelar quién tiene cuenta
    Cuando "nadie" falla 5 veces seguidas al iniciar sesión
    Entonces los 5 intentos se rechazan porque el usuario o la contraseña no son correctos
    Cuando "nadie" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos hasta el "2026-11-16T15:01:00Z"

  Escenario: Una cuenta desactivada recibe las mismas respuestas
    Dado que la cuenta "luis" está desactivada
    Cuando "luis" falla 5 veces seguidas al iniciar sesión
    Entonces los 5 intentos se rechazan porque el usuario o la contraseña no son correctos
    Cuando "luis" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos hasta el "2026-11-16T15:01:00Z"

  Escenario: Elegir una contraseña nueva con un código de un solo uso quita la espera
    Dado que "luis" falló 5 veces seguidas al iniciar sesión
    Y que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "luis" usó el código para elegir la contraseña "Otra-Clave-Nueva"
    Cuando "luis" inicia sesión desde "portátil" con la contraseña "Otra-Clave-Nueva"
    Entonces recibe una sesión que vence el "2026-12-16T15:00:00Z"

  Escenario: Veinte intentos fallidos a la vez se cuentan uno por uno
    Cuando "ana" falla 20 veces a la vez al iniciar sesión
    Entonces 5 de esos intentos se rechazan porque el usuario o la contraseña no son correctos
    Y 15 de esos intentos se rechazan porque hay demasiados intentos
    Y en total se comprobaron 5 contraseñas

  Escenario: Entrar bien a la vez que alguien falla no deja la cuenta en espera
    Dado que "ana" falló 3 veces seguidas al iniciar sesión
    Cuando "ana" inicia sesión con la contraseña buena a la vez que alguien falla con su nombre
    Entonces "ana" recibe una sesión
    Y "ana" puede volver a iniciar sesión sin esperar

  Escenario: Los intentos de hace más de una hora se olvidan del almacenamiento
    Dado que "nadie" falló 2 veces seguidas al iniciar sesión
    Y que "ana" falló 1 veces seguidas al iniciar sesión
    Y que pasan 61 minutos
    Cuando el sistema olvida los intentos antiguos
    Entonces no queda guardado ningún intento de inicio de sesión

  Escenario: Olvidar los intentos antiguos no borra los recientes
    Dado que "nadie" falló 2 veces seguidas al iniciar sesión
    Y que pasan 61 minutos
    Y que "ana" falló 5 veces seguidas al iniciar sesión
    Cuando el sistema olvida los intentos antiguos
    Y "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos durante 1 minutos
