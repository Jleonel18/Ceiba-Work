# language: es
@E12-3
Característica: Sincronizar con GitHub cada pocos minutos
  Como sistema
  quiero preguntar a GitHub cada N minutos
  para que las tareas estén al día sin que nadie haga nada.

  Antecedentes:
    Dado que la organización usa el plugin de GitHub
    Y que "ana" es admin del proyecto "TIE"
    Y que en GitHub existe el repositorio "acme/Tienda", que abre el token "gh-bueno"
    Y que "ana" conectó "acme/tienda" con el token "gh-bueno"

  Escenario: Se pregunta al conectarlo y luego cada 5 minutos
    Cuando pasa el sistema
    Entonces GitHub recibió 1 consulta
    Cuando pasan 4 minutos
    Y pasa el sistema
    Entonces GitHub recibió 1 consulta
    Cuando pasan 1 minutos
    Y pasa el sistema
    Entonces GitHub recibió 2 consultas

  Escenario: Dos servidores a la vez no preguntan dos veces
    Cuando pasa el sistema en dos servidores a la vez
    Entonces GitHub recibió 1 consulta

  Escenario: Un admin puede pedirlo sin esperar
    Cuando pasa el sistema
    Y "ana" pide sincronizar "acme/Tienda"
    Entonces GitHub recibió 2 consultas

  @E11-3
  Escenario: Con GitHub apagado en el proyecto no se puede pedir
    Cuando pasa el sistema
    Y el proyecto apaga el plugin de GitHub
    Y "ana" intenta sincronizar "acme/Tienda"
    Entonces se rechaza porque el proyecto no usa el plugin
    Y GitHub recibió 1 consulta

  Esquema del escenario: Un problema se dice y no borra lo que ya se sabía
    Dado que en GitHub hay una rama "feature/TIE-12-pagar"
    Cuando se sincroniza
    Y <algo>
    Y se sincroniza
    Entonces "acme/Tienda" tiene el problema "<problema>"
    Y "ana" ve algo en la tarea 12

    Ejemplos:
      | algo                                   | problema             |
      | GitHub deja de contestar               | unreachable          |
      | en GitHub se revoca el token           | token_refused        |
      | en GitHub se borra el repositorio      | repository_not_found |
      | GitHub pide ir más despacio            | rate_limited         |
      | la instalación cambia su clave         | token_unreadable     |

  Escenario: Cuando se arregla, el problema desaparece
    Dado que GitHub no contesta
    Cuando se sincroniza
    Y GitHub vuelve a contestar
    Y se sincroniza
    Entonces "acme/Tienda" no tiene problemas

  Escenario: Desconectado a mitad de la consulta, no se guarda nada
    Dado que en GitHub hay una rama "feature/TIE-12-pagar"
    Y que "ana" lo desconecta mientras GitHub contesta
    Cuando pasa el sistema
    Entonces el proyecto no tiene repositorios conectados
    Y "ana" no ve algo en la tarea 12

  Escenario: Sin el plugin no se pregunta
    Dado que la organización deja de usar el plugin de GitHub
    Cuando pasa el sistema
    Entonces GitHub recibió 0 consultas

  Escenario: De un proyecto borrado no queda ni el token
    Dado que el proyecto se borra
    Cuando pasa el sistema
    Entonces GitHub recibió 0 consultas
    Y no queda guardado ningún repositorio
