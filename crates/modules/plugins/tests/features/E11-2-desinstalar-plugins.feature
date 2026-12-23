# language: es
@E11-2
Característica: Desinstalar un plugin del todo
  Como quien administra Ceiba
  quiero borrar lo que guardó un plugin que ya no uso
  para que no quede nada suyo.

  Quitar un plugin lo apaga y conserva sus datos, por si vuelve. Borrarlos
  es un paso aparte (D79).

  Escenario: Quitar un plugin conserva sus datos
    Dada la organización "Taller Norte" con owner "lucia"
    Y que "lucia" eligió el uso "team" con los plugins "github, ai"
    Y que el plugin "github" guardó datos
    Cuando "lucia" elige el uso "team" con los plugins "ai"
    Y "lucia" mira los plugins
    Entonces se conservan los datos de "github"

  Escenario: No se ofrece borrar los datos de uno que se usa
    Dada la organización "Taller Norte" con owner "lucia"
    Y que "lucia" eligió el uso "team" con los plugins "github"
    Y que el plugin "github" guardó datos
    Cuando "lucia" mira los plugins
    Entonces no se conservan datos de plugins apagados

  Escenario: Borrar los datos de uno apagado
    Dada la organización "Taller Norte" con owner "lucia"
    Y que el plugin "github" guardó datos
    Y que el plugin "ai" guardó datos
    Cuando "lucia" borra los datos del plugin "github"
    Y "lucia" mira los plugins
    Entonces se conservan los datos de "ai"
    Y queda anotado que "lucia" borró los datos de "github"

  Escenario: Los datos de un plugin en uso no se borran
    Dada la organización "Taller Norte" con owner "lucia"
    Y que "lucia" eligió el uso "team" con los plugins "github"
    Y que el plugin "github" guardó datos
    Cuando "lucia" borra los datos del plugin "github"
    Entonces se rechaza porque el plugin está en uso
    Y no queda anotado ningún borrado

  Escenario: También los de uno que ya no está instalado
    Dada la organización "Taller Norte" con owner "lucia"
    Y que "lucia" eligió el uso "team" con los plugins "github"
    Y que el plugin "github" guardó datos
    Cuando la instalación se queda solo con los plugins "ai"
    Y "lucia" mira los plugins
    Entonces se conservan los datos de "github"
    Cuando "lucia" borra los datos del plugin "github"
    Y "lucia" mira los plugins
    Entonces no se conservan datos de plugins apagados

  Escenario: Borrar dos veces no anota dos veces
    Dada la organización "Taller Norte" con owner "lucia"
    Y que el plugin "ai" guardó datos
    Cuando "lucia" borra los datos del plugin "ai"
    Y "lucia" borra los datos del plugin "ai"
    Entonces queda anotado que "lucia" borró los datos de "ai"

  Escenario: Quien no administra la organización no los borra
    Dada la organización "Taller Norte" con owner "lucia"
    Y que el plugin "ai" guardó datos
    Cuando "marco" borra los datos del plugin "ai"
    Entonces se rechaza porque no tiene permiso
    Y no queda anotado ningún borrado
