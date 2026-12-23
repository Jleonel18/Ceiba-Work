# language: es
@E11-3
Característica: La pestaña «Plugins» de un proyecto
  Como admin del proyecto
  quiero encender, apagar y configurar en él los plugins de la organización
  para que no lleve lo que no necesita.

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

  Escenario: Si la organización no usa ninguno no hay pestaña
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces no ve la pestaña «Plugins» del proyecto
    Cuando abre la dirección de los plugins del proyecto "PC"
    Entonces ve el tablero en lugar de los plugins

  Escenario: Apagar uno quita su pestaña y volver a encenderlo la devuelve
    Dado que la organización usa el plugin "github"
    Y que la organización usa el plugin "ai"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "PC"
    Entonces ve los plugins del proyecto "github sí, ai sí"
    Cuando apaga "github" en el proyecto
    Entonces ve los plugins del proyecto "github no, ai sí"
    Y no ve la pestaña «GitHub»
    Y ve la pestaña «Asistente»
    Cuando apaga "ai" en el proyecto
    Entonces no ve la pestaña «Asistente»
    Y sigue en la pestaña «Plugins» del proyecto
    Cuando enciende "github" en el proyecto
    Entonces ve los plugins del proyecto "github sí, ai no"
    Y ve la pestaña «GitHub»

  Escenario: Desde ahí se va a configurar cada uno
    Dado que la organización usa el plugin "github"
    Y que la organización usa el plugin "ai"
    Y que la organización usa el plugin "notifications"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "PC"
    Entonces puede ir a configurar "github, ai"
    Cuando apaga "github" en el proyecto
    Entonces puede ir a configurar "ai"

  @E14-7
  Escenario: Desde ahí se va a conectar el asistente por MCP
    Dado que la organización usa el plugin "mcp"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "PC"
    Entonces puede ir a configurar "mcp"
    Cuando pulsa el enlace para conectar su asistente
    Entonces está en Mi cuenta, en la sección para conectar un asistente
    Cuando abre los plugins del proyecto "PC"
    Y apaga "mcp" en el proyecto
    Entonces puede ir a configurar ""

  Escenario: Un miembro no ve la pestaña
    Dado que la organización usa el plugin "github"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces no ve la pestaña «Plugins» del proyecto
    Y no se piden los plugins del proyecto

  Escenario: Si no se puede guardar, el interruptor vuelve a como estaba y se dice
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "PC"
    Y el servidor falla una vez al cambiar un plugin del proyecto
    Y apaga "github" en el proyecto
    Entonces ve los plugins del proyecto "github sí"
    Y ve que el cambio del plugin "github" no se guardó
    Cuando apaga "github" en el proyecto
    Entonces ve los plugins del proyecto "github no"
    Y ya no ve ese error

  Escenario: Si solo se perdió la respuesta, se ve que sí se guardó
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "PC"
    Y se pierde la respuesta al cambiar un plugin del proyecto
    Y apaga "github" en el proyecto
    Entonces ve los plugins del proyecto "github no"
    Y ya no ve ese error
    Y no ve la pestaña «GitHub»

  Escenario: La organización lo quitó mientras tanto
    Dado que la organización usa el plugin "github"
    Y que la organización usa el plugin "ai"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "PC"
    Y la organización deja de usar el plugin "github"
    Y apaga "github" en el proyecto
    Entonces ve los plugins del proyecto "ai sí"

  Escenario: Si no se pueden cargar se puede reintentar
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar los plugins del proyecto
    Cuando abre la dirección de los plugins del proyecto "PC"
    Entonces ve que los plugins del proyecto no se pudieron cargar
    Cuando vuelve a pedir los plugins del proyecto
    Entonces ve los plugins del proyecto "github sí"

  Escenario: Una pestaña «Plugins» que no se pudo cargar no se esconde
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar los plugins del proyecto
    Cuando abre el proyecto "PC"
    Entonces ve la pestaña «Plugins» del proyecto
    Cuando abre los plugins del proyecto "PC"
    Entonces ve los plugins del proyecto "github sí"

  Escenario: La tarea abierta sigue a GitHub
    Dado que la organización usa el plugin "github"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título                 | estado    | padre |
      | PC-1  | tarea | Publicar la aplicación | Por hacer |       |
    Y que en el GitHub de prueba existe "acme/tienda" y lo abre el token "gh-bueno"
    Y que el proyecto "PC" está conectado con "acme/tienda"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces la tarea muestra de GitHub "PR 7 merged"
    Cuando abre los plugins del proyecto "PC"
    Y apaga "github" en el proyecto
    Entonces la tarea no habla de GitHub
    Cuando enciende "github" en el proyecto
    Entonces la tarea muestra de GitHub "PR 7 merged"

  Escenario: Lo que otro admin cambió se ve también en las pestañas
    Dado que la organización usa el plugin "github"
    Y que la organización usa el plugin "ai"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces ve la pestaña «GitHub»
    Cuando otro admin apaga "github" en el proyecto
    Y otro admin apaga "ai" en el proyecto
    Y abre los plugins del proyecto "PC"
    Entonces ve los plugins del proyecto "github no, ai no"
    Y no ve la pestaña «GitHub»
    Y no ve la pestaña «Asistente»

  Escenario: Tras un fallo la lista se vuelve a pedir
    Dado que la organización usa el plugin "github"
    Y que la organización usa el plugin "ai"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "PC"
    Y otro admin apaga "ai" en el proyecto
    Y el servidor contesta "internal_error" al cambiar un plugin del proyecto
    Y apaga "github" en el proyecto
    Entonces ve los plugins del proyecto "github sí, ai no"
    Y ve que el cambio del plugin "github" no se guardó
    Y no ve la pestaña «Asistente»

  Escenario: No se va a configurar lo que aún se está guardando
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "PC"
    Y apaga "github" en el proyecto
    Y el servidor tarda en responder
    Y enciende "github" en el proyecto
    Entonces puede ir a configurar ""
    Cuando llega la respuesta
    Entonces puede ir a configurar "github"

  Escenario: Solo quien puede conectar la IA va a configurarla
    Dado que en "Taller Norte" existe el proyecto "WEB" · "Sitio web" con estos miembros:
      | usuario | papel en el proyecto |
      | pedro.r | admin                |
    Y que la organización usa el plugin "github"
    Y que la organización usa el plugin "ai"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "WEB"
    Entonces ve los plugins del proyecto "github sí, ai sí"
    Y puede ir a configurar "github"

  Escenario: Cambiar la clave del proyecto no pierde el cambio de un plugin
    Dado que la organización usa el plugin "github"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "PC"
    Y el servidor tarda en responder
    Y el servidor contesta "internal_error" al cambiar un plugin del proyecto
    Y apaga "github" en el proyecto
    Y pulsa «Editar proyecto»
    Y escribe en el formulario del proyecto el nombre "Tienda", la clave "SHOP" y la descripción ""
    Y guarda el proyecto
    Y llega la respuesta
    Entonces ve los plugins del proyecto "github sí"
    Y ve que el cambio del plugin "github" no se guardó

  Escenario: Sincronizar cuando otro admin apagó GitHub lleva al tablero
    Dado que la organización usa el plugin "github"
    Y que en el GitHub de prueba existe "acme/tienda" y lo abre el token "gh-bueno"
    Y que el proyecto "PC" está conectado con "acme/tienda"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección de GitHub del proyecto "PC"
    Y otro admin apaga "github" en el proyecto
    Y sincroniza el repositorio "acme/tienda"
    Entonces ve el tablero en lugar de GitHub

  Escenario: Con GitHub apagado se desconecta desde ahí lo que quedó
    Dado que la organización usa el plugin "github"
    Y que en el GitHub de prueba existe "acme/tienda" y lo abre el token "gh-bueno"
    Y que el proyecto "PC" está conectado con "acme/tienda"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre los plugins del proyecto "PC"
    Entonces los plugins no muestran repositorios
    Cuando apaga "github" en el proyecto
    Entonces los plugins muestran que sigue conectado "acme/tienda"
    Cuando pulsa «Desconectar» en "acme/tienda"
    Y se arrepiente de desconectarlo
    Entonces los plugins muestran que sigue conectado "acme/tienda"
    Cuando pulsa «Desconectar» en "acme/tienda"
    Y confirma que lo desconecta
    Entonces los plugins muestran que sigue conectado ""
    Y ve el aviso de que "acme/tienda" ya no está conectado
    Cuando enciende "github" en el proyecto
    Entonces los plugins no muestran repositorios
