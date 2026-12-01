# language: es
@E4-7 @E13-3
Característica: Observar una tarea y ver su historial desde el panel
  Como miembro del proyecto
  quiero observar una tarea y consultar sus cambios en el panel lateral.

  Al abrir la tarea se cargan sus observadores junto con los comentarios. El
  conmutador alterna observar y dejar de observar; después de guardar se vuelven a
  pedir los observadores, y una respuesta perdida no se reenvía sola. La
  pestaña «Comentarios» sigue abierta por defecto; el historial se pide cada
  vez que se abre «Historial», de 50 en 50 con «Cargar más», y presenta
  eventos como texto, nunca como HTML.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | lucia.m | owner   |
      | pedro.r | miembro |
      | sofia.g | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
      | pedro.r | miembro              |
      | sofia.g | solo lectura         |
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | En curso  | en curso  |
      | Hecho     | hecho     |
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título                 | estado    | padre |
      | PC-1  | tarea | Publicar la aplicación | Por hacer |       |
      | PC-2  | épica | Acceso a la aplicación | Por hacer |       |
    Y que la tarea "PC-1" tiene estos comentarios:
      | autor   | texto              |
      | lucia.m | Listo para revisar |

  Escenario: Al abrir la tarea se cargan observadores y se ven el conmutador y el contador
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la tarea "PC-1" tiene estos observadores:
      | usuario |
      | lucia.m |
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces se piden los observadores de la tarea "PC-1"
    Y el panel muestra el conmutador «Observar» con aria-pressed="false"
    Y el panel muestra «1 observando»
    Y el panel muestra «Observan: lucia.m»

  Escenario: El conmutador observa y vuelve a leer la lista tras 204
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la tarea "PC-1" no tiene observadores
    Y que el servidor tarda en responder a la siguiente petición de observar
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Observar»
    Entonces el conmutador está deshabilitado y dice «Guardando…»
    Cuando el servidor responde 204 a la petición de observar
    Entonces se pide observar la tarea "PC-1" como "pedro.r"
    Y los observadores de la tarea "PC-1" se han pedido 2 veces
    Y el panel muestra «1 observando»
    Y el panel muestra el conmutador «Dejar de observar» con aria-pressed="true"

  Escenario: Dejar de observar actualiza el conmutador desde la respuesta del servidor
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la tarea "PC-1" tiene estos observadores:
      | usuario |
      | pedro.r |
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Dejar de observar»
    Y el servidor responde 204 a la petición de dejar de observar
    Entonces los observadores de la tarea "PC-1" se han pedido 2 veces
    Y el panel muestra «0 observando»
    Y el panel muestra el conmutador «Observar» con aria-pressed="false"

  Escenario: Sin respuesta se relee quién observa y no se reenvía
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde a la siguiente petición de observar
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Observar»
    Entonces el panel avisa de que no sabemos si se guardó quién observa la tarea
    Y los observadores de la tarea "PC-1" se han pedido 2 veces
    Y se envió una sola petición para observar la tarea "PC-1"

  Escenario: Si no se pudieron cargar los observadores, se puede reintentar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la tarea "PC-1" tiene estos observadores:
      | usuario |
      | lucia.m |
    Y que el servidor falla una vez al dar los observadores de una tarea
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces el panel avisa de que no se pudieron cargar los observadores
    Cuando pulsa «Reintentar» en el aviso de los observadores
    Entonces los observadores de la tarea "PC-1" se han pedido 2 veces
    Y los comentarios se han pedido una sola vez
    Y el panel muestra «1 observando»

  Escenario: El historial se pide al abrir su pestaña, no al abrir el panel
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la tarea "PC-1" tiene estas entradas de historial:
      | tipo    | actor   | título                 |
      | created | lucia.m | Publicar la aplicación |
    Y que el servidor tarda en responder al historial
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces el historial de la tarea "PC-1" no se ha pedido
    Y la pestaña «Comentarios» está seleccionada
    Cuando abre la pestaña «Historial»
    Entonces el panel muestra «Cargando historial…»
    Cuando el servidor termina de responder al historial
    Entonces se pide el historial de la tarea "PC-1"
    Y el panel muestra «lucia.m creó la tarea»

  Escenario: Cada entrada del historial muestra su frase y sus valores
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la tarea "PC-1" tiene estas entradas de historial:
      | tipo          | actor   | campo      | antes                 | después             | origen    | destino  |
      | created       | lucia.m |            |                       |                      |           |          |
      | field_changed | lucia.m | title      | Publicar la aplicación | Publicar la versión |           |          |
      | field_changed | lucia.m | description | null                  | null                 |           |          |
      | field_changed | lucia.m | title       | Publicar la versión  | <img src=x onerror=alert(1)> |           |          |
      | field_changed | lucia.m | assignee   | cuenta-desconocida    | pedro.r              |           |          |
      | field_changed | lucia.m | priority   | null                  | high                 |           |          |
      | field_changed | lucia.m | parent     | PC-2                  | issue-no-visible     |           |          |
      | transitioned  | lucia.m |            |                       |                      | Por hacer | En curso |
      | commented     | sofia.g |            |                       |                      |           |          |
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y abre la pestaña «Historial»
    Entonces el panel muestra «lucia.m creó la tarea»
    Y el panel muestra «lucia.m cambió título: Publicar la aplicación → Publicar la versión»
    Y el texto visible del panel contiene literalmente «lucia.m cambió título: Publicar la versión → <img src=x onerror=alert(1)>»
    Y el panel muestra «lucia.m cambió la descripción»
    Y el panel no muestra ningún texto de descripción anterior o nuevo
    Y el panel muestra «lucia.m cambió asignado: Cuenta desconocida → pedro.r»
    Y el panel muestra «lucia.m cambió prioridad: (vacío) → Alta»
    Y el panel muestra «lucia.m cambió padre: PC-2 · Acceso a la aplicación → una tarea que ya no se ve»
    Y el panel muestra «lucia.m movió la tarea de Por hacer a En curso»
    Y el panel muestra «sofia.g comentó»

  Escenario: Al volver a abrir Historial se vuelve a pedir
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y abre la pestaña «Historial»
    Y vuelve a la pestaña «Comentarios»
    Y abre la pestaña «Historial»
    Entonces el historial de la tarea "PC-1" se ha pedido 2 veces

  Escenario: El error de carga del historial permite reintentar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar el historial de una tarea
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y abre la pestaña «Historial»
    Entonces el panel avisa de que no se pudo cargar el historial
    Cuando pulsa «Reintentar» en el aviso del historial
    Entonces el historial de la tarea "PC-1" se ha pedido 2 veces
    Y el panel muestra «lucia.m creó la tarea»

  Escenario: Con el historial abierto, mover la tarea vuelve a pedirlo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y abre la pestaña «Historial»
    Y elige el estado "En curso" en el panel
    Entonces el historial de la tarea "PC-1" se ha pedido 2 veces

  Escenario: El historial largo se carga por páginas con «Cargar más»
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la tarea "PC-1" tiene 60 comentarios en su historial
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y abre la pestaña «Historial»
    Entonces el panel muestra 50 entradas del historial
    Y el panel ofrece «Cargar más»
    Cuando pulsa «Cargar más»
    Entonces la siguiente página se pidió después de la última entrada cargada
    Y el panel muestra 60 entradas del historial
    Y el panel no ofrece «Cargar más»

  Escenario: Si falla la página siguiente, se conserva lo cargado y se puede reintentar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la tarea "PC-1" tiene 60 comentarios en su historial
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y abre la pestaña «Historial»
    Y el servidor falla una vez al dar el historial de una tarea
    Y pulsa «Cargar más»
    Entonces el panel avisa de que no se pudo cargar más historial y conserva lo cargado
    Cuando pulsa «Cargar más»
    Entonces el panel muestra 60 entradas del historial

  Escenario: El historial vacío muestra el texto previsto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el historial de la tarea "PC-1" está vacío
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y abre la pestaña «Historial»
    Entonces el panel muestra «Todavía no hay cambios.»

  Escenario: Si observar devuelve not_allowed, se cierra el panel y se relee el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente petición de observar con "not_allowed"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Observar»
    Entonces el panel de la tarea está cerrado
    Y el proyecto se ha pedido 2 veces

  Escenario: Si el historial ya no está disponible, se cierra el panel y se leen las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente historial con "issue_not_found"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y abre la pestaña «Historial»
    Entonces el panel de la tarea está cerrado
    Y las tareas se han pedido 2 veces

  Escenario: Si el proyecto ya no está disponible, se muestra que ya no se ve
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente petición de observar con "project_not_found"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Observar»
    Entonces se muestra que el proyecto ya no se ve

  Escenario: Quien solo lee también puede observar desde el panel
    Dado que "sofia.g" ya inició sesión en el navegador
    Y que la tarea "PC-1" no tiene observadores
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces el panel muestra el conmutador «Observar» con aria-pressed="false"
    Cuando pulsa «Observar»
    Y el servidor responde 204 a la petición de observar
    Entonces se pide observar la tarea "PC-1" como "sofia.g"

  Escenario: Si la cuenta va muy rápido al observar, el panel lo avisa y no reenvía
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente petición de observar con "too_many_requests"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Observar»
    Entonces el panel avisa de que va muy rápido al observar
    Y se pidió observar una sola vez

  Escenario: Si la cuenta va muy rápido al comentar, el texto se queda en la caja
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente comentario con "too_many_requests"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y escribe el comentario "Revisado"
    Y pulsa «Comentar»
    Entonces el panel avisa de que va muy rápido al comentar y conserva "Revisado"
