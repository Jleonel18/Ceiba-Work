# language: es
@E19-4
Característica: La salud de la API
  Como quien opera el servidor
  quiero saber si el proceso está vivo y si puede atender peticiones
  para que mi orquestador y mi balanceador actúen a tiempo.

  "/health/live" solo dice que el proceso responde y nunca pregunta a la
  base de datos; "/health/ready" le pregunta, con 2 s como máximo (D65).
  Ninguna sonda pide sesión ni gasta el presupuesto de la dirección, y
  ninguna dice nada más que "pass". Las que responden bien se registran
  como "debug", para no enterrar lo demás.

  Antecedentes:
    Dado un servidor recién instalado

  Escenario: El proceso dice que está vivo sin preguntar a la base de datos
    Dado que la base de datos no responde
    Cuando un navegador envía "GET /api/v1/health/live"
    Entonces el servidor responde 200 con la salud "pass"
    Y la respuesta es de tipo "application/health+json"
    Y la respuesta no se puede guardar en caché

  Escenario: Está listo cuando la base de datos responde
    Cuando un navegador envía "GET /api/v1/health/ready"
    Entonces el servidor responde 200 con la salud "pass"
    Y la respuesta es de tipo "application/health+json"
    Y la respuesta no se puede guardar en caché

  Escenario: No está listo cuando la base de datos no responde
    Dado que la base de datos no responde
    Cuando un navegador envía "GET /api/v1/health/ready"
    Entonces el servidor responde 503 con el error "storage_unavailable"
    Y la respuesta no se puede guardar en caché
    Y la línea de la petición es de nivel "error"
    Y la línea de la petición dice "error.type" "storage_unavailable"
    Y la línea de la petición tiene el detalle "connection refused (scenario)" y la respuesta no

  Escenario: La respuesta de salud no dice nada más
    Cuando un navegador envía "GET /api/v1/health/ready"
    Entonces el cuerpo de la respuesta es exactamente {"status":"pass"}

  Escenario: Las sondas que responden bien se registran como debug
    Dado que el nivel de los registros es "debug"
    Cuando un navegador envía "GET /api/v1/health/live"
    Entonces la línea de la petición es de nivel "debug"
    Y la línea de la petición dice "http.route" "/api/v1/health/live"
    Y la respuesta trae un identificador de petición

  Escenario: Las sondas no necesitan sesión ni gastan el presupuesto de la dirección
    Cuando un navegador sin sesión envía 30 veces "GET /api/v1/health/ready"
    Entonces todas las respuestas son 200

  Escenario: El modo local también tiene salud
    Dado una API en modo local recién instalada
    Cuando un navegador envía "GET /api/v1/health/ready"
    Entonces el servidor responde 200 con la salud "pass"