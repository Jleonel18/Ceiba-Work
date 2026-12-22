# language: es
@E19-2
Característica: El identificador de cada petición
  Como quien opera el servidor
  quiero que cada petición lleve un identificador que aparezca en todos sus
  registros y en la respuesta de error,
  para seguir un fallo de principio a fin.

  El servidor genera un UUID v7 por petición y lo escribe con 32 caracteres
  hexadecimales en minúsculas, sin guiones, que es un "trace-id" válido de
  W3C Trace Context (D64). Va en la cabecera "X-Request-Id" de toda
  respuesta de la API, en el campo "trace_id" de todos los registros de la
  petición y en el cuerpo de todo error. El servidor nunca toma el
  identificador que trae la petición, ni en "X-Request-Id" ni en
  "traceparent": nadie de fuera puede inyectar uno.

  Todo error es "application/problem+json" (RFC 9457): "type" es
  "about:blank", "title" la frase estándar del estado, "status" el estado,
  y "code" y "request_id" son miembros de extensión. No hay "detail": la
  interfaz elige las palabras en cada idioma.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-16T15:00:00Z"
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya fundó la organización "Ceiba"

  # --- El identificador ---

  Escenario: Una respuesta correcta trae su identificador
    Dado que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" pregunta quién soy
    Entonces el servidor responde 200
    Y la respuesta trae un identificador de petición
    Y la línea de la petición dice el identificador de la respuesta

  Escenario: Cada petición tiene su propio identificador
    Cuando un navegador sin sesión pregunta quién soy dos veces
    Entonces las dos respuestas traen identificadores distintos

  Escenario: Un error trae el mismo identificador en la cabecera, el cuerpo y los registros
    Cuando un navegador sin sesión pregunta quién soy
    Entonces el servidor responde 401 con el error "invalid_session"
    Y la respuesta trae un identificador de petición
    Y el error dice el identificador de la respuesta
    Y la línea de la petición dice el identificador de la respuesta

  Escenario: Un fallo del sistema se sigue de la respuesta al registro por su identificador
    Dado que el almacenamiento del servidor falla
    Cuando "ana" intenta iniciar sesión con la contraseña "Clave-de-Prueba"
    Entonces el servidor responde 500 con el error "internal_error"
    Y el error dice el identificador de la respuesta
    Y un registro de nivel "error" trae el mensaje del fallo del almacenamiento
    Y todos los registros de la petición dicen el identificador de la respuesta

  Escenario: Un aviso de seguridad dice el identificador de su petición
    Cuando la dirección "203.0.113.7" intenta iniciar sesión como "ana" con la contraseña "Clave-de-Otra"
    Entonces el servidor responde 401 con el error "invalid_credentials"
    Y el aviso "login_failed" dice el identificador de la respuesta

  Esquema del escenario: Una petición rechazada antes de llegar a su ruta también trae su identificador
    Cuando <petición>
    Entonces el servidor responde <estado> con el error "<código>"
    Y el error dice el identificador de la respuesta
    Y la línea de la petición dice el identificador de la respuesta

    Ejemplos:
      | petición                                                                    | estado | código             |
      | un navegador envía "GET /api/v1/no-existe"                                  | 404    | not_found          |
      | un navegador envía "DELETE /api/v1/server"                                  | 405    | method_not_allowed |
      | un navegador envía a "POST /api/v1/sessions" un cuerpo de 100000 bytes      | 413    | payload_too_large  |
      | un navegador envía a "POST /api/v1/sessions" un cuerpo que no es JSON       | 400    | malformed_request  |

  Escenario: Una petición de otro sitio rechazada trae su identificador
    Dado que "ana" inició sesión desde el navegador "portátil"
    Cuando una página de "https://sitio-ajeno.example" usa el navegador "portátil" para cerrar su sesión
    Entonces el servidor responde 403 con el error "cross_site_request"
    Y el error dice el identificador de la respuesta

  Esquema del escenario: El servidor no toma el identificador que trae la petición
    Cuando un navegador envía "GET /api/v1/server" con la cabecera "<cabecera>" "<valor>"
    Entonces el servidor responde 200
    Y la respuesta trae un identificador de petición
    Y el identificador de la respuesta no es "<identificador>"
    Y ningún registro contiene "<identificador>"

    Ejemplos:
      | cabecera     | valor                                                   | identificador                    |
      | X-Request-Id | 0193b8a2f1c47e3a9d2b5c6e8f0a1b2c                        | 0193b8a2f1c47e3a9d2b5c6e8f0a1b2c |
      | traceparent  | 00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01 | 4bf92f3577b34da6a3ce929d0e0e4736 |

  # --- Con la interfaz en otro origen ---

  Escenario: La interfaz en otro origen puede leer el identificador
    Dado que el servidor permite el origen "https://app.ceiba.example"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando una página de "https://app.ceiba.example" usa el navegador "portátil" para preguntar quién soy
    Entonces la respuesta trae un identificador de petición
    Y la página puede leer la cabecera "x-request-id"

  Escenario: La consulta previa de otro origen también trae su identificador
    Dado que el servidor permite el origen "https://app.ceiba.example"
    Cuando una página de "https://app.ceiba.example" pregunta si puede enviar "POST" con JSON a "/sessions"
    Entonces la respuesta trae un identificador de petición

  # --- El formato RFC 9457 ---

  Escenario: Un error sigue el formato de RFC 9457
    Cuando un navegador sin sesión pregunta quién soy
    Entonces la respuesta es de tipo "application/problem+json"
    Y el error dice "type" "about:blank"
    Y el error dice "title" "Unauthorized"
    Y el error dice "status" 401
    Y el error dice "code" "invalid_session"
    Y el error no dice "detail"

  Escenario: Un error con límite sigue diciendo cuánto esperar en su cabecera
    Dado que "ana" falló 5 veces seguidas al iniciar sesión desde el navegador
    Cuando "ana" inicia sesión desde el navegador "portátil"
    Entonces el servidor responde 429 con el error "too_many_attempts"
    Y el error dice "title" "Too Many Requests"
    Y la respuesta pide reintentar en 60 segundos
