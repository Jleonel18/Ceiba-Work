# language: es
@E12-1 @E12-2 @E12-3 @E13-3
Característica: GitHub por la API
  Como miembro del proyecto
  quiero conectar repositorios y pedir lo que GitHub tiene de una tarea
  para verlo desde la interfaz.

  Antecedentes:
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que en GitHub el token "gh-bueno" abre "acme/Tienda", con un PR 7 "APP-1 Publicar" fusionado

  Escenario: Un admin conecta un repositorio, lo sincroniza y todos ven su PR en la tarea
    Dado que "ana" eligió los plugins "github"
    Cuando "luis" conecta el proyecto "APP" con "acme/tienda" y el token "gh-bueno"
    Entonces el servidor responde 201
    Y la respuesta no se puede guardar en caché
    Y la respuesta no contiene "gh-bueno"
    Cuando "luis" pide los repositorios del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae el repositorio "acme/Tienda" sin sincronizar
    Y la respuesta no contiene "gh-bueno"
    Cuando "luis" sincroniza el repositorio del proyecto "APP"
    Entonces el servidor responde 200
    Cuando "sara" pide lo que GitHub tiene de la tarea "APP-1"
    Entonces el servidor responde 200
    Y la respuesta trae el PR 7 "APP-1 Publicar" "merged" de "acme/Tienda"

  Escenario: Al desconectarlo no queda nada
    Dado que "ana" eligió los plugins "github"
    Y que "luis" conectó y sincronizó el proyecto "APP" con "acme/tienda" y el token "gh-bueno"
    Cuando "luis" desconecta el repositorio del proyecto "APP"
    Entonces el servidor responde 204 sin cuerpo
    Cuando "luis" desconecta el repositorio del proyecto "APP"
    Entonces el servidor responde 404 con el error "github_repository_not_connected"
    Cuando "luis" sincroniza el repositorio del proyecto "APP"
    Entonces el servidor responde 404 con el error "github_repository_not_connected"
    Cuando "sara" pide lo que GitHub tiene de la tarea "APP-1"
    Entonces la respuesta dice que no hay nada de GitHub

  Esquema del escenario: Lo que no se puede conectar
    Dado que "ana" eligió los plugins "github"
    Cuando "luis" conecta el proyecto "APP" con "<repositorio>" y el token "<token>"
    Entonces el servidor responde 422 con el error "<error>"

    Ejemplos:
      | repositorio  | token    | error                       |
      | tienda       | gh-bueno | github_name_invalid         |
      | acme/tienda  | no vale  | github_token_invalid        |
      | acme/tienda  | gh-malo  | github_token_refused        |
      | acme/secreto | gh-bueno | github_repository_not_found |

  Escenario: Si GitHub no contesta se dice, sin el detalle
    Dado que "ana" eligió los plugins "github"
    Y que GitHub no contesta
    Cuando "luis" conecta el proyecto "APP" con "acme/tienda" y el token "gh-bueno"
    Entonces el servidor responde 502 con el error "github_unreachable"
    Y la respuesta no contiene "timeout"

  Escenario: Un problema al sincronizar va con el repositorio
    Dado que "ana" eligió los plugins "github"
    Y que "luis" conectó y sincronizó el proyecto "APP" con "acme/tienda" y el token "gh-bueno"
    Y que GitHub no contesta
    Cuando "luis" sincroniza el repositorio del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae el problema "unreachable"

  Escenario: Solo los admins del proyecto conectan
    Dado que "ana" eligió los plugins "github"
    Cuando "sara" conecta el proyecto "APP" con "acme/tienda" y el token "gh-bueno"
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "sara" pide los repositorios del proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "ana" pide los repositorios del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"
    Cuando "ana" pide lo que GitHub tiene de la tarea "APP-1"
    Entonces el servidor responde 404 con el error "issue_not_found"

  Escenario: Sin el plugin no se conecta y la tarea no dice nada
    Cuando "luis" conecta el proyecto "APP" con "acme/tienda" y el token "gh-bueno"
    Entonces el servidor responde 403 con el error "plugin_not_chosen"
    Cuando "luis" pide los repositorios del proyecto "APP"
    Entonces la respuesta dice que el plugin de GitHub no está
    Cuando "sara" pide lo que GitHub tiene de la tarea "APP-1"
    Entonces la respuesta dice que no hay nada de GitHub
