# language: es
@E13-3
Característica: Usar las cuentas desde el navegador
  Como usuario
  quiero usar el sistema desde el navegador, conectado al servidor,
  para entrar en mi organización sin instalar nada.

  El navegador habla con el servidor por una API HTTP con JSON bajo "/api/v1".
  La sesión viaja en una cookie que el código de la página no puede leer.
  Los errores llevan un código estable, sin texto traducido: la interfaz
  elige las palabras en el idioma de cada persona (E13-5).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-16T15:00:00Z"
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"

  # --- Fundar y registrarse (E1-1, E1-2) ---

  @E1-1
  Escenario: La primera persona funda su organización desde el navegador
    Cuando "ana" funda la organización "Ceiba" desde el navegador
    Entonces el servidor responde 201
    Y la respuesta trae el identificador de la cuenta y el de la organización
    Y la respuesta no contiene la contraseña de "ana"

  @E1-1
  Escenario: Una vez fundada la organización, nadie más puede fundar otra
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando "luis" funda la organización "Otra" desde el navegador
    Entonces el servidor responde 403 con el error "registration_closed"

  @E1-1 @E3-3
  Escenario: Si dos personas fundan a la vez, solo una queda como owner
    Cuando "ana" y "luis" fundan a la vez una organización desde dos navegadores
    Entonces una de las dos respuestas es 201
    Y la otra respuesta es 403 con el error "registration_closed"

  @E1-1
  Esquema del escenario: Un dato que no cumple las reglas se rechaza con su código
    Cuando alguien funda una organización con el nombre de usuario "<usuario>", el correo "<correo>", la contraseña "<contraseña>" y el nombre "<organización>"
    Entonces el servidor responde 422 con el error "<error>"

    Ejemplos:
      | usuario | correo          | contraseña      | organización | error                      |
      | an      | ana@ejemplo.com | Clave-de-Prueba | Ceiba        | username_too_short         |
      | ana     | sin-arroba      | Clave-de-Prueba | Ceiba        | email_malformed            |
      | ana     | ana@ejemplo.com | corta           | Ceiba        | password_too_short         |
      | ana     | ana@ejemplo.com | clave-de-prueba | Ceiba        | password_missing_uppercase |
      | ana     | ana@ejemplo.com | Clave-de-Prueba |              | organization_name_missing  |

  @E1-2
  Escenario: Una persona del equipo se registra con el código del equipo
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando "luis" se registra desde el navegador con el código del equipo "K7QM-2XRD-9TFA"
    Entonces el servidor responde 201
    Y la respuesta trae el identificador de la cuenta

  @E1-2
  Escenario: Un código del equipo que no existe no dice nada más
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando "luis" se registra desde el navegador con el código del equipo "AAAA-BBBB-CCCC"
    Entonces el servidor responde 422 con el error "invalid_team_code"

  @E1-2
  Escenario: Un nombre de usuario que ya existe se rechaza como conflicto
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando "ana" se registra desde el navegador con el código del equipo "K7QM-2XRD-9TFA"
    Entonces el servidor responde 409 con el error "username_taken"

  # --- Si el servidor ya tiene organización (E1-1, D36) ---

  @E1-1
  Escenario: Sin sesión se sabe que el servidor todavía no tiene organización
    Cuando alguien pregunta desde el navegador si el servidor ya tiene organización
    Entonces el servidor responde 200
    Y la respuesta dice que el servidor no está fundado

  @E1-1
  Escenario: Después de fundar, el servidor dice que ya tiene organización
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando alguien pregunta desde el navegador si el servidor ya tiene organización
    Entonces el servidor responde 200
    Y la respuesta dice que el servidor está fundado

  @E1-1 @E1-11
  Escenario: Preguntarlo no gasta los intentos de la dirección de origen
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando alguien pregunta 50 veces desde la misma dirección si el servidor ya tiene organización
    Entonces todas las respuestas son 200

  # --- Sesiones (E1-3) ---

  @E1-3
  Escenario: Iniciar sesión deja la sesión en una cookie que la página no puede leer
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando "ana" inicia sesión desde el navegador "portátil"
    Entonces el servidor responde 201
    Y el navegador "portátil" recibe la cookie de sesión con "HttpOnly", "Secure", "SameSite=Strict" y "Path=/"
    Y la cookie de sesión vence el "2026-12-16T15:00:00Z"
    Y el cuerpo de la respuesta no contiene el token de la sesión
    Y la respuesta no se puede guardar en caché

  @E1-3
  Esquema del escenario: Con el usuario o la contraseña incorrectos no hay sesión ni pistas
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando "<usuario>" intenta iniciar sesión con la contraseña "<contraseña>"
    Entonces el servidor responde 401 con el error "invalid_credentials"
    Y el navegador no recibe ninguna cookie de sesión

    Ejemplos:
      | usuario | contraseña      |
      | ana     | Clave-de-Otra   |
      | luis    | Clave-de-Prueba |

  @E1-3
  Escenario: Con la sesión iniciada, el navegador sabe quién soy y a qué organización pertenezco
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" pregunta quién soy
    Entonces el servidor responde 200
    Y la respuesta dice que soy "ana"
    Y la respuesta trae estas organizaciones:
      | nombre | rol   | estado |
      | Ceiba  | owner | activa |
    Y la respuesta no se puede guardar en caché

  @E1-3
  Escenario: Sin sesión, las consultas se rechazan
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando un navegador sin sesión pregunta quién soy
    Entonces el servidor responde 401 con el error "invalid_session"

  @E1-3
  Escenario: Una cookie de sesión inventada no sirve y el navegador la borra
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando un navegador con la cookie de sesión "token-inventado" pregunta quién soy
    Entonces el servidor responde 401 con el error "invalid_session"
    Y el navegador recibe la orden de borrar la cookie de sesión

  @E1-3
  Escenario: A los 30 días la sesión vence
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando pasan 30 días
    Y el navegador "portátil" pregunta quién soy
    Entonces el servidor responde 401 con el error "invalid_session"

  @E1-3
  Escenario: Ver mis sesiones en cada dispositivo, con la actual marcada
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que "ana" inició sesión desde el navegador "teléfono"
    Cuando el navegador "teléfono" consulta sus sesiones
    Entonces el servidor responde 200
    Y la respuesta trae estas sesiones:
      | dispositivo | estado | actual |
      | portátil    | activa | no     |
      | teléfono    | activa | sí     |
    Y la respuesta no contiene ningún token de sesión
    Y la respuesta no se puede guardar en caché

  @E1-3
  Escenario: Cerrar la sesión actual la revoca y borra la cookie
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" cierra su sesión
    Entonces el servidor responde 204
    Y el navegador recibe la orden de borrar la cookie de sesión
    Y la cookie que tenía el navegador "portátil" ya no sirve

  @E1-3
  Escenario: Cerrar desde un dispositivo la sesión de otro
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que "ana" inició sesión desde el navegador "teléfono"
    Cuando el navegador "teléfono" cierra la sesión del "portátil"
    Entonces el servidor responde 204
    Y la cookie que tenía el navegador "portátil" ya no sirve
    Y el navegador "teléfono" sigue con su sesión

  @E1-3
  Escenario: Nadie puede cerrar la sesión de otra persona, ni saber si existe
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que "luis" inició sesión desde el navegador "teléfono"
    Cuando el navegador "teléfono" cierra la sesión del "portátil"
    Entonces el servidor responde 404 con el error "session_not_found"
    Y el navegador "portátil" sigue con su sesión

  @E1-3
  Escenario: Cerrar dos veces a la vez la misma sesión no falla
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" cierra su sesión dos veces a la vez
    Entonces las dos respuestas son 204
    Y la cookie que tenía el navegador "portátil" ya no sirve

  # --- Cambiar la contraseña (E1-4) ---

  @E1-4
  Escenario: Cambiar la contraseña conserva esta sesión y cierra las demás
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que "ana" inició sesión desde el navegador "teléfono"
    Cuando el navegador "portátil" cambia la contraseña de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Entonces el servidor responde 204
    Y el navegador "portátil" sigue con su sesión
    Y la cookie que tenía el navegador "teléfono" ya no sirve

  @E1-4
  Escenario: Con la contraseña actual equivocada no se cambia nada
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" cambia la contraseña de "Clave-Equivocada" a "Otra-Clave-Nueva"
    Entonces el servidor responde 422 con el error "wrong_current_password"

  @E1-4 @E1-11
  Escenario: Tras cinco contraseñas actuales equivocadas hay que esperar
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que el navegador "portátil" falló 5 veces la contraseña actual al cambiar la contraseña
    Cuando el navegador "portátil" cambia la contraseña de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Entonces el servidor responde 429 con el error "too_many_attempts"
    Y la respuesta pide reintentar en 60 segundos

  # --- Miembros y código del equipo (E1-5, E1-2, E1-8) ---

  @E1-5
  Escenario: Un miembro ve quién pertenece a la organización, sin el correo de los demás
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" inició sesión desde el navegador "teléfono"
    Cuando el navegador "teléfono" consulta los miembros de la organización
    Entonces el servidor responde 200
    Y la respuesta trae estos miembros:
      | nombre | rol     | estado | correo           |
      | ana    | owner   | activa |                  |
      | luis   | miembro | activa | luis@ejemplo.com |
    Y la respuesta no se puede guardar en caché

  @E1-8 @E1-2
  Escenario: El owner ve el código del equipo y puede regenerarlo
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que el próximo código del equipo generado es "M3PX-8WQN-4HLC"
    Cuando el navegador "portátil" consulta el código del equipo
    Entonces el servidor responde 200
    Y la respuesta trae el código del equipo "K7QM-2XRD-9TFA"
    Y la respuesta no se puede guardar en caché
    Cuando el navegador "portátil" regenera el código del equipo
    Entonces el servidor responde 200
    Y la respuesta trae el código del equipo "M3PX-8WQN-4HLC"

  @E1-8 @E3-3
  Escenario: Un miembro no ve ni regenera el código del equipo
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" inició sesión desde el navegador "teléfono"
    Cuando el navegador "teléfono" consulta el código del equipo
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando el navegador "teléfono" regenera el código del equipo
    Entonces el servidor responde 403 con el error "not_allowed"

  @E1-5
  Escenario: Una organización que no existe responde igual que una ajena
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" consulta los miembros de una organización que no existe
    Entonces el servidor responde 403 con el error "not_allowed"

  # --- Restablecer la contraseña (E1-6) ---

  @E1-6
  Escenario: El owner genera un código de un solo uso y el miembro elige su contraseña nueva
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" genera un código para restablecer la contraseña de "luis"
    Entonces el servidor responde 201
    Y la respuesta trae el código de un solo uso y cuándo vence
    Y la respuesta no se puede guardar en caché
    Cuando un navegador sin sesión usa ese código para elegir la contraseña "Otra-Clave-Nueva"
    Entonces el servidor responde 204
    Y "luis" puede iniciar sesión con la contraseña "Otra-Clave-Nueva"

  @E1-6
  Escenario: Un código que no existe o ya se usó no sirve
    Dado que "ana" ya fundó la organización "Ceiba"
    Cuando un navegador sin sesión usa el código "codigo-inventado" para elegir la contraseña "Otra-Clave-Nueva"
    Entonces el servidor responde 422 con el error "invalid_reset_code"

  # --- Expulsar y readmitir (E1-7) ---

  @E1-7
  Escenario: El owner expulsa a un miembro y después lo readmite
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que "luis" inició sesión desde el navegador "teléfono"
    Cuando el navegador "portátil" expulsa a "luis"
    Entonces el servidor responde 204
    Cuando el navegador "teléfono" consulta los miembros de la organización
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando el navegador "portátil" readmite a "luis"
    Entonces el servidor responde 204
    Cuando el navegador "teléfono" consulta los miembros de la organización
    Entonces el servidor responde 200

  @E1-7 @E3-3
  Escenario: Al owner no se le puede expulsar
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Y que "marta" inició sesión desde el navegador "teléfono"
    Cuando el navegador "teléfono" expulsa a "ana"
    Entonces el servidor responde 422 con el error "target_is_owner"

  @E1-7
  Escenario: Expulsar a alguien que no existe en la organización
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" expulsa a "nadie"
    Entonces el servidor responde 404 con el error "account_not_found"

  @E1-7
  Escenario: Si dos admins expulsan a la vez al mismo miembro, uno gana y el otro recibe un conflicto
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que "marta" inició sesión desde el navegador "teléfono"
    Cuando los navegadores "portátil" y "teléfono" expulsan a la vez a "luis"
    Entonces una de las dos respuestas es 204
    Y la otra respuesta es 409 con el error "changed_meanwhile" o "already_expelled"

  # --- Lo que el adaptador HTTP añade ---

  Escenario: Un cuerpo que no es el JSON esperado se rechaza sin llegar al dominio
    Cuando un navegador envía a "POST /api/v1/sessions" un cuerpo que no es JSON
    Entonces el servidor responde 400 con el error "malformed_request"

  Escenario: Una ruta que no existe responde con el mismo formato de error
    Cuando un navegador envía "GET /api/v1/no-existe"
    Entonces el servidor responde 404 con el error "not_found"

  Escenario: Una página de otro sitio no puede cambiar nada con mi sesión
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando una página de "https://sitio-ajeno.example" usa el navegador "portátil" para cerrar su sesión
    Entonces el servidor responde 403 con el error "cross_site_request"
    Y el navegador "portátil" sigue con su sesión

  Escenario: Una interfaz de un origen permitido puede leer las respuestas con la sesión
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que el servidor permite el origen "http://localhost:3000"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando una página de "http://localhost:3000" usa el navegador "portátil" para preguntar quién soy
    Entonces el servidor responde 200
    Y la respuesta deja leerla a "http://localhost:3000" con credenciales
    Y la página puede leer la cabecera "Retry-After", que dice cuánto esperar cuando hay un límite

  Escenario: Antes de cambiar algo, el navegador pregunta y el origen permitido recibe permiso
    Dado que el servidor permite el origen "http://localhost:3000"
    Cuando una página de "http://localhost:3000" pregunta si puede enviar "PUT" con JSON a "/account/password"
    Entonces el servidor responde 204
    Y la respuesta deja leerla a "http://localhost:3000" con credenciales
    Y la respuesta permite el método "PUT" y la cabecera "content-type"

  Escenario: Un origen que no está permitido no recibe permiso para leer
    Dado que el servidor permite el origen "http://localhost:3000"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando una página de "https://sitio-ajeno.example" usa el navegador "portátil" para preguntar quién soy
    Entonces la respuesta no deja leerla a ningún otro origen
    Cuando una página de "https://sitio-ajeno.example" pregunta si puede enviar "PUT" con JSON a "/account/password"
    Entonces la respuesta no deja leerla a ningún otro origen

  Escenario: Las respuestas de error nunca traen detalles internos
    Dado que el almacenamiento del servidor falla
    Cuando "ana" intenta iniciar sesión con la contraseña "Clave-de-Prueba"
    Entonces el servidor responde 500 con el error "internal_error"
    Y la respuesta no contiene el mensaje del fallo del almacenamiento
