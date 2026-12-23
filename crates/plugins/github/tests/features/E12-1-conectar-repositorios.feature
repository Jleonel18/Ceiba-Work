# language: es
@E12-1
Característica: Conectar un proyecto con sus repositorios de GitHub
  Como admin del proyecto
  quiero conectar y desconectar repositorios
  para ver su trabajo en las tareas.

  Antecedentes:
    Dado que la organización usa el plugin de GitHub
    Y que "ana" es admin del proyecto "TIE"
    Y que "luis" es miembro del proyecto "TIE"
    Y que en GitHub existe el repositorio "acme/Tienda", que abre el token "gh-bueno"

  Escenario: Conectar un repositorio por su nombre
    Cuando "ana" conecta "acme/tienda" con el token "gh-bueno"
    Entonces el proyecto tiene conectado "acme/Tienda"
    Y queda anotado que "ana" lo conectó
    Y el token se guarda cifrado

  Esquema del escenario: También sirve la dirección que se copia del navegador
    Cuando "ana" conecta "<dirección>" con el token "gh-bueno"
    Entonces el proyecto tiene conectado "acme/Tienda"

    Ejemplos:
      | dirección                           |
      | https://github.com/acme/tienda      |
      | https://github.com/acme/tienda.git  |
      | https://github.com/acme/tienda/     |
      | github.com/acme/tienda              |

  Esquema del escenario: Un nombre que no es de un repositorio
    Cuando "ana" conecta "<nombre>" con el token "gh-bueno"
    Entonces se rechaza porque el nombre no es de un repositorio
    Y no se preguntó nada a GitHub

    Ejemplos:
      | nombre                                |
      | tienda                                |
      | acme/                                 |
      | acme/tienda/pulls                     |
      | acme/ti enda                          |
      | acme/..                               |
      | https://github.com/acme/tienda?tab=1  |

  Esquema del escenario: Un token que no puede serlo
    Cuando "ana" conecta "acme/tienda" con el token "<token>"
    Entonces se rechaza porque el token no es válido
    Y no se preguntó nada a GitHub

    Ejemplos:
      | token       |
      |             |
      | con espacio |

  Escenario: GitHub no acepta el token
    Cuando "ana" conecta "acme/tienda" con el token "gh-malo"
    Entonces se rechaza porque GitHub no acepta el token
    Y el proyecto no tiene repositorios conectados

  Escenario: El token no abre ese repositorio
    Cuando "ana" conecta "acme/secreto" con el token "gh-bueno"
    Entonces se rechaza porque ese repositorio no se encuentra

  Escenario: GitHub no contesta
    Dado que GitHub no contesta
    Cuando "ana" conecta "acme/tienda" con el token "gh-bueno"
    Entonces se rechaza porque GitHub no contesta
    Y el proyecto no tiene repositorios conectados

  Escenario: Conectarlo de nuevo cambia su token
    Dado que en GitHub el token "gh-nuevo" también abre "acme/Tienda"
    Y que "ana" conectó "acme/tienda" con el token "gh-bueno"
    Cuando "ana" conecta "ACME/tienda" con el token "gh-nuevo"
    Entonces el proyecto tiene conectado "acme/Tienda"
    Y se usa el token "gh-nuevo"

  Escenario: Hay un máximo de repositorios por proyecto
    Dado que el proyecto ya tiene 10 repositorios conectados
    Cuando "ana" conecta "acme/tienda" con el token "gh-bueno"
    Entonces se rechaza porque el proyecto ya tiene demasiados

  Escenario: Sin una clave para cifrar no se guarda ningún token
    Dado que la instalación no tiene clave para cifrar
    Cuando "ana" conecta "acme/tienda" con el token "gh-bueno"
    Entonces se rechaza porque no hay dónde guardar el token
    Y no se preguntó nada a GitHub

  Escenario: Desconectar un repositorio
    Dado que "ana" conectó "acme/tienda" con el token "gh-bueno"
    Cuando "ana" desconecta "acme/Tienda"
    Entonces el proyecto no tiene repositorios conectados
    Y queda anotado que "ana" lo desconectó

  Escenario: Solo un admin del proyecto lo hace
    Dado que "ana" conectó "acme/tienda" con el token "gh-bueno"
    Cuando "luis" conecta "acme/tienda" con el token "gh-bueno"
    Entonces se rechaza porque no tiene permiso
    Cuando "luis" desconecta "acme/Tienda"
    Entonces se rechaza porque no tiene permiso
    Cuando "luis" mira los repositorios del proyecto
    Entonces se rechaza porque no tiene permiso

  Escenario: Quien no es del proyecto no sabe que existe
    Cuando "eva" conecta "acme/tienda" con el token "gh-bueno"
    Entonces se rechaza porque el proyecto no existe

  Escenario: Sin el plugin no se conecta nada
    Dado que la organización deja de usar el plugin de GitHub
    Cuando "ana" conecta "acme/tienda" con el token "gh-bueno"
    Entonces se rechaza porque la organización no usa el plugin
    Y no se preguntó nada a GitHub

  @E11-3
  Escenario: Un proyecto que lo tiene apagado conserva sus repositorios sin usarlos
    Dado que en GitHub hay una rama "feature/TIE-12-pagar"
    Y que "ana" conectó "acme/tienda" con el token "gh-bueno"
    Cuando se sincroniza
    Y el proyecto apaga el plugin de GitHub
    Entonces "ana" ve que sigue conectado "acme/Tienda" con GitHub apagado
    Y "luis" no ve nada de GitHub en la tarea 12
    Cuando "ana" conecta "acme/tienda" con el token "gh-bueno"
    Entonces se rechaza porque la organización no usa el plugin
    Cuando se sincroniza
    Entonces GitHub recibió 1 consulta
    Cuando el proyecto vuelve a encender el plugin de GitHub
    Entonces "luis" ve algo en la tarea 12

  @E11-3
  Escenario: Con GitHub apagado un admin ve lo que sigue conectado y lo desconecta
    Dado que "ana" conectó "acme/tienda" con el token "gh-bueno"
    Cuando el proyecto apaga el plugin de GitHub
    Entonces "ana" ve que sigue conectado "acme/Tienda" con GitHub apagado
    Cuando "ana" desconecta "acme/Tienda"
    Entonces no queda guardado ningún repositorio
