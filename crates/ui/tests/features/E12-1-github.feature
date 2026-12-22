# language: es
@E12-1 @E12-2 @E12-3
Característica: GitHub en el proyecto y en la tarea
  Como miembro del proyecto
  quiero conectar sus repositorios y ver en cada tarea lo que GitHub tiene de ella
  para no ir de una página a otra.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | lucia.m | owner   |
      | pedro.r | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
      | pedro.r | miembro              |
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | Hecho     | hecho     |
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título                 | estado    | padre |
      | PC-1  | tarea | Publicar la aplicación | Por hacer |       |
    Y que en el GitHub de prueba existe "acme/tienda" y lo abre el token "gh-bueno"

  Escenario: Sin el plugin no hay pestaña ni sección
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces no ve la pestaña «GitHub»
    Cuando abre la tarea "PC-1"
    Entonces la tarea no habla de GitHub
    Cuando abre la dirección de GitHub del proyecto "PC"
    Entonces ve el tablero en lugar de GitHub

  Escenario: Conectar un repositorio lo sincroniza enseguida
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «GitHub»
    Entonces no ve ningún repositorio conectado
    Cuando escribe el repositorio "acme/tienda" y el token "gh-bueno"
    Y pulsa «Conectar»
    Entonces ve el repositorio "acme/tienda" al día
    Y el formulario de GitHub queda vacío
    Cuando pulsa la pestaña «Tablero»
    Y abre la tarea "PC-1"
    Entonces la tarea muestra de GitHub "PR 7 merged"

  Escenario: Un miembro ve GitHub en la tarea pero no la pestaña
    Dado que la organización usa el plugin "github"
    Y que el proyecto "PC" está conectado con "acme/tienda"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces no ve la pestaña «GitHub»
    Y no se piden los repositorios
    Cuando abre la tarea "PC-1"
    Entonces la tarea muestra de GitHub "PR 7 merged"

  Escenario: Falta algo en el formulario
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección de GitHub del proyecto "PC"
    Y pulsa «Conectar»
    Entonces ve en el repositorio el error "missing"
    Y ve en el token el error "missing"
    Y no se conecta nada

  Esquema del escenario: GitHub no deja conectarlo
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección de GitHub del proyecto "PC"
    Y escribe el repositorio "<repositorio>" y el token "<token>"
    Y pulsa «Conectar»
    Entonces ve en el <campo> el error "<error>"
    Y el token escrito sigue siendo "<token>"

    Ejemplos:
      | repositorio  | token    | campo       | error     |
      | tienda       | gh-bueno | repositorio | invalid   |
      | acme/secreto | gh-bueno | repositorio | not_found |
      | acme/tienda  | gh-malo  | token       | refused   |

  Escenario: Si GitHub no contesta se dice y se puede volver a intentar
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección de GitHub del proyecto "PC"
    Y escribe el repositorio "acme/tienda" y el token "gh-bueno"
    Y el servidor contesta "github_unreachable" al conectar
    Y pulsa «Conectar»
    Entonces ve el aviso de que GitHub no contesta
    Cuando pulsa «Conectar»
    Entonces ve el repositorio "acme/tienda" al día

  Escenario: Un problema al sincronizar se ve en el repositorio
    Dado que la organización usa el plugin "github"
    Y que el proyecto "PC" está conectado con "acme/tienda"
    Y que GitHub ya no acepta su token
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección de GitHub del proyecto "PC"
    Y sincroniza el repositorio "acme/tienda"
    Entonces ve en el repositorio "acme/tienda" el problema "token_refused"

  Escenario: Desconectar pide confirmación
    Dado que la organización usa el plugin "github"
    Y que el proyecto "PC" está conectado con "acme/tienda"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección de GitHub del proyecto "PC"
    Y pulsa «Desconectar» en "acme/tienda"
    Y se arrepiente de desconectarlo
    Entonces ve el repositorio "acme/tienda" al día
    Cuando pulsa «Desconectar» en "acme/tienda"
    Y confirma que lo desconecta
    Entonces no ve ningún repositorio conectado
    Y ve el aviso de que "acme/tienda" ya no está conectado

  Escenario: Sin clave en la instalación se explica qué falta
    Dado que la organización usa el plugin "github"
    Y que la instalación no tiene clave para los tokens
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección de GitHub del proyecto "PC"
    Entonces ve que falta la clave de la instalación

  Escenario: Si no se pudieron pedir los repositorios, se puede reintentar
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar los repositorios
    Cuando abre la dirección de GitHub del proyecto "PC"
    Entonces ve el aviso de que no se pudieron cargar los repositorios
    Cuando pulsa «Reintentar»
    Entonces no ve ningún repositorio conectado

  Escenario: Si no se pudo pedir lo de la tarea, se puede reintentar
    Dado que la organización usa el plugin "github"
    Y que el proyecto "PC" está conectado con "acme/tienda"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar lo de GitHub de una tarea
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces la tarea dice que no pudo pedir lo de GitHub
    Cuando pide otra vez lo de GitHub de la tarea
    Entonces la tarea muestra de GitHub "PR 7 merged"
