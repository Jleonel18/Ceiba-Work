# language: es
@E11-1
Característica: La API solo ofrece los plugins de la instalación
  Como quien opera el servidor
  quiero que los plugins que no instalé no existan para nadie
  para no llevar los que no voy a usar.

  Escenario: El catálogo solo trae los instalados
    Dado un servidor recién instalado
    Y que el servidor solo lleva los plugins "notifications, github"
    Cuando "ana" pide el catálogo de plugins
    Entonces el servidor responde 200
    Y el catálogo ofrece "notifications, github" en ese orden

  Escenario: Uno que no está instalado no se elige
    Dado un servidor recién instalado
    Y que el servidor solo lleva los plugins "notifications, github"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Cuando "ana" elige el uso "team" con los plugins "github, ai" sobre la revisión 0
    Entonces el servidor responde 422 con el error "plugin_not_installed"
