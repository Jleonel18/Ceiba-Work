# language: es
@E11-4
Característica: Elegir los plugins por la API
  Como quien instala o despliega Ceiba
  quiero que la API me diga qué plugins hay y guarde los que elijo
  para que la interfaz me lo pregunte al empezar.

  Escenario: El catálogo se ve sin sesión, antes de fundar la organización
    Dado un servidor recién instalado
    Cuando "ana" pide el catálogo de plugins
    Entonces el servidor responde 200
    Y el catálogo ofrece "notifications, email, github, mcp, ai" en ese orden
    Y en el catálogo "email" necesita "notifications"

  Escenario: Quien funda elige los plugins y los vuelve a ver
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Cuando "ana" pide los plugins de la organización
    Entonces el servidor responde 200
    Y la respuesta dice que no se ha elegido nada
    Cuando "ana" elige el uso "team" con los plugins "notifications, github" sobre la revisión 0
    Entonces el servidor responde 200
    Cuando "ana" pide los plugins de la organización
    Entonces la respuesta trae el uso "team", los plugins "notifications, github" y la revisión 1

  Esquema del escenario: Una elección que no vale se rechaza con su código
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Cuando "ana" elige el uso "<uso>" con los plugins "<plugins>" sobre la revisión <revisión>
    Entonces el servidor responde <estado> con el error "<error>"

    Ejemplos:
      | uso      | plugins       | revisión | estado | error                 |
      | team     | email         | 0        | 422    | plugin_needs_another  |
      | personal | notifications | 0        | 422    | plugin_only_for_teams |
      | team     | otro          | 0        | 422    | plugin_unknown        |
      | otro     | github        | 0        | 422    | workspace_use_unknown |
      | team     | github        | 3        | 409    | changed_meanwhile     |

  Escenario: Un miembro no elige los plugins
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Cuando "luis" elige el uso "team" con los plugins "github" sobre la revisión 0
    Entonces el servidor responde 403 con el error "not_allowed"

  @E13-1
  Escenario: En modo local también se eligen
    Dado una API en modo local recién instalada
    Cuando "ana" pide el catálogo de plugins
    Entonces el catálogo ofrece "notifications, email, github, ai" en ese orden
    Dado que la aplicación abrió el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Cuando la aplicación elige el uso "personal" con los plugins "ai" sobre la revisión 0
    Entonces el servidor responde 200
    Y la respuesta trae el uso "personal", los plugins "ai" y la revisión 1
