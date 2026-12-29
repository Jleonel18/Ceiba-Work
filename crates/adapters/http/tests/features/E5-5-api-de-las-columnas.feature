# language: es
@E5-5 @E13-3
Característica: Configurar las columnas del tablero desde el navegador
  Como admin del proyecto
  quiero configurar las columnas del tablero desde el navegador.

  `PUT /organizations/{org}/projects/{project}/workflow/columns` recibe todas
  las columnas a la vez, cada una con sus estados y, si tiene varios, su
  nombre (D98), y en `from` las que se leyeron: si ya son otras, no guarda
  nada. Responde con el flujo como quedó guardado. Al mover una tarea,
  `neighbour_status` dice en qué estado se ve la vecina.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-19T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió al flujo del proyecto "APP" el estado "En revisión" en el grupo "in_progress"

  Escenario: El admin junta dos estados y recibe el flujo guardado
    Cuando "luis" configura así las columnas del proyecto "APP":
      | columna    | estados               |
      |            | Por hacer             |
      | Desarrollo | En curso, En revisión |
      |            | Hecho                 |
    Entonces el servidor responde 200
    Y la respuesta trae un tablero "sprint" con las columnas "Por hacer", "Desarrollo" y "Hecho"
    Y la respuesta no se puede guardar en caché

  Escenario: Un miembro ve las columnas configuradas
    Dado que "luis" configuró así las columnas del proyecto "APP":
      | columna    | estados               |
      |            | Hecho                 |
      | Desarrollo | En curso, En revisión |
      |            | Por hacer             |
    Cuando "sara" consulta el flujo del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae los estados "Hecho", "En curso", "En revisión" y "Por hacer"
    Y la respuesta trae un tablero "sprint" con las columnas "Hecho", "Desarrollo" y "Por hacer"

  Esquema del escenario: Unas columnas que no cumplen las reglas se rechazan con su código
    Cuando "luis" configura así las columnas del proyecto "APP":
      | columna  | estados   |
      |          | Por hacer |
      | <nombre> | <juntos>  |
      |          | <último>  |
    Entonces el servidor responde <estado> con el error "<error>"

    Ejemplos:
      | nombre                                    | juntos                | último | estado | error                   |
      |                                           | En curso, En revisión | Hecho  | 422    | column_name_missing     |
      | a123456789a123456789a123456789a123456789b | En curso, En revisión | Hecho  | 422    | column_name_too_long    |
      | Desarrollo                                | En curso, En revisión |        | 422    | column_without_statuses |
      | Desarrollo                                | En curso              | Hecho  | 422    | incomplete_status_order |

  Escenario: Guardar las columnas como ya estaban se rechaza
    Cuando "luis" configura así las columnas del proyecto "APP":
      | columna | estados     |
      |         | Por hacer   |
      |         | En curso    |
      |         | Hecho       |
      |         | En revisión |
    Entonces el servidor responde 409 con el error "columns_unchanged"

  Escenario: Unas columnas que otra persona cambió después de leerlas no se pisan
    Dado que "luis" configuró así las columnas del proyecto "APP":
      | columna    | estados               |
      |            | Por hacer             |
      | Desarrollo | En curso, En revisión |
      |            | Hecho                 |
    Cuando "luis" configura las columnas del proyecto "APP" a partir de las que leyó antes:
      | columna | estados             |
      | Inicio  | Por hacer, En curso |
      |         | En revisión         |
      |         | Hecho               |
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: Un orden que parte una columna se rechaza
    Dado que "luis" configuró así las columnas del proyecto "APP":
      | columna    | estados               |
      |            | Por hacer             |
      | Desarrollo | En curso, En revisión |
      |            | Hecho                 |
    Cuando "luis" ordena los estados del proyecto "APP" así: "En curso", "Por hacer", "En revisión", "Hecho"
    Entonces el servidor responde 422 con el error "column_split"

  Escenario: Quien no es admin del proyecto no configura las columnas
    Cuando "sara" configura así las columnas del proyecto "APP":
      | columna    | estados               |
      |            | Por hacer             |
      | Desarrollo | En curso, En revisión |
      |            | Hecho                 |
    Entonces el servidor responde 403 con el error "not_allowed"

  # --- Mover junto a una vecina de otro estado ---

  Escenario: La vecina puede verse en otro estado que el de destino
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Preparar la versión"
    Y que "sara" mueve en el proyecto "APP" la tarea "APP-2" con el cuerpo {"from": "<Por hacer>", "to": "<En curso>"}
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" con el cuerpo {"from": "<Por hacer>", "to": "<En revisión>", "after": "<APP-2>", "neighbour_status": "<En curso>"}
    Entonces el servidor responde 200
    Y la tarea "APP-1" del proyecto "APP" está en el estado "En revisión"

  Esquema del escenario: Una vecina que no está donde se dice se rechaza
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Preparar la versión"
    Cuando "sara" mueve en el proyecto "APP" la tarea "APP-1" con el cuerpo <cuerpo>
    Entonces el servidor responde <estado> con el error "<error>"

    Ejemplos:
      | cuerpo                                                                                      | estado | error             |
      | {"from": "<Por hacer>", "to": "<En curso>", "after": "<APP-2>"}                             | 409    | changed_meanwhile |
      | {"from": "<Por hacer>", "to": "<En curso>", "after": "<APP-2>", "neighbour_status": "otro"} | 409    | changed_meanwhile |
      | {"from": "<Por hacer>", "to": "<En curso>", "neighbour_status": "<Por hacer>"}              | 400    | malformed_request |

  Escenario: Quien solo lee recibe not_allowed aunque el estado de la vecina no sea un UUID
    Dado que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "luis" añadió a "ana" al proyecto "APP" con el papel "read_only"
    Cuando "ana" mueve en el proyecto "APP" la tarea "APP-1" con el cuerpo {"from": "<Por hacer>", "to": "<En curso>", "after": "<APP-1>", "neighbour_status": "otro"}
    Entonces el servidor responde 403 con el error "not_allowed"
