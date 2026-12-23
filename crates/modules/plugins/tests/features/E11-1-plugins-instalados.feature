# language: es
@E11-1
Característica: Los plugins que lleva una instalación
  Como quien opera el servidor
  quiero decidir qué plugins tiene mi instalación
  para no llevar los que no voy a usar.

  Lo decide el servidor al arrancar (D79). Uno que no está instalado no se
  puede elegir ni funciona, aunque la organización lo hubiera elegido.

  Escenario: Si no se dice nada, están todos
    Dada la organización "Taller Norte" con owner "lucia"
    Entonces la instalación lleva los plugins "notifications, email, github, mcp, ai"

  Escenario: Uno que no está instalado no se puede elegir
    Dada la organización "Taller Norte" con owner "lucia"
    Y que la instalación solo lleva los plugins "notifications, github"
    Cuando "lucia" elige el uso "team" con los plugins "github, ai"
    Entonces se rechaza porque "ai" no está instalado
    Y no hay ninguna elección guardada

  Escenario: Quitar uno de la instalación lo apaga aunque estuviera elegido
    Dada la organización "Taller Norte" con owner "lucia"
    Y que "lucia" eligió el uso "team" con los plugins "github, ai"
    Cuando la instalación se queda solo con los plugins "github"
    Entonces la elección es el uso "team" con los plugins "github"
    Y el plugin "ai" no funciona para la organización
    Y el plugin "github" funciona para la organización

  Escenario: Devolverlo a la instalación lo deja como estaba
    Dada la organización "Taller Norte" con owner "lucia"
    Y que "lucia" eligió el uso "team" con los plugins "github, ai"
    Cuando la instalación se queda solo con los plugins "github"
    Y la instalación vuelve a llevar todos los plugins
    Entonces la elección es el uso "team" con los plugins "github, ai"

  Escenario: Una instalación sin plugins
    Dada la organización "Taller Norte" con owner "lucia"
    Y que la instalación no lleva ningún plugin
    Cuando "lucia" elige el uso "team" sin plugins
    Entonces la elección es el uso "team" sin plugins

  Escenario: Una instalación no puede llevar el correo sin los avisos
    Dada la organización "Taller Norte" con owner "lucia"
    Entonces una instalación solo con "email" no vale porque necesita "notifications"
