# language: es
@E4-8 @E13-3
Característica: Eliminar una tarea desde el navegador
  Como miembro del proyecto
  quiero eliminar una tarea desde el navegador.

  La ruta es la de la tarea: `DELETE /organizations/{org}/projects/{project}/issues/{issue}`
  (D48). Pide poder eliminar tareas en el proyecto (`DeleteIssues`) y la
  tarea tiene que ser de ese proyecto y seguir viéndose. Responde 204 sin
  cuerpo. Una tarea con hijas responde 409 `issue_has_children`. Las reglas
  viven en el caso de uso; aquí se comprueba que cada una tiene su código.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-24T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "epic" con el título "Acceso"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"

  Escenario: Un miembro elimina una tarea y deja de verse
    Cuando "sara" elimina en el proyecto "APP" la tarea "APP-2"
    Entonces el servidor responde 204
    Y el proyecto "APP" ya no tiene la tarea "APP-2"
    Y la respuesta no se puede guardar en caché

  Escenario: Eliminar dos veces la misma tarea
    Dado que "sara" eliminó en el proyecto "APP" la tarea "APP-2"
    Cuando "luis" elimina en el proyecto "APP" la tarea "APP-2"
    Entonces el servidor responde 404 con el error "issue_not_found"

  Escenario: Una tarea con hijas no se elimina
    Dado que "sara" creó en el proyecto "APP" una historia de la épica "APP-1" con el título "Iniciar sesión"
    Cuando "sara" elimina en el proyecto "APP" la tarea "APP-1"
    Entonces el servidor responde 409 con el error "issue_has_children"

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" elimina en el proyecto "APP" la tarea "APP-2"
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Quien solo lee no elimina
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" elimina en el proyecto "APP" la tarea "APP-2"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: La tarea de otro proyecto no se encuentra
    Dado que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que el flujo del proyecto "WEB" ya está preparado
    Cuando "luis" elimina en el proyecto "WEB" la tarea "APP-2"
    Entonces el servidor responde 404 con el error "issue_not_found"

  Escenario: Una tarea que no es un identificador no se encuentra
    Cuando "sara" elimina en el proyecto "APP" la tarea con el identificador "no-es-uuid"
    Entonces el servidor responde 404 con el error "issue_not_found"
