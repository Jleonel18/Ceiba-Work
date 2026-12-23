# language: es
@E11-2
Característica: Borrar por la API los datos de un plugin apagado
  Como quien administra Ceiba
  quiero borrar lo que guardó un plugin que ya no uso
  para que no quede nada suyo.

  Escenario: La API dice cuáles conservan datos y los borra
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que el plugin "github" guardó datos de la organización
    Cuando "ana" pide los plugins de la organización
    Entonces la respuesta dice que conservan datos "github"
    Cuando "ana" borra los datos del plugin "github"
    Entonces el servidor responde 204
    Cuando "ana" pide los plugins de la organización
    Entonces la respuesta dice que ninguno conserva datos

  Escenario: Los de un plugin en uso no se borran
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "ana" eligió los plugins "github"
    Y que el plugin "github" guardó datos de la organización
    Cuando "ana" borra los datos del plugin "github"
    Entonces el servidor responde 409 con el error "plugin_in_use"

  Escenario: Un miembro no los borra
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que el plugin "github" guardó datos de la organización
    Cuando "luis" borra los datos del plugin "github"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Un plugin que no existe
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Cuando "ana" borra los datos del plugin "otro"
    Entonces el servidor responde 422 con el error "plugin_unknown"
