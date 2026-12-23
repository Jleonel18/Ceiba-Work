# language: es
@E14-1 @E14-2 @E14-3 @E14-4 @E13-3
Característica: El asistente de IA por la API
  Como miembro del proyecto
  quiero preguntar a la IA de mi organización sobre el proyecto
  para verlo desde la interfaz.

  Antecedentes:
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que el proveedor de IA acepta la clave "sk-buena"

  Escenario: La dueña conecta la IA y un miembro pregunta por su proyecto
    Dado que "ana" eligió los plugins "ai"
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta no contiene "sk-buena"
    Y la respuesta dice que contesta el modelo "best"
    Cuando "luis" pide la IA de la organización
    Entonces el servidor responde 200
    Y la respuesta dice que contesta el modelo "best"
    Cuando "luis" pregunta a la IA "¿Qué falta?" sobre el proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta de la IA es "Falta publicar." con la idea "Escribir la guía"
    Y la IA leyó "APP-1 | task | Publicar la aplicación"

  Escenario: Se cambia el modelo sin la clave y se desconecta
    Dado que "ana" eligió los plugins "ai"
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Y "ana" cambia el modelo de la IA a "fast"
    Entonces la respuesta dice que contesta el modelo "fast"
    Cuando "ana" desconecta la IA
    Entonces el servidor responde 204 sin cuerpo
    Cuando "luis" pregunta a la IA "¿Qué falta?" sobre el proyecto "APP"
    Entonces el servidor responde 409 con el error "ai_not_connected"

  Escenario: Lo que no se permite
    Dado que "ana" eligió los plugins "ai"
    Cuando "luis" conecta la IA con la clave "sk-buena" y el modelo "best"
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "luis" desconecta la IA
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "sara" pregunta a la IA "¿Qué falta?" sobre el proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"

  Esquema del escenario: Lo que no se puede conectar
    Dado que "ana" eligió los plugins "ai"
    Cuando "ana" conecta la IA con la clave "<clave>" y el modelo "<modelo>"
    Entonces el servidor responde 422 con el error "<error>"

    Ejemplos:
      | clave    | modelo | error            |
      | no vale  | best   | ai_key_invalid   |
      | sk-mala  | best   | ai_key_refused   |
      | sk-buena | gpt    | ai_model_unknown |

  Escenario: Si el proveedor no contesta se dice, sin el detalle
    Dado que "ana" eligió los plugins "ai"
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Y el proveedor de IA deja de contestar
    Y "luis" pregunta a la IA "¿Qué falta?" sobre el proyecto "APP"
    Entonces el servidor responde 502 con el error "ai_unavailable"
    Y la respuesta no contiene "timeout"

  Escenario: Lo que el proveedor nunca aceptará se distingue
    Dado que "ana" eligió los plugins "ai"
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Y el proveedor de IA rechaza las preguntas
    Y "luis" pregunta a la IA "¿Qué falta?" sobre el proyecto "APP"
    Entonces el servidor responde 409 con el error "ai_rejected"
    Cuando el proveedor de IA corta la respuesta por larga
    Y "luis" pregunta a la IA "¿Qué falta?" sobre el proyecto "APP"
    Entonces el servidor responde 422 con el error "ai_answer_too_long"

  Escenario: Un proyecto recién creado aún no está listo
    Dado que "ana" eligió los plugins "ai"
    Y que "luis" creó el proyecto "Tienda" con la clave "TDA"
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Y "luis" pregunta a la IA "¿Qué falta?" sobre el proyecto "TDA"
    Entonces el servidor responde 409 con el error "workflow_not_prepared"

  @E2-4
  Escenario: La clave que el proyecto tuvo antes sigue nombrando sus tareas
    Dado que "ana" eligió los plugins "ai"
    Y que "luis" ya cambió el proyecto "APP" al nombre "Aplicación", la clave "NEW" y la descripción ""
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Y "luis" pregunta a la IA "Resume APP-1" sobre el proyecto "APP"
    Entonces el servidor responde 200
    Y la IA leyó de la pregunta "The question names NEW-1:"

  @E6-3
  Escenario: Se sabe qué se hizo en un sprint cerrado y de quién era
    Dado que "ana" eligió los plugins "ai"
    Y que el proyecto "APP" tiene el sprint activo "Sprint 1" con fechas
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Cuando "luis" edita en el proyecto "APP" la tarea "APP-1" con el cuerpo {"revision": 1, "title": "Publicar la aplicación", "assignee_id": "<sara>", "sprint_id": "<sprint Sprint 1>"}
    Entonces el servidor responde 200
    Dado que "luis" movió en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "Hecho"
    Y que "luis" cerró en el proyecto "APP" el sprint "Sprint 1" llevando lo pendiente al backlog
    Y que "luis" quitó a "sara" del proyecto "APP"
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Y "luis" pregunta a la IA "¿Qué se hizo?" sobre el proyecto "APP"
    Entonces la IA leyó "assignee: sara"
    Y la IA leyó "sprint: one already closed"

  Escenario: Una conversación sin orden o sin pregunta no se manda
    Dado que "ana" eligió los plugins "ai"
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Y "luis" pregunta a la IA "  " sobre el proyecto "APP"
    Entonces el servidor responde 422 con el error "ai_question_empty"
    Cuando "luis" manda a la IA una conversación que acaba el asistente en "APP"
    Entonces el servidor responde 422 con el error "ai_conversation_invalid"

  Escenario: Sin el plugin no hay nada que mirar
    Cuando "luis" pide la IA de la organización
    Entonces el servidor responde 200
    Y la respuesta dice que el plugin de IA no está
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Entonces el servidor responde 403 con el error "plugin_not_chosen"
    Cuando "luis" pregunta a la IA "¿Qué falta?" sobre el proyecto "APP"
    Entonces el servidor responde 403 con el error "plugin_not_chosen"

  @E14-8
  Escenario: La dueña elige el proveedor cuya clave tiene
    Dado que "ana" eligió los plugins "ai"
    Y que "deepseek" acepta la clave de IA "sk-ds"
    Cuando "ana" pide la IA de la organización
    Entonces la respuesta ofrece los proveedores "claude, openai, gemini, deepseek"
    Cuando "ana" conecta la IA de "deepseek" con la clave "sk-ds" y el modelo "fast"
    Entonces el servidor responde 200
    Y la respuesta no contiene "sk-ds"
    Y la respuesta dice que contesta "deepseek" con el modelo "fast"
    Cuando "luis" pregunta a la IA "¿Qué falta?" sobre el proyecto "APP"
    Entonces el servidor responde 200
    Cuando "ana" cambia la IA a "openai" sin escribir otra clave
    Entonces el servidor responde 422 con el error "ai_key_invalid"
    Cuando "ana" conecta la IA de "llama" con la clave "sk-ds" y el modelo "fast"
    Entonces el servidor responde 422 con el error "ai_provider_unknown"
