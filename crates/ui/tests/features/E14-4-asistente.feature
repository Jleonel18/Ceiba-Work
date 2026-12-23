# language: es
@E14-1 @E14-2 @E14-3 @E14-4
Característica: La pestaña «Asistente» del proyecto
  Como miembro del proyecto
  quiero preguntar a la IA sobre él y convertir sus ideas en tareas
  para ponerme al día sin leerlo todo.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | lucia.m | owner   |
      | pedro.r | miembro |
      | ines.t  | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
      | pedro.r | miembro              |
      | ines.t  | solo lectura         |
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | Hecho     | hecho     |
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título                 | estado    | padre |
      | PC-1  | tarea | Publicar la aplicación | Por hacer |       |
    Y que la clave de la IA de prueba es "sk-buena"

  Escenario: Sin el plugin no hay pestaña
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces no ve la pestaña «Asistente»
    Cuando abre la dirección del asistente del proyecto "PC"
    Entonces ve el tablero en lugar del asistente

  # --- Conectarla (E14-2) ---

  Escenario: Quien administra la conecta desde la pestaña
    Dado que la organización usa el plugin "ai"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces ve la pestaña «Asistente»
    Cuando pulsa la pestaña «Asistente»
    Entonces ve el formulario para conectar la IA con el modelo "best"
    Cuando escribe la clave de la IA "sk-buena"
    Y elige el modelo de la IA "fast"
    Y guarda la conexión de la IA
    Entonces ve la conversación vacía
    Y ve el aviso de la IA "connected"
    Y la IA queda conectada con el modelo "fast"
    Y la clave escrita ya no está en el formulario

  Escenario: Un miembro sabe que falta conectarla
    Dado que la organización usa el plugin "ai"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Entonces ve que un admin tiene que conectar la IA
    Cuando pregunta a la IA "¿Qué falta?"
    Entonces no se envía ninguna pregunta

  Esquema del escenario: Una clave que falta o que no vale se dice en su campo
    Dado que la organización usa el plugin "ai"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y escribe la clave de la IA "<clave>"
    Y guarda la conexión de la IA
    Entonces ve en la clave de la IA el error "<error>"
    Y la IA sigue sin conectar

    Ejemplos:
      | clave   | error   |
      |         | missing |
      | sk-mala | refused |

  Escenario: Cambiar el modelo no pide otra vez la clave
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y abre los ajustes de la IA
    Y elige el modelo de la IA "balanced"
    Y guarda la conexión de la IA
    Entonces la IA queda conectada con el modelo "balanced"
    Y ve la conversación vacía

  # --- Elegir el proveedor (E14-8) ---

  @E14-8
  Escenario: Se elige el proveedor cuya clave se tiene
    Dado que la organización usa el plugin "ai"
    Y que la clave de la IA de prueba en "deepseek" es "sk-ds"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Entonces ve elegido el proveedor "claude" con el modelo "claude best"
    Cuando elige el proveedor de la IA "deepseek"
    Entonces ve elegido el proveedor "deepseek" con el modelo "deepseek best"
    Cuando elige el modelo de la IA "fast"
    Y escribe la clave de la IA "sk-ds"
    Y guarda la conexión de la IA
    Entonces la IA queda conectada con el modelo "fast"
    Y contesta el modelo "deepseek fast"

  @E14-8
  Escenario: Cambiar de proveedor pide su clave
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "balanced"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y abre los ajustes de la IA
    Entonces puede dejar la clave de la IA en blanco
    Cuando elige el proveedor de la IA "openai"
    Entonces tiene que escribir la clave de la IA
    Cuando guarda la conexión de la IA
    Entonces ve en la clave de la IA el error "missing"
    Y no se intenta conectar la IA
    Cuando elige el proveedor de la IA "claude"
    Entonces puede dejar la clave de la IA en blanco
    Y la clave de la IA no tiene error

  @E14-8
  Escenario: Una clave escrita para un proveedor no se manda a otro
    Dado que la organización usa el plugin "ai"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y escribe la clave de la IA "sk-buena"
    Y elige el proveedor de la IA "gemini"
    Entonces la clave escrita ya no está en el formulario
    Cuando guarda la conexión de la IA
    Entonces no se intenta conectar la IA

  Escenario: Desconectarla pide confirmación
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y abre los ajustes de la IA
    Y pulsa «Desconectar» en la IA y se arrepiente
    Entonces la IA queda conectada con el modelo "best"
    Cuando pulsa «Desconectar» en la IA y lo confirma
    Entonces la IA sigue sin conectar
    Y ve el aviso de la IA "disconnected"

  Escenario: Sin clave en la instalación no se puede conectar
    Dado que la organización usa el plugin "ai"
    Y que la instalación no tiene clave para los tokens
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y escribe la clave de la IA "sk-buena"
    Y guarda la conexión de la IA
    Entonces la IA sigue sin conectar
    Y no se intenta conectar la IA

  Escenario: Sin clave en la instalación aún se puede desconectar
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que la instalación no tiene clave para los tokens
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y abre los ajustes de la IA
    Y pulsa «Desconectar» en la IA y lo confirma
    Entonces la IA sigue sin conectar

  # --- Preguntar (E14-3, E14-4) ---

  Escenario: Preguntar, y seguir la conversación
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "ines.t" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y pregunta a la IA "¿Qué falta?"
    Entonces la IA ha contestado "Sobre ¿Qué falta?"
    Y la pregunta queda en blanco
    Cuando pregunta a la IA "¿Y quién?"
    Entonces la IA ha contestado "Sobre ¿Qué falta?, Sobre ¿Y quién?"
    Y la última pregunta llevaba 3 turnos
    Cuando empieza otra conversación
    Entonces ve la conversación vacía

  Escenario: Una pregunta en blanco no se envía
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y pregunta a la IA "   "
    Entonces no se envía ninguna pregunta

  Escenario: Resumir una tarea desde su panel
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pide a la IA desde la tarea "Resume PC-1"
    Entonces está en la pestaña «Asistente»
    Y la IA ha contestado "Sobre Resume PC-1"

  Escenario: Resumir una tarea cierra los ajustes que quedaron abiertos
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y abre los ajustes de la IA
    Y vuelve al tablero desde el asistente
    Y abre la tarea "PC-1"
    Y pide a la IA desde la tarea "Resume PC-1"
    Entonces los ajustes de la IA están cerrados
    Y la IA ha contestado "Sobre Resume PC-1"

  Escenario: Mientras contesta una pregunta no se pide otro resumen
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y el servidor tarda en responder
    Y pregunta a la IA "¿Qué falta?"
    Y vuelve al tablero desde el asistente
    Y abre la tarea "PC-1"
    Y pide a la IA desde la tarea "Resume PC-1"
    Entonces ve el tablero en lugar del asistente
    Cuando llegan las respuestas del servidor
    Y pide a la IA desde la tarea "Resume PC-1"
    Entonces la IA ha contestado "Sobre ¿Qué falta?, Sobre Resume PC-1"

  Escenario: Si el resumen falla no se pierde lo que se estaba escribiendo
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y escribe la pregunta "Una pregunta larga" sin enviarla
    Y vuelve al tablero desde el asistente
    Y abre la tarea "PC-1"
    Y el servidor contesta "ai_rate_limited" a la pregunta
    Y pide a la IA desde la tarea "Resume PC-1"
    Entonces ve el aviso de la IA "rate"
    Y la pregunta escrita es "Una pregunta larga"

  Escenario: Resumir una tarea sin la IA conectada deja la pregunta escrita
    Dado que la organización usa el plugin "ai"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pide a la IA desde la tarea "Resume PC-1"
    Entonces está en la pestaña «Asistente»
    Y no se envía ninguna pregunta
    Y la pregunta escrita es "Resume PC-1"

  Esquema del escenario: Si la IA no contesta se dice por qué y la pregunta no se pierde
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y el servidor contesta "<código>" a la pregunta
    Y pregunta a la IA "¿Qué falta?"
    Entonces ve el aviso de la IA "<aviso>"
    Y la pregunta escrita es "¿Qué falta?"
    Y ve la conversación vacía
    Cuando vuelve a preguntar lo escrito
    Entonces la IA ha contestado "Sobre ¿Qué falta?"

    Ejemplos:
      | código                | aviso           |
      | ai_key_refused        | key             |
      | ai_key_unreadable     | key             |
      | ai_no_credit          | no_credit       |
      | ai_rate_limited       | rate            |
      | ai_declined           | declined        |
      | ai_rejected           | rejected        |
      | ai_answer_too_long    | answer_too_long |
      | workflow_not_prepared | preparing       |
      | ai_unavailable        | unavailable     |
      | ai_question_too_long  | too_long        |

  Escenario: Si alguien la desconecta mientras tanto, se ve
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y otra persona desconecta la IA
    Y pregunta a la IA "¿Qué falta?"
    Entonces ve que un admin tiene que conectar la IA
    Y la pregunta escrita es "¿Qué falta?"

  Escenario: Si no se pudo saber cómo está la IA, se puede reintentar
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar la IA
    Cuando abre la dirección del asistente del proyecto "PC"
    Entonces ve que no se pudo cargar el asistente
    Cuando pulsa «Reintentar»
    Entonces ve la conversación vacía

  # --- Ideas (E14-1) ---

  Escenario: Las ideas no se crean solas
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y pregunta a la IA "Dame ideas"
    Entonces ve las ideas "Pagar con tarjeta, Avisar por correo" sin crear
    Y el proyecto "PC" sigue con 1 tareas en el servidor
    Cuando crea la idea "Pagar con tarjeta"
    Entonces la idea "Pagar con tarjeta" es ya la tarea "PC-2"
    Y el proyecto "PC" sigue con 2 tareas en el servidor
    Cuando crea la idea "Pagar con tarjeta"
    Entonces el proyecto "PC" sigue con 2 tareas en el servidor
    Cuando vuelve al tablero desde el asistente
    Entonces el tablero ya tiene la tarea "PC-2"
    Cuando pulsa la pestaña «Asistente»
    Entonces la idea "Pagar con tarjeta" es ya la tarea "PC-2"

  Escenario: Quien solo lee ve las ideas pero no las crea
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "ines.t" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y pregunta a la IA "Dame ideas"
    Y crea la idea "Pagar con tarjeta"
    Entonces ve las ideas "Pagar con tarjeta, Avisar por correo" sin crear
    Y el proyecto "PC" sigue con 1 tareas en el servidor

  Escenario: Si una idea no se pudo crear, se puede reintentar
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y pregunta a la IA "Dame ideas"
    Y el servidor falla una vez al crear una tarea de la IA
    Y crea la idea "Pagar con tarjeta"
    Entonces la idea "Pagar con tarjeta" dice que no se pudo crear
    Cuando crea la idea "Pagar con tarjeta"
    Entonces la idea "Pagar con tarjeta" es ya la tarea "PC-2"

  Escenario: Una idea que falla en otro proyecto no cambia el que está abierto
    Dado que en "Taller Norte" existe el proyecto "PV" · "Punto de venta" con estos miembros:
      | usuario | papel en el proyecto |
      | pedro.r | miembro              |
    Y que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y pregunta a la IA "Dame ideas"
    Y el servidor tarda en responder
    Y crea la idea "Pagar con tarjeta"
    Y abre el proyecto "PV"
    Y el servidor contesta "project_not_found" al crear una tarea de la IA
    Y llegan las respuestas del servidor
    Entonces el proyecto "PV" sigue en pantalla

  # --- El proyecto la apagó (E11-3) ---

  @E11-3
  Escenario: Guardar la conexión no la enciende en un proyecto que la apagó
    Dado que la organización usa el plugin "ai"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la dirección del asistente del proyecto "PC"
    Y otro admin apaga "ai" en el proyecto
    Y escribe la clave de la IA "sk-buena"
    Y guarda la conexión de la IA
    Entonces ve el tablero en lugar del asistente
    Y no ve la pestaña «Asistente»

  @E11-3
  Escenario: Quien ya no está en el proyecto deja de ver su asistente
    Dado que la organización usa el plugin "ai"
    Y que la IA está conectada con el modelo "best"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y otro admin quita a "pedro.r" del proyecto "PC"
    Y pulsa la pestaña «Asistente»
    Entonces ve que el proyecto ya no existe para esa persona
