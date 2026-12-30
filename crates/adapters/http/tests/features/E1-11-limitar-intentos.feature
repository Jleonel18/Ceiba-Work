# language: es
@E1-11 @E13-3
Característica: Limitar los intentos desde el navegador
  Como sistema
  quiero limitar los intentos de inicio de sesión y las peticiones sin sesión
  para que nadie adivine contraseñas a fuerza de probar ni tumbe el servidor.

  Tres límites, cada uno con su respuesta:
  - por cuenta: tras 5 fallos seguidos hay que esperar (429 "too_many_attempts");
  - por dirección de origen: 20 peticiones por minuto a las puertas que no
    piden sesión (429 "too_many_requests");
  - comprobaciones de contraseña a la vez: las que el servidor aguanta
    (503 "server_busy").
  Toda respuesta de límite dice en "Retry-After" cuántos segundos esperar.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-16T15:00:00Z"
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya fundó la organización "Ceiba"

  # --- Por cuenta ---

  Escenario: Tras cinco fallos seguidos el servidor dice cuánto hay que esperar
    Dado que "ana" falló 5 veces seguidas al iniciar sesión desde el navegador
    Cuando "ana" inicia sesión desde el navegador "portátil"
    Entonces el servidor responde 429 con el error "too_many_attempts"
    Y la respuesta pide reintentar en 60 segundos
    Y el navegador no recibe ninguna cookie de sesión

  Escenario: Un nombre de usuario que no existe recibe la misma respuesta
    Dado que "nadie" falló 5 veces seguidas al iniciar sesión desde el navegador
    Cuando "nadie" intenta iniciar sesión con la contraseña "Clave-de-Prueba"
    Entonces el servidor responde 429 con el error "too_many_attempts"
    Y la respuesta pide reintentar en 60 segundos

  Escenario: Pasada la espera se puede volver a entrar
    Dado que "ana" falló 5 veces seguidas al iniciar sesión desde el navegador
    Y que pasan 60 segundos
    Cuando "ana" inicia sesión desde el navegador "portátil"
    Entonces el servidor responde 201

  # --- Dispositivos conocidos ---

  Escenario: Entrar bien deja en el navegador la marca de dispositivo conocido
    Cuando "ana" inicia sesión desde el navegador "portátil"
    Entonces el navegador "portátil" recibe la cookie de dispositivo con "HttpOnly", "Secure", "SameSite=Strict" y "Path=/api/v1"
    Y la cookie de dispositivo dura 365 días
    Y el cuerpo de la respuesta no contiene la marca del dispositivo

  Escenario: Desde un navegador conocido se entra aunque alguien bloquee el nombre
    Dado que "ana" inició sesión desde el navegador "portátil"
    Y que el navegador "portátil" cerró su sesión
    Y que "ana" falló 5 veces seguidas al iniciar sesión desde el navegador
    Cuando "ana" inicia sesión desde el navegador "portátil"
    Entonces el servidor responde 201

  Escenario: Desde un navegador desconocido la espera sigue
    Dado que "ana" inició sesión desde el navegador "portátil"
    Y que "ana" falló 5 veces seguidas al iniciar sesión desde el navegador
    Cuando "ana" inicia sesión desde el navegador "teléfono"
    Entonces el servidor responde 429 con el error "too_many_attempts"

  Escenario: Cambiar la contraseña desde un navegador conserva ese dispositivo y olvida los demás
    Dado que "ana" inició sesión desde el navegador "portátil"
    Y que "ana" inició sesión desde el navegador "teléfono"
    Y que el navegador "portátil" cambió la contraseña de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Y que el navegador "portátil" cerró su sesión
    Y que el navegador "teléfono" cerró su sesión
    Y que "ana" falló 5 veces seguidas al iniciar sesión desde el navegador
    Cuando "ana" inicia sesión desde el navegador "portátil" con la contraseña "Otra-Clave-Nueva"
    Entonces el servidor responde 201
    Cuando "ana" inicia sesión desde el navegador "teléfono" con la contraseña "Otra-Clave-Nueva"
    Entonces el servidor responde 429 con el error "too_many_attempts"

  Escenario: Cerrar la sesión no borra la marca de dispositivo
    Dado que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" cierra su sesión
    Entonces el navegador "portátil" conserva la cookie de dispositivo

  # --- Por dirección de origen ---

  Escenario: Una dirección no puede hacer más de 20 peticiones por minuto a las puertas sin sesión
    Dado que la dirección "203.0.113.7" intentó iniciar sesión 20 veces con nombres distintos
    Y que pasan 15 segundos
    Cuando la dirección "203.0.113.7" intenta iniciar sesión como "ana"
    Entonces el servidor responde 429 con el error "too_many_requests"
    Y la respuesta pide reintentar en 45 segundos

  Esquema del escenario: El límite por dirección cubre todas las puertas que no piden sesión
    Dado que la dirección "203.0.113.7" intentó iniciar sesión 20 veces con nombres distintos
    Cuando la dirección "203.0.113.7" intenta <acción>
    Entonces el servidor responde 429 con el error "too_many_requests"

    Ejemplos:
      | acción                                         |
      | fundar una organización                        |
      | registrarse con el código del equipo           |
      | usar un código para restablecer una contraseña |
      | reactivar una cuenta                           |

  Escenario: El límite de una dirección no afecta a las demás
    Dado que la dirección "203.0.113.7" intentó iniciar sesión 20 veces con nombres distintos
    Cuando la dirección "198.51.100.9" intenta iniciar sesión como "ana"
    Entonces el servidor responde 201

  Escenario: Pasado el minuto la dirección puede volver a intentar
    Dado que la dirección "203.0.113.7" intentó iniciar sesión 20 veces con nombres distintos
    Y que pasan 60 segundos
    Cuando la dirección "203.0.113.7" intenta iniciar sesión como "ana"
    Entonces el servidor responde 201

  Escenario: Las peticiones con sesión no gastan el límite de las puertas sin sesión
    Dado que "ana" inició sesión desde el navegador "portátil" con la dirección "203.0.113.7"
    Cuando el navegador "portátil" pregunta quién soy 30 veces
    Entonces todas las respuestas son 200

  Escenario: Veintiuna peticiones a la vez desde una dirección: solo pasan veinte
    Cuando la dirección "203.0.113.7" intenta iniciar sesión 21 veces a la vez con nombres distintos
    Entonces 20 de las respuestas son 401
    Y 1 de las respuestas es 429 con el error "too_many_requests"

  # --- Carga del servidor ---

  Escenario: Si el servidor ya comprueba todas las contraseñas que aguanta, pide volver en un momento
    Dado que el servidor comprueba como mucho 2 contraseñas a la vez
    Y que hay 2 comprobaciones de contraseña en curso
    Cuando "ana" inicia sesión desde el navegador "portátil"
    Entonces el servidor responde 503 con el error "server_busy"
    Y la respuesta pide reintentar en 1 segundos

  Escenario: Cuando una comprobación termina, la siguiente petición entra
    Dado que el servidor comprueba como mucho 2 contraseñas a la vez
    Y que hay 2 comprobaciones de contraseña en curso
    Y que termina una de las comprobaciones en curso
    Cuando "ana" inicia sesión desde el navegador "portátil"
    Entonces el servidor responde 201

  Escenario: Un cuerpo demasiado grande se rechaza sin leerlo entero
    Cuando un navegador envía a "POST /api/v1/sessions" un cuerpo de 100000 bytes
    Entonces el servidor responde 413 con el error "payload_too_large"
