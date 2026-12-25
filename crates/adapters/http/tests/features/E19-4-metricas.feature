# language: es
@E19-4
Característica: Las métricas HTTP del servidor
  Como quien opera el servidor
  quiero que Prometheus pueda leer las peticiones y su duración
  para observar el servicio y escalarlo sin revelar rutas ni datos a terceros (D65).

  Las métricas cuentan cada petición por método, plantilla de ruta y estado,
  y solo las lee quien presenta el token de operación.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el token de métricas es "metricas-de-prueba-0123456789abcdef"

  Escenario: Las métricas cuentan cada petición por método, ruta y estado
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "portátil"
    Cuando el navegador "portátil" pregunta quién soy
    Y el monitor pide las métricas con el token "metricas-de-prueba-0123456789abcdef"
    Entonces el servidor responde 200 con métricas de Prometheus
    Y las métricas cuentan 1 petición "GET" a "/api/v1/me" con estado 200
    Y las métricas tienen los cubos de tiempo de esa serie, de 0.005 a +Inf

  Escenario: Los errores se cuentan por su estado
    Cuando un navegador sin sesión pregunta quién soy
    Y el monitor pide las métricas con el token "metricas-de-prueba-0123456789abcdef"
    Entonces las métricas cuentan 1 petición "GET" a "/api/v1/me" con estado 401

  Escenario: Una ruta que no existe se cuenta sin su ruta real
    Cuando un navegador envía "GET /api/v1/no-existe-ana"
    Y el monitor pide las métricas con el token "metricas-de-prueba-0123456789abcdef"
    Entonces las métricas cuentan 1 petición "GET" sin ruta con estado 404
    Y las métricas no contienen "no-existe-ana"

  Escenario: Las métricas dicen cuántas peticiones se están atendiendo
    Cuando el monitor pide las métricas con el token "metricas-de-prueba-0123456789abcdef"
    Entonces las métricas dicen que hay 1 petición en curso

  Escenario: Sin token no hay métricas
    Cuando el monitor pide las métricas sin token
    Entonces el servidor responde 401 con el error "invalid_metrics_token"
    Y la respuesta pide autenticación "Bearer"
    Y se registra el evento de seguridad "metrics_token_refused" con la dirección del cliente

  Esquema del escenario: Un token incorrecto no da métricas
    Cuando el monitor pide las métricas con la cabecera Authorization "<cabecera>"
    Entonces el servidor responde 401 con el error "invalid_metrics_token"

    Ejemplos:
      | cabecera                                       |
      | Bearer otro-token-que-no-es-0123456789abcdefgh |
      | Bearer metricas-de-prueba-0123456789abcde      |
      | Basic bWV0cmljYXM6c2VjcmV0bw==                 |
      | metricas-de-prueba-0123456789abcdef            |

  Escenario: El esquema Bearer no distingue mayúsculas
    Cuando el monitor pide las métricas con la cabecera Authorization "bearer metricas-de-prueba-0123456789abcdef"
    Entonces el servidor responde 200 con métricas de Prometheus

  Escenario: Las métricas no se guardan en caché y su lectura se registra como debug
    Dado que el nivel de los registros es "debug"
    Cuando el monitor pide las métricas con el token "metricas-de-prueba-0123456789abcdef"
    Entonces la respuesta no se puede guardar en caché
    Y la línea de la petición es de nivel "debug"

  Escenario: Pedir las métricas muchas veces no gasta el presupuesto de la dirección
    Cuando el monitor pide 30 veces las métricas con el token "metricas-de-prueba-0123456789abcdef"
    Entonces todas las respuestas son 200

  Escenario: Sin token configurado, la ruta no existe
    Dado un servidor sin token de métricas
    Cuando el monitor pide las métricas con el token "metricas-de-prueba-0123456789abcdef"
    Entonces el servidor responde 404 con el error "not_found"

  Escenario: En modo local no hay métricas
    Dado una API en modo local recién instalada
    Y que el token de métricas es "metricas-de-prueba-0123456789abcdef"
    Cuando el monitor pide las métricas con el token "metricas-de-prueba-0123456789abcdef"
    Entonces el servidor responde 404 con el error "not_found"

  @E8-1
  Escenario: Lo que se busca no llega a las métricas
    Dado que "ana" ya fundó la organización "Ceiba"
    Y que "ana" inició sesión desde el navegador "ana"
    Y que "ana" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Cuando "ana" busca en el proyecto "APP" la consulta «titulo ~ "zanahoriasecreta"»
    Y el monitor pide las métricas con el token "metricas-de-prueba-0123456789abcdef"
    Entonces el servidor responde 200 con métricas de Prometheus
    Y las métricas no contienen "zanahoriasecreta"
