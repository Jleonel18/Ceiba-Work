# language: es
@E11-5 @E11-6
Característica: Descargar los plugins por la API
  Como usuario del escritorio
  quiero que la API me diga qué programas faltan y los descargue
  para llevar solo los plugins que voy a usar.

  Escenario: En un servidor no hay nada que descargar
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Cuando "ana" pide el catálogo de plugins
    Entonces en el catálogo ningún plugin se descarga aparte
    Cuando "ana" elige el uso "team" con los plugins "github" sobre la revisión 0
    Entonces la respuesta dice que no falta ningún programa
    Cuando "ana" descarga el plugin "github"
    Entonces el servidor responde 204

  Escenario: En el escritorio se dice cuáles faltan y se descargan
    Dado una API en modo local recién instalada
    Y que los programas de "github, ai" se descargan aparte
    Cuando "ana" pide el catálogo de plugins
    Entonces en el catálogo se descargan aparte "github, ai"
    Dado que la aplicación abrió el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Cuando la aplicación elige el uso "personal" con los plugins "github" sobre la revisión 0
    Entonces la respuesta dice que faltan los programas de "github"
    Cuando "aplicación" descarga el plugin "github"
    Entonces el servidor responde 204
    Cuando "aplicación" pide los plugins de la organización
    Entonces la respuesta dice que no falta ningún programa

  Escenario: Cada motivo tiene su código
    Dado una API en modo local recién instalada
    Y que los programas de "github, ai" se descargan aparte
    Y que la aplicación abrió el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Cuando "aplicación" descarga el plugin "github"
    Entonces el servidor responde 403 con el error "plugin_not_chosen"
    Cuando "aplicación" descarga el plugin "otro"
    Entonces el servidor responde 422 con el error "plugin_unknown"
    Cuando la aplicación elige el uso "personal" con los plugins "github" sobre la revisión 0
    Y el equipo se queda sin conexión
    Y "aplicación" descarga el plugin "github"
    Entonces el servidor responde 502 con el error "plugin_download_failed"
    Cuando lo que se descarga no es de Ceiba
    Y "aplicación" descarga el plugin "github"
    Entonces el servidor responde 502 con el error "plugin_not_trusted"

  Escenario: Un miembro no descarga plugins
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Cuando "luis" descarga el plugin "github"
    Entonces el servidor responde 403 con el error "not_allowed"
