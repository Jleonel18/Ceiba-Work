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
