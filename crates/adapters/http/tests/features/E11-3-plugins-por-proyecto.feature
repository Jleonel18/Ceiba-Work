# language: es
@E11-3 @E13-3
Característica: Los plugins de un proyecto por la API
  Como admin del proyecto
  quiero encender y apagar en él los plugins de la organización
  para que no lleve lo que no necesita.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-22T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"

  Escenario: Un admin ve los de la organización y apaga uno
    Dado que "ana" eligió los plugins "notifications, email, github"
    Cuando "luis" pide los plugins del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae los plugins del proyecto "notifications sí, github sí"
    Cuando "luis" apaga el plugin "github" en el proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae los plugins del proyecto "notifications sí, github no"
    Cuando "luis" enciende el plugin "github" en el proyecto "APP"
    Entonces la respuesta trae los plugins del proyecto "notifications sí, github sí"

  Escenario: Con los avisos apagados el proyecto no avisa
    Dado que "ana" eligió los plugins "notifications"
    Y que "luis" apagó el plugin "notifications" en el proyecto "APP"
    Cuando "luis" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "@sara ¿la revisas?"
    Y "sara" pide sus avisos
    Entonces la respuesta trae 0 avisos y 0 sin leer

  Escenario: Con GitHub apagado no se conecta nada
    Dado que "ana" eligió los plugins "github"
    Y que en GitHub el token "gh-bueno" abre "acme/Tienda", con un PR 7 "APP-1 Publicar" fusionado
    Y que "luis" conectó y sincronizó el proyecto "APP" con "acme/tienda" y el token "gh-bueno"
    Y que "luis" apagó el plugin "github" en el proyecto "APP"
    Cuando "sara" pide lo que GitHub tiene de la tarea "APP-1"
    Entonces la respuesta dice que no hay nada de GitHub
    Cuando "luis" conecta el proyecto "APP" con "acme/tienda" y el token "gh-bueno"
    Entonces el servidor responde 403 con el error "plugin_not_chosen"
    Cuando "luis" sincroniza el repositorio del proyecto "APP"
    Entonces el servidor responde 403 con el error "plugin_not_chosen"

  Escenario: Con GitHub apagado se puede desconectar lo que quedó
    Dado que "ana" eligió los plugins "github"
    Y que en GitHub el token "gh-bueno" abre "acme/Tienda", con un PR 7 "APP-1 Publicar" fusionado
    Y que "luis" conectó y sincronizó el proyecto "APP" con "acme/tienda" y el token "gh-bueno"
    Y que "luis" apagó el plugin "github" en el proyecto "APP"
    Cuando "luis" pide los repositorios del proyecto "APP"
    Entonces la respuesta dice que GitHub está apagado y sigue conectado "acme/Tienda"
    Y la respuesta no contiene "gh-bueno"
    Cuando "sara" pide los repositorios del proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "luis" desconecta el repositorio del proyecto "APP"
    Y "luis" pide los repositorios del proyecto "APP"
    Entonces la respuesta dice que el plugin de GitHub no está

  Escenario: Con el asistente de IA apagado no se pregunta sobre el proyecto
    Dado que "ana" eligió los plugins "ai"
    Y que el proveedor de IA acepta la clave "sk-buena"
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Y "sara" pide la IA del proyecto "APP"
    Entonces la respuesta dice que contesta el modelo "best"
    Dado que "luis" apagó el plugin "ai" en el proyecto "APP"
    Cuando "sara" pide la IA del proyecto "APP"
    Entonces la respuesta dice que el plugin de IA no está
    Cuando "sara" pregunta a la IA "¿Qué falta?" sobre el proyecto "APP"
    Entonces el servidor responde 403 con el error "plugin_not_chosen"
    Cuando "ana" pide la IA del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Con MCP apagado los asistentes no entran en el proyecto
    Dado que "ana" eligió los plugins "mcp"
    Y que "luis" creó el token personal "Claude" con el acceso "write"
    Y que "luis" apagó el plugin "mcp" en el proyecto "APP"
    Cuando el asistente con el token "Claude" usa "view_project" con {"project": "APP"}
    Entonces el asistente recibe el fallo "turned off in the project APP"

  Escenario: Lo que no se puede encender ni apagar
    Dado que "ana" eligió los plugins "notifications, email"
    Cuando "luis" enciende el plugin "github" en el proyecto "APP"
    Entonces el servidor responde 403 con el error "plugin_not_chosen"
    Cuando "luis" apaga el plugin "email" en el proyecto "APP"
    Entonces el servidor responde 422 con el error "plugin_not_per_project"
    Cuando "luis" apaga el plugin "otro" en el proyecto "APP"
    Entonces el servidor responde 422 con el error "plugin_unknown"

  Escenario: Solo un admin del proyecto
    Dado que "ana" eligió los plugins "notifications"
    Cuando "sara" pide los plugins del proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "sara" apaga el plugin "notifications" en el proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "ana" pide los plugins del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"
