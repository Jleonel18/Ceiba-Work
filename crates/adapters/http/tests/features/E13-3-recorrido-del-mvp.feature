# language: es
@E13-3
Característica: El recorrido del MVP de punta a punta, por la API
  Como equipo que trabaja en el servidor desde el navegador
  quiero recorrer el MVP entero con las mismas peticiones que hace la
  interfaz: entrar, crear un proyecto, crear tareas, planificarlas en un
  sprint, iniciarlo, moverlas por el tablero, ordenar el backlog y cerrar el
  sprint.

  Cada historia del MVP tiene sus propios escenarios; este comprueba que
  encajan unas con otras (D58). Corre contra la API real con adaptadores en
  memoria, y las reacciones que el servidor entrega un instante después
  (preparar el flujo, mover lo pendiente de un sprint cerrado) se entregan
  al momento. La prueba de humo `apps/web/smoke/mvp.js` hace el mismo
  recorrido en el navegador.

  Escenario: Un equipo recorre el MVP entero
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-01T15:00:00Z"
    Y que el próximo código del equipo generado es "H4NP-7WQC-3MXE"
    Y que el próximo código de proyecto generado es "K7RT-2MBV-9QXD"

    # Entrar: quien funda la organización y quien se registra con su código.
    Cuando "ana" funda la organización "Ceiba" desde el navegador
    Entonces el servidor responde 201
    Cuando "ana" inicia sesión desde el navegador "ana"
    Entonces el servidor responde 201
    Cuando "luis" se registra desde el navegador con el código del equipo "h4np7wqc3mxe"
    Entonces el servidor responde 201
    Cuando "luis" inicia sesión desde el navegador "luis"
    Entonces el servidor responde 201

    # Crear un proyecto Scrum y entrar en él con su código.
    Cuando "ana" crea el proyecto "Aplicación móvil" con la clave "APP" y la plantilla "scrum"
    Entonces el servidor responde 201
    Cuando "luis" entra con el código de proyecto "K7RT-2MBV-9QXD"
    Entonces el servidor responde 201
    Y "luis" ve el proyecto "APP" entre los suyos con el papel "member"
    Dado que el flujo del proyecto "APP" ya está preparado

    # Crear tareas.
    Cuando "luis" crea en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Entonces el servidor responde 201
    Cuando "luis" crea en el proyecto "APP" una tarea de tipo "story" con el título "Revisar los textos"
    Entonces el servidor responde 201
    Cuando "ana" crea en el proyecto "APP" una tarea de tipo "bug" con el título "Arreglar el inicio de sesión"
    Entonces el servidor responde 201
    Cuando "ana" crea en el proyecto "APP" una tarea de tipo "task" con el título "Preparar la demo"
    Entonces el servidor responde 201

    # Planificarlas en un sprint e iniciarlo.
    Cuando "ana" crea en el proyecto "APP" un sprint con el cuerpo {"name": "Sprint 1", "start_date": "2026-12-01", "end_date": "2026-12-14"}
    Entonces el servidor responde 201
    Cuando "ana" crea en el proyecto "APP" un sprint con el cuerpo {"name": "Sprint 2", "start_date": "2026-12-15", "end_date": "2026-12-28"}
    Entonces el servidor responde 201
    Cuando "luis" planifica la tarea "APP-1" del proyecto "APP" en el sprint "Sprint 1"
    Entonces el servidor responde 200
    Cuando "luis" planifica la tarea "APP-2" del proyecto "APP" en el sprint "Sprint 1"
    Entonces el servidor responde 200
    Cuando "ana" inicia el sprint "Sprint 1" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 200

    # Moverlas por el tablero: de columna en columna y dentro de una columna.
    Cuando "luis" mueve en el proyecto "APP" la tarea "APP-1" de "Por hacer" a "En curso"
    Entonces el servidor responde 200
    Cuando "luis" mueve en el proyecto "APP" la tarea "APP-1" de "En curso" a "Hecho"
    Entonces el servidor responde 200
    Cuando "luis" mueve en el proyecto "APP" la tarea "APP-2" de "Por hacer" a "En curso"
    Entonces el servidor responde 200
    Cuando "ana" mueve en el proyecto "APP" la tarea "APP-4" con el cuerpo {"from": "<Por hacer>", "to": "<Por hacer>", "before": "<APP-3>"}
    Entonces el servidor responde 200
    Y "luis" lee en el proyecto "APP" que las tareas del estado "Por hacer" son "APP-4" y "APP-3", por rango y después por número

    # Ordenar el backlog: el mismo orden del proyecto (D57).
    Cuando "luis" ordena en el proyecto "APP" la tarea "APP-3" con el cuerpo {"before": "<APP-4>"}
    Entonces el servidor responde 200
    Y "luis" lee en el proyecto "APP" que el backlog tiene "APP-3" y "APP-4", por rango y después por número
    Y "ana" lee en el proyecto "APP" que las tareas del estado "Por hacer" son "APP-3" y "APP-4", por rango y después por número

    # Cerrar el sprint: lo terminado se queda y lo pendiente pasa al siguiente.
    Cuando "ana" cierra en el proyecto "APP" el sprint "Sprint 1" con revisión 2 llevando lo pendiente a "Sprint 2"
    Entonces el servidor responde 200
    Y el sprint de la respuesta tiene el estado "closed" y revisión 3
    Y la tarea "APP-1" del proyecto "APP" está en el sprint "Sprint 1"
    Y la tarea "APP-1" del proyecto "APP" está en el estado "Hecho"
    Y la tarea "APP-2" del proyecto "APP" está en el sprint "Sprint 2"
    Y la tarea "APP-2" del proyecto "APP" está en el estado "En curso"
    Y "ana" lee en el proyecto "APP" que el backlog tiene "APP-3" y "APP-4", por rango y después por número

    # Y el siguiente sprint ya se puede iniciar.
    Cuando "ana" inicia el sprint "Sprint 2" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 200
