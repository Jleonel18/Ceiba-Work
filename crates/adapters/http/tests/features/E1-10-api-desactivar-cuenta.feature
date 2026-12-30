# language: es
@E1-10 @E13-3
Característica: La API para desactivar y reactivar mi cuenta
  Como usuario desde el navegador
  quiero desactivar mi cuenta en todo el servidor y volver con mi nombre de
  usuario y mi contraseña (D103).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-30T10:00:00Z"
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que "luis" inició sesión desde el navegador "teléfono"
    Y que "luis" inició sesión desde el navegador "tableta"

  Escenario: Se desactiva y no queda ninguna sesión abierta
    Cuando el navegador "teléfono" desactiva la cuenta con la contraseña "Clave-de-Prueba"
    Entonces el servidor responde 204
    Y el navegador recibe la orden de borrar la cookie de sesión
    Y la cookie que tenía el navegador "tableta" ya no sirve
    Cuando el navegador "portátil" consulta los miembros de la organización
    Entonces la respuesta trae estos miembros:
      | nombre | rol    | estado      | correo           |
      | ana    | owner  | activa      | ana@ejemplo.com  |
      | luis   | member | desactivada | luis@ejemplo.com |

  Escenario: Con una contraseña equivocada no se desactiva
    Cuando el navegador "teléfono" desactiva la cuenta con la contraseña "Clave-de-Otra"
    Entonces el servidor responde 422 con el error "wrong_current_password"
    Y el navegador "teléfono" sigue con su sesión

  Escenario: Tras 5 contraseñas equivocadas hay que esperar
    Cuando el navegador "teléfono" desactiva la cuenta 5 veces con la contraseña "Clave-de-Otra"
    Y el navegador "teléfono" desactiva la cuenta con la contraseña "Clave-de-Prueba"
    Entonces el servidor responde 429 con el error "too_many_attempts"
    Y la respuesta pide reintentar en 60 segundos

  Escenario: El owner tiene que transferir antes
    Cuando el navegador "portátil" desactiva la cuenta con la contraseña "Clave-de-Prueba"
    Entonces el servidor responde 409 con el error "owner_must_transfer"
    Y el navegador "portátil" sigue con su sesión

  Escenario: Sin sesión no se desactiva ninguna cuenta
    Cuando el navegador "nuevo" desactiva la cuenta con la contraseña "Clave-de-Prueba"
    Entonces el servidor responde 401 con el error "invalid_session"

  Escenario: Al iniciar sesión se sabe que está desactivada, solo con la contraseña correcta
    Dado que el navegador "teléfono" desactivó la cuenta
    Cuando "luis" inicia sesión en el navegador "nuevo" con la contraseña "Clave-de-Prueba"
    Entonces el servidor responde 403 con el error "account_deactivated"
    Y el navegador no recibe ninguna cookie de sesión
    Cuando "luis" inicia sesión en el navegador "nuevo" con la contraseña "Clave-de-Otra"
    Entonces el servidor responde 401 con el error "invalid_credentials"

  Escenario: Se reactiva y entra con una sesión nueva
    Dado que el navegador "teléfono" desactivó la cuenta
    Cuando "luis" reactiva su cuenta desde el navegador "nuevo" con la contraseña "Clave-de-Prueba"
    Entonces el servidor responde 201
    Y el navegador "nuevo" recibe la cookie de sesión con "HttpOnly", "Secure", "SameSite=Strict" y "Path=/"
    Y el cuerpo de la respuesta no contiene el token de la sesión
    Y el navegador "nuevo" sigue con su sesión
    Y la cookie que tenía el navegador "tableta" ya no sirve

  Escenario: Con una contraseña equivocada no se reactiva
    Dado que el navegador "teléfono" desactivó la cuenta
    Cuando "luis" reactiva su cuenta desde el navegador "nuevo" con la contraseña "Clave-de-Otra"
    Entonces el servidor responde 401 con el error "invalid_credentials"
    Y el navegador no recibe ninguna cookie de sesión
