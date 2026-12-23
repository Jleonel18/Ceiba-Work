# language: es
@E11-2
Característica: Borrar en la página «Plugins» lo que guardó uno apagado
  Como quien administra Ceiba
  quiero borrar los datos de un plugin que ya no uso
  para que no quede nada suyo.

  Escenario: Al quitar un plugin se ofrece borrar sus datos
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Y que la organización eligió el uso "team" con los plugins "github, ai"
    Y que los plugins "github, ai" guardaron datos
    Cuando abre la página Plugins
    Entonces no ve plugins que conserven datos
    Cuando quita el plugin "github"
    Y guarda los plugins
    Entonces ve el aviso de que los plugins se guardaron
    Y ve que conservan datos los plugins "github"

  Escenario: Borrarlos pide confirmación
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Y que los plugins "github, mcp" guardaron datos
    Cuando abre la página Plugins
    Y pide borrar los datos de "github"
    Y se arrepiente de borrarlos
    Entonces ve que conservan datos los plugins "github, mcp"
    Cuando pide borrar los datos de "github"
    Y confirma que se borren
    Entonces ve el aviso de que los datos se borraron
    Y ve que conservan datos los plugins "mcp"

  Escenario: Borrar no pierde lo que se estaba marcando
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Y que la organización eligió el uso "team" con los plugins "notifications"
    Y que los plugins "github" guardaron datos
    Cuando abre la página Plugins
    Y marca el plugin "ai"
    Y pide borrar los datos de "github"
    Y confirma que se borren
    Entonces ve los plugins "notifications, email, github, mcp, ai" con "notifications, ai" marcado

  Escenario: Si alguien lo eligió mientras tanto, no se borra
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Y que la organización eligió el uso "team" con los plugins "ai"
    Y que los plugins "github" guardaron datos
    Cuando abre la página Plugins
    Y pide borrar los datos de "github"
    Y otra persona elige el uso "team" con los plugins "github"
    Y confirma que se borren
    Entonces ve el aviso de que los plugins cambiaron mientras tanto
    Y ve los plugins "notifications, email, github, mcp, ai" con "github" marcado
    Y no ve plugins que conserven datos

  Escenario: Si falla, los datos siguen ahí y se puede repetir
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Y que los plugins "ai" guardaron datos
    Y que el servidor falla una vez al borrar los datos de un plugin
    Cuando abre la página Plugins
    Y pide borrar los datos de "ai"
    Y confirma que se borren
    Entonces ve el aviso de que los datos no se borraron
    Y ve que conservan datos los plugins "ai"
    Cuando pide borrar los datos de "ai"
    Y confirma que se borren
    Entonces ve el aviso de que los datos se borraron
    Y no ve plugins que conserven datos
