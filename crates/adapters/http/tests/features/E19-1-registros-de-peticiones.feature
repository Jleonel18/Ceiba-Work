# language: es
@E19-1
Característica: Los registros de cada petición
  Como quien opera el servidor
  quiero que cada petición deje un registro estructurado, con su nivel,
  para diagnosticar problemas sin ver nunca un secreto.

  Los campos llevan los nombres de OpenTelemetry (D64):
  "http.request.method", "http.route", "http.response.status_code" y
  "http.server.request.duration", en segundos. La ruta se registra como
  plantilla, nunca con sus valores, y un método desconocido como "_OTHER".
  Toda respuesta de error lleva su código estable en "ceiba.error.code". Un
  4xx no es un fallo del servidor y se registra como "info", sin
  "error.type"; un 5xx es un fallo y se registra como "error", con su
  detalle y "error.type". Los eventos de seguridad que pide OWASP son
  avisos ("warn") con su "event.name", y solo ellos llevan la dirección del
  cliente ("client.address"). La cuenta se nombra por su id ("user.id").
  Nunca se registran cuerpos, cabeceras ni secretos.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-16T15:00:00Z"
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya fundó la organización "Ceiba"

  # --- La línea de cada petición ---

  Escenario: Cada petición deja una línea con su método, su ruta, su estado y su duración
    Dado que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" pregunta quién soy
    Entonces la línea de la petición es de nivel "info"
    Y la línea de la petición dice "http.request.method" "GET"
    Y la línea de la petición dice "http.route" "/api/v1/me"
    Y la línea de la petición dice "http.response.status_code" "200"
    Y la línea de la petición dice cuánto tardó

  Escenario: La ruta se registra como plantilla, sin el nombre de usuario
    Dado que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" genera un código para restablecer la contraseña de "luis"
    Entonces la línea de la petición dice "http.route" "/api/v1/organizations/{org}/members/{username}/password-reset"
    Y ningún registro contiene "luis"

  Escenario: Una petición que el cliente hizo mal no se registra como fallo
    Cuando un navegador sin sesión pregunta quién soy
    Entonces el servidor responde 401 con el error "invalid_session"
    Y la línea de la petición es de nivel "info"
    Y la línea de la petición dice "http.response.status_code" "401"
    Y la línea de la petición dice "ceiba.error.code" "invalid_session"
    Y la línea de la petición no dice "error.type"
    Y no se registra nada de nivel "error"

  Escenario: Una ruta que no existe se registra sin "http.route"
    Cuando un navegador envía "GET /api/v1/no-existe"
    Entonces el servidor responde 404 con el error "not_found"
    Y la línea de la petición dice "http.response.status_code" "404"
    Y la línea de la petición no dice "http.route"

  Escenario: Un método que la ruta no tiene se registra con la plantilla de la ruta
    Cuando un navegador envía "DELETE /api/v1/server"
    Entonces el servidor responde 405 con el error "method_not_allowed"
    Y la línea de la petición dice "http.route" "/api/v1/server"
    Y la línea de la petición dice "ceiba.error.code" "method_not_allowed"

  Escenario: Un método desconocido se registra como "_OTHER"
    Cuando un navegador envía "FOOBAR /api/v1/server"
    Entonces la línea de la petición dice "http.request.method" "_OTHER"
    Y la línea de la petición dice "http.request.method_original" "FOOBAR"

  Escenario: Un cuerpo demasiado grande deja su línea
    Cuando un navegador envía a "POST /api/v1/sessions" un cuerpo de 100000 bytes
    Entonces el servidor responde 413 con el error "payload_too_large"
    Y la línea de la petición es de nivel "info"
    Y la línea de la petición dice "ceiba.error.code" "payload_too_large"

  Escenario: Las peticiones corrientes no llevan la dirección del cliente
    Dado que "ana" inició sesión desde el navegador "portátil" con la dirección "203.0.113.7"
    Cuando el navegador "portátil" pregunta quién soy
    Entonces la línea de la petición es de nivel "info"
    Y ningún registro contiene "203.0.113.7"

  # --- Fallos del sistema ---

  Escenario: Un fallo del sistema se registra como error, con su detalle
    Dado que el almacenamiento del servidor falla
    Cuando "ana" intenta iniciar sesión con la contraseña "Clave-de-Prueba"
    Entonces el servidor responde 500 con el error "internal_error"
    Y la línea de la petición es de nivel "error"
    Y la línea de la petición dice "error.type" "internal_error"
    Y la línea de la petición dice "ceiba.error.code" "internal_error"
    Y un registro de nivel "error" trae el mensaje del fallo del almacenamiento

  Escenario: Con el nivel en warn, una petición correcta no deja línea y un fallo sí
    Dado que el nivel de los registros es "warn"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" pregunta quién soy
    Entonces no se registra ninguna línea de petición
    Dado que el almacenamiento del servidor falla
    Cuando "ana" intenta iniciar sesión con la contraseña "Clave-de-Prueba"
    Entonces la línea de la petición es de nivel "error"

  Escenario: Con el nivel en error, la línea de un fallo sigue diciendo la cuenta
    Dado que "ana" inició sesión desde el navegador "portátil"
    Y que el nivel de los registros es "error"
    Y que guardar las cuentas falla en el servidor
    Cuando el navegador "portátil" cambia la contraseña de "Clave-de-Prueba" a "Otra-Clave-2"
    Entonces el servidor responde 500 con el error "internal_error"
    Y la línea de la petición es de nivel "error"
    Y la línea de la petición dice la cuenta de "ana"

  # --- Eventos de seguridad ---

  Escenario: Un inicio de sesión fallido es un aviso con la cuenta y la dirección
    Cuando la dirección "203.0.113.7" intenta iniciar sesión como "ana" con la contraseña "Clave-de-Otra"
    Entonces el servidor responde 401 con el error "invalid_credentials"
    Y se registra el aviso "login_failed"
    Y el aviso "login_failed" dice "client.address" "203.0.113.7"
    Y el aviso "login_failed" dice la cuenta de "ana"
    Y la línea de la petición es de nivel "info"
    Y ningún registro contiene "ana"

  Escenario: Superar el límite de intentos es un aviso
    Dado que "ana" falló 5 veces seguidas al iniciar sesión desde el navegador
    Cuando "ana" inicia sesión desde el navegador "portátil"
    Entonces el servidor responde 429 con el error "too_many_attempts"
    Y se registra el aviso "too_many_attempts"

  Escenario: Superar el límite de una dirección es un aviso
    Dado que la dirección "203.0.113.7" intentó iniciar sesión 20 veces con nombres distintos
    Cuando la dirección "203.0.113.7" intenta iniciar sesión como "ana"
    Entonces el servidor responde 429 con el error "too_many_requests"
    Y se registra el aviso "too_many_requests"
    Y el aviso "too_many_requests" dice "client.address" "203.0.113.7"

  Escenario: Una acción sin permiso es un aviso
    Dado que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" inició sesión desde el navegador "teléfono"
    Cuando el navegador "teléfono" consulta el código del equipo
    Entonces el servidor responde 403 con el error "not_allowed"
    Y se registra el aviso "not_allowed"
    Y el aviso "not_allowed" dice la cuenta de "luis"

  Escenario: Una petición de otro sitio rechazada es un aviso
    Dado que "ana" inició sesión desde el navegador "portátil"
    Cuando una página de "https://sitio-ajeno.example" usa el navegador "portátil" para cerrar su sesión
    Entonces el servidor responde 403 con el error "cross_site_request"
    Y se registra el aviso "cross_site_request"

  # --- Secretos ---

  Escenario: Los registros nunca incluyen secretos
    Dado que el nivel de los registros es "trace"
    Cuando "luis" se registra desde el navegador con el código del equipo "K7QM-2XRD-9TFA"
    Y "luis" inicia sesión desde el navegador "teléfono"
    Y "ana" inicia sesión desde el navegador "portátil"
    Y el navegador "portátil" genera un código para restablecer la contraseña de "luis"
    Y un navegador sin sesión usa ese código para elegir la contraseña "Otra-Clave-2"
    Entonces ningún registro contiene una contraseña, un email, el código del equipo, un token de sesión ni el código de un solo uso

  # --- La búsqueda (E8-1) ---

  @E8-1
  Escenario: Lo que se busca no llega a los registros
    Dado que "ana" inició sesión desde el navegador "ana"
    Y que "ana" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que el nivel de los registros es "trace"
    Cuando "ana" busca en el proyecto "APP" la consulta «titulo ~ "zanahoriasecreta"»
    Y "ana" busca en el proyecto "APP" la consulta «sprint = "remolachasecreta"»
    Y "ana" busca en el proyecto "APP" la consulta «nabosecreto = 1»
    Entonces ningún registro contiene "zanahoriasecreta"
    Y ningún registro contiene "remolachasecreta"
    Y ningún registro contiene "nabosecreto"

  # --- El CSV (E8-5) ---

  @E8-5
  Escenario: Lo que trae un archivo importado no llega a los registros
    Dado que "ana" inició sesión desde el navegador "ana"
    Y que "ana" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que el nivel de los registros es "trace"
    Cuando "ana" mira en el proyecto "APP" el archivo
      """
      Summary,Description,Status,Assignee,Sprint,columnasecreta
      titulosecreto,descripcionsecreta,estadosecreto,personasecreta,sprintsecreto,celdasecreta
      """
    Entonces el servidor responde 200
    Cuando "ana" importa en el proyecto "APP" el archivo creando los estados que faltan
      """
      Summary,Description,Status,Assignee,Sprint,columnasecreta
      titulosecreto,descripcionsecreta,estadosecreto,personasecreta,sprintsecreto,celdasecreta
      """
    Entonces el servidor responde 200
    Cuando "ana" importa en el proyecto "APP" el archivo
      """
      otracolumnasecreta
      "sincerrarsecreta
      """
    Entonces el servidor responde 422 con el error "csv_unreadable"
    Y ningún registro contiene "titulosecreto"
    Y ningún registro contiene "descripcionsecreta"
    Y ningún registro contiene "estadosecreto"
    Y ningún registro contiene "personasecreta"
    Y ningún registro contiene "sprintsecreto"
    Y ningún registro contiene "columnasecreta"
    Y ningún registro contiene "celdasecreta"
    Y ningún registro contiene "sincerrarsecreta"
