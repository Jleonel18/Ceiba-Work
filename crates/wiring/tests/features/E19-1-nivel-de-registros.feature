# language: es
@E19-1
Característica: El nivel de los registros
  Como quien opera el servidor
  quiero cambiar el nivel general y el de cada módulo sin recompilar
  para diagnosticar problemas.

  El servidor y el escritorio leen el nivel de la variable CEIBA_LOG al
  arrancar, con la misma sintaxis que RUST_LOG: un nivel general y, si hace
  falta, pares "módulo=nivel" separados por comas (D64). Los niveles son
  error, warn, info, debug y trace, y "off" los apaga. Sin nivel general,
  el resto sigue en info. Las directivas vacías y los espacios se ignoran.
  Cada registro ocupa una sola línea.

  Escenario: Sin la variable, el nivel es info
    Dado que CEIBA_LOG no está definida
    Cuando el servidor prepara sus registros
    Entonces se registra lo de nivel "info" de "ceiba_http"
    Y no se registra lo de nivel "debug" de "ceiba_http"

  Escenario: La variable vacía cuenta como no definida
    Dado que CEIBA_LOG vale ""
    Cuando el servidor prepara sus registros
    Entonces se registra lo de nivel "info" de "ceiba_http"
    Y no se registra lo de nivel "debug" de "ceiba_http"

  Escenario: El nivel general y el de un módulo
    Dado que CEIBA_LOG vale "warn,ceiba_http=debug"
    Cuando el servidor prepara sus registros
    Entonces se registra lo de nivel "debug" de "ceiba_http"
    Y no se registra lo de nivel "trace" de "ceiba_http"
    Y se registra lo de nivel "warn" de "ceiba_wiring"
    Y no se registra lo de nivel "info" de "ceiba_wiring"

  Escenario: Un submódulo sigue el nivel de su módulo
    Dado que CEIBA_LOG vale "error,ceiba_http=debug"
    Cuando el servidor prepara sus registros
    Entonces se registra lo de nivel "debug" de "ceiba_http::routes"

  Escenario: Solo con niveles de módulos, el resto sigue en info
    Dado que CEIBA_LOG vale "ceiba_http=debug"
    Cuando el servidor prepara sus registros
    Entonces se registra lo de nivel "debug" de "ceiba_http"
    Y se registra lo de nivel "error" de "ceiba_server"
    Y se registra lo de nivel "info" de "ceiba_wiring"
    Y no se registra lo de nivel "debug" de "ceiba_wiring"

  Escenario: Para ver un solo módulo, el nivel general es off
    Dado que CEIBA_LOG vale "off,ceiba_http=debug"
    Cuando el servidor prepara sus registros
    Entonces se registra lo de nivel "debug" de "ceiba_http"
    Y no se registra lo de nivel "error" de "ceiba_server"

  Escenario: Las directivas vacías y los espacios se ignoran
    Dado que CEIBA_LOG vale " warn, ceiba_http = debug ,"
    Cuando el servidor prepara sus registros
    Entonces se registra lo de nivel "debug" de "ceiba_http"
    Y no se registra lo de nivel "info" de "ceiba_wiring"

  Escenario: Un valor que no es Unicode impide arrancar
    Dado que CEIBA_LOG trae bytes que no son UTF-8
    Cuando el servidor prepara sus registros
    Entonces no arranca, con un error que nombra la variable "CEIBA_LOG"

  Esquema del escenario: Un valor inválido impide arrancar
    Dado que CEIBA_LOG vale "<valor>"
    Cuando el servidor prepara sus registros
    Entonces no arranca, con un error que nombra la variable "CEIBA_LOG"

    Ejemplos:
      | valor                 |
      | ruidoso               |
      | ceiba_http=muchísimo  |
      | info,=debug           |
      | ceiba_http=           |
      | ceiba-http=debug      |
      | 3                     |

  # Lo que llega de una petición va en un campo con Debug (D64); este
  # escenario prueba que el formato del subscriber lo escapa.
  Escenario: El subscriber escribe un campo con un salto de línea en una sola línea
    Dado que CEIBA_LOG no está definida
    Cuando el servidor registra un aviso con un campo de Debug que trae un salto de línea
    Entonces la salida tiene una sola línea
    Y esa línea dice el nivel "WARN"
