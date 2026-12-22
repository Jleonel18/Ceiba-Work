# language: es
@E4-1 @E13-3
Característica: Crear y ver las tareas de un proyecto desde el navegador
  Como miembro del proyecto
  quiero crear épicas, historias, tareas, errores y subtareas, y verlas,
  desde el navegador.

  Las rutas cuelgan del proyecto: `/organizations/{org}/projects/{project}/issues`
  (D43). Ver las tareas pide poder ver el proyecto; crearlas, poder escribir
  en él. Crear responde 201 con la tarea guardada, con su clave. Las reglas
  viven en el dominio (D40); aquí se comprueba que cada una tiene su código.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-19T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"

  # --- Crear ---

  Escenario: Un miembro crea una tarea y recibe la tarea guardada
    Cuando "sara" crea en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Entonces el servidor responde 201
    Y la respuesta trae la tarea "APP-1" de tipo "task" con el título "Publicar la aplicación"
    Y la tarea de la respuesta está en el estado "Por hacer" del proyecto "APP"
    Y la tarea de la respuesta no tiene descripción ni padre
    Y la respuesta no se puede guardar en caché

  Escenario: Una subtarea cuelga de su padre y lleva su descripción
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "story" con el título "Iniciar sesión"
    Cuando "sara" crea en el proyecto "APP" una subtarea de "APP-1" con el título "Pantalla de acceso" y la descripción "Con **correo**"
    Entonces el servidor responde 201
    Y la respuesta trae la tarea "APP-2" de tipo "subtask" con el título "Pantalla de acceso"
    Y la tarea de la respuesta tiene como padre "APP-1" y la descripción "Con **correo**"

  Esquema del escenario: Cada regla de la tarea tiene su código
    Cuando "sara" crea en el proyecto "APP" una tarea con el cuerpo <cuerpo>
    Entonces el servidor responde <estado> con el error "<código>"

    Ejemplos:
      | cuerpo                                                      | estado | código                     |
      | {"type": "chore", "title": "Algo"}                          | 422    | unknown_issue_type         |
      | {"type": "task", "title": "   "}                            | 422    | issue_title_missing        |
      | {"type": "task", "title": "<256 letras>"}                   | 422    | issue_title_too_long       |
      | {"type": "task", "title": "Al\\u0000go"}                      | 422    | issue_title_invalid_character |
      | {"type": "task", "title": "Algo", "description": "a\\u0000b"} | 422    | issue_description_invalid_character |
      | {"type": "subtask", "title": "Algo"}                        | 422    | subtask_without_parent     |
      | {"type": "task", "title": "Algo", "parent_id": "no-es-uuid"} | 404    | parent_not_found           |
      | {"type": "task", "title": "Algo", "parent_id": "<otro uuid>"} | 404    | parent_not_found           |

  Escenario: El padre de una tarea tiene que ser una épica
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Cuando "sara" crea en el proyecto "APP" una tarea de tipo "bug" con padre "APP-1"
    Entonces el servidor responde 422 con el error "parent_not_epic"

  Escenario: Una épica no tiene padre
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "epic" con el título "Acceso"
    Cuando "sara" crea en el proyecto "APP" una tarea de tipo "epic" con padre "APP-1"
    Entonces el servidor responde 422 con el error "epic_with_parent"

  Escenario: Una subtarea no cuelga de una épica
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "epic" con el título "Acceso"
    Cuando "sara" crea en el proyecto "APP" una tarea de tipo "subtask" con padre "APP-1"
    Entonces el servidor responde 422 con el error "subtask_parent_not_allowed"

  Escenario: Quien no es miembro no crea tareas ni sabe si el proyecto existe
    Cuando "ana" crea en el proyecto "APP" una tarea con el cuerpo {"type": "task", "title": "   "}
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Quien no es miembro no averigua nada aunque el padre no sea un UUID
    Cuando "ana" crea en el proyecto "APP" una tarea con el cuerpo {"type": "task", "title": "Algo", "parent_id": "no-es-uuid"}
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Quien solo lee no crea tareas
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" crea en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Si el estado inicial se retiró mientras tanto, se responde que cambió
    Dado que el estado "Por hacer" del proyecto "APP" se retiró justo después de que "sara" leyera el flujo
    Cuando "sara" crea en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  # --- Ver ---

  Escenario: Quien puede ver el proyecto ve sus tareas, por número
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "story" con el título "Iniciar sesión"
    Y que "luis" creó en el proyecto "APP" una tarea de tipo "bug" con el título "No carga"
    Cuando "sara" consulta las tareas del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae las tareas "APP-1" y "APP-2"
    Y la respuesta no se puede guardar en caché

  Escenario: Quien no es miembro no ve las tareas
    Cuando "ana" consulta las tareas del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"
