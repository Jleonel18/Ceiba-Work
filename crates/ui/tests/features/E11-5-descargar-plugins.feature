# language: es
@E11-5 @E11-8 @E11-9
Característica: Descargar plugins desde la página «Plugins»
  Como usuario del escritorio
  quiero descargar desde la página «Plugins» solo los que voy a usar
  para que la aplicación no lleve dentro los demás.

  Al guardar se descarga lo que falta de lo elegido. Si no se puede, la
  elección se conserva y se reintenta con un botón (D93).

  Escenario: Al guardar se descarga lo elegido
    Dado un escritorio en modo local abierto como "ana"
    Y que los programas de "github, ai" se descargan aparte
    Cuando abre la página Plugins
    Entonces ve que se descargan al guardar "github, ai"
    Cuando marca el plugin "github"
    Y guarda los plugins
    Entonces ve el aviso de que los plugins se guardaron
    Y el servidor descargó los programas de "github"
    Y no ve plugins por descargar

  Escenario: Mientras se descarga se dice, sin impedir lo demás
    Dado un escritorio en modo local abierto como "ana"
    Y que los programas de "github, ai" se descargan aparte
    Y que las descargas tardan
    Cuando abre la página Plugins
    Y marca el plugin "github"
    Y guarda los plugins
    Entonces ve que se está descargando "github"
    Cuando marca el plugin "ai"
    Entonces ve los plugins "github, ai" con "github, ai" marcado
    Cuando termina la descarga
    Entonces no ve plugins por descargar
    Y ve los plugins "github, ai" con "github, ai" marcado

  Escenario: Sin conexión se conserva la elección y se reintenta
    Dado un escritorio en modo local abierto como "ana"
    Y que los programas de "github, ai" se descargan aparte
    Y que el servidor falla una vez al descargar un plugin
    Cuando abre la página Plugins
    Y marca el plugin "github"
    Y guarda los plugins
    Entonces ve que no se pudo descargar "github"
    Y ve los plugins "github, ai" con "github" marcado
    Cuando pide descargar "github"
    Entonces no ve plugins por descargar
    Y el servidor descargó los programas de "github"

  Escenario: Si lo que llega no es de Ceiba se dice
    Dado un escritorio en modo local abierto como "ana"
    Y que los programas de "github, ai" se descargan aparte
    Y que lo que se descarga una vez no es de Ceiba
    Cuando abre la página Plugins
    Y marca el plugin "github"
    Y guarda los plugins
    Entonces ve que lo descargado de "github" no es de fiar

  Escenario: Tras actualizar la aplicación se ofrece descargar lo que falta
    Dado un escritorio en modo local abierto como "ana"
    Y que los programas de "github, ai" se descargan aparte
    Y que la organización eligió el uso "personal" con los plugins "ai"
    Cuando abre la página Plugins
    Entonces ve que falta descargar "ai"
    Cuando pide descargar "ai"
    Entonces no ve plugins por descargar

  Escenario: Al empezar también se descarga lo elegido
    Dado un escritorio en modo local sin abrir
    Y que los programas de "github, ai" se descargan aparte
    Cuando abre Mis proyectos
    Y responde «Solo para mí»
    Y marca el plugin "github"
    Y sigue con los datos
    Y escribe la organización "Mi taller" y el usuario "ana" en el primer arranque
    Y pulsa «Empezar»
    Entonces ve Mis proyectos
    Y el servidor descargó los programas de "github"

  Escenario: Si la descarga del principio falla, la página «Plugins» lo dice
    Dado un escritorio en modo local sin abrir
    Y que los programas de "github, ai" se descargan aparte
    Y que el servidor falla una vez al descargar un plugin
    Cuando abre Mis proyectos
    Y responde «Solo para mí»
    Y marca el plugin "github"
    Y sigue con los datos
    Y escribe la organización "Mi taller" y el usuario "ana" en el primer arranque
    Y pulsa «Empezar»
    Entonces ve Mis proyectos
    Cuando abre la página Plugins
    Entonces ve que no se pudo descargar "github"

  Escenario: En un servidor no se habla de descargas
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Cuando abre la página Plugins
    Y responde «En equipo»
    Y marca el plugin "github"
    Y guarda los plugins
    Entonces no ve plugins por descargar
    Y no se ha pedido ninguna descarga
