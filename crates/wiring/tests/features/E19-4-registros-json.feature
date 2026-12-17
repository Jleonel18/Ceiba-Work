# language: es
@E19-4
Característica: El formato de los registros
  Como quien opera el servidor
  quiero elegir entre texto y JSON al arrancar
  para que los registros se puedan recoger en ambos formatos (D65).

  Escenario: Sin la variable, el formato es texto
    Dado que CEIBA_LOG_FORMAT no está definida
    Cuando el servidor prepara el formato de sus registros
    Entonces el formato es "texto"

  Escenario: La variable vacía cuenta como no definida
    Dado que CEIBA_LOG_FORMAT vale ""
    Cuando el servidor prepara el formato de sus registros
    Entonces el formato es "texto"

  Esquema del escenario: Los formatos válidos, sin importar mayúsculas ni espacios
    Dado que CEIBA_LOG_FORMAT vale "<valor>"
    Cuando el servidor prepara el formato de sus registros
    Entonces el formato es "<formato>"

    Ejemplos:
      | valor  | formato |
      | text   | texto   |
      | TEXT   | texto   |
      | json   | json    |
      | Json   | json    |

  Escenario: Los espacios alrededor del formato se ignoran
    Dado que CEIBA_LOG_FORMAT vale " JSON "
    Cuando el servidor prepara el formato de sus registros
    Entonces el formato es "json"

  Esquema del escenario: Un formato inválido impide arrancar
    Dado que CEIBA_LOG_FORMAT vale "<valor>"
    Cuando el servidor prepara el formato de sus registros
    Entonces no arranca, con un error que nombra la variable "CEIBA_LOG_FORMAT"

    Ejemplos:
      | valor     |
      | xml       |
      | jsonl     |
      | text,json |

  Escenario: Un valor que no es Unicode impide arrancar
    Dado que CEIBA_LOG_FORMAT trae bytes que no son UTF-8
    Cuando el servidor prepara el formato de sus registros
    Entonces no arranca, con un error que nombra la variable "CEIBA_LOG_FORMAT"

  Escenario: En JSON, cada registro es un objeto en una sola línea
    Dado que CEIBA_LOG_FORMAT vale "json"
    Cuando el servidor registra un aviso con un campo de Debug que trae un salto de línea
    Entonces la salida tiene una sola línea
    Y esa línea es un objeto JSON con "level" igual a "WARN"
    Y ese objeto tiene "timestamp", "target" y "message"
    Y el campo del aviso conserva el salto de línea dentro del texto JSON

  Escenario: En JSON, el identificador de la petición va en el span
    Dado que CEIBA_LOG_FORMAT vale "json"
    Cuando el servidor registra algo dentro del span de una petición con el identificador "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"
    Entonces esa línea es un objeto JSON cuyo "span" tiene "trace_id" igual a "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"

  Escenario: El formato JSON respeta el mismo filtro de nivel
    Dado que CEIBA_LOG_FORMAT vale "json"
    Y que CEIBA_LOG vale "warn"
    Cuando el servidor registra un info y un aviso
    Entonces la salida tiene una sola línea
    Y esa línea es un objeto JSON con "level" igual a "WARN"