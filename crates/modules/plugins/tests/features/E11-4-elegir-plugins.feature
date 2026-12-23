# language: es
@E11-4
Característica: Elegir para qué se usa Ceiba y qué plugins hacen falta
  Como quien instala o despliega Ceiba
  quiero decir si la usaré para mí o en equipo y marcar los plugins que necesito
  para no llevar funciones que no voy a usar.

  Escenario: Al empezar no hay nada elegido
    Dada la organización "Taller Norte" con owner "lucia"
    Cuando "lucia" mira los plugins
    Entonces no hay ninguna elección guardada

  Escenario: Un equipo elige avisos y GitHub
    Dada la organización "Taller Norte" con owner "lucia"
    Cuando "lucia" elige el uso "team" con los plugins "notifications, github"
    Entonces la elección es el uso "team" con los plugins "notifications, github"
    Y se guarda el evento "PluginsChosen"

  Escenario: Para uno solo no hace falta ningún plugin
    Dada la organización "Mi taller" con owner "ana"
    Cuando "ana" elige el uso "personal" sin plugins
    Entonces la elección es el uso "personal" sin plugins

  Escenario: La elección se puede cambiar
    Dada la organización "Taller Norte" con owner "lucia"
    Y que "lucia" eligió el uso "personal" con los plugins "ai"
    Cuando "lucia" elige el uso "team" con los plugins "ai, notifications"
    Entonces la elección es el uso "team" con los plugins "ai, notifications"

  Escenario: Guardar lo mismo no cambia nada
    Dada la organización "Taller Norte" con owner "lucia"
    Y que "lucia" eligió el uso "team" con los plugins "github"
    Cuando "lucia" elige el uso "team" con los plugins "github"
    Entonces se han guardado 1 eventos

  Escenario: El correo necesita los avisos
    Dada la organización "Taller Norte" con owner "lucia"
    Cuando "lucia" elige el uso "team" con los plugins "email"
    Entonces se rechaza porque "email" necesita "notifications"
    Y no hay ninguna elección guardada

  Escenario: Los plugins de equipo no van con el uso personal
    Dada la organización "Mi taller" con owner "ana"
    Cuando "ana" elige el uso "personal" con los plugins "notifications"
    Entonces se rechaza porque "notifications" es para equipos

  Escenario: Quien no administra la organización no ve ni cambia los plugins
    Dada la organización "Taller Norte" con owner "lucia"
    Cuando "marco" elige el uso "team" sin plugins
    Entonces se rechaza porque no tiene permiso
    Cuando "marco" mira los plugins
    Entonces se rechaza porque no tiene permiso

  Escenario: Si otra persona la cambió mientras tanto, no se pisa
    Dada la organización "Taller Norte" con owner "lucia"
    Y que "lucia" eligió el uso "team" con los plugins "github"
    Cuando "lucia" elige el uso "team" sin plugins sin haber visto esa elección
    Entonces se rechaza porque cambió mientras tanto
    Y la elección es el uso "team" con los plugins "github"
