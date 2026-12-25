# language: es
@E8-5 @E13-3
Característica: API para exportar e importar CSV
  Como miembro del proyecto
  quiero descargar las tareas en un archivo CSV y crear tareas desde otro.

  `GET /organizations/{org}/projects/{project}/export?q=&language=&separator=`
  descarga `<CLAVE>.csv` con las tareas de la consulta; `separator` es `comma`
  (si no se dice) o `semicolon`. `POST .../import?apply=&create_statuses=`
  lleva el archivo como cuerpo, de 5 MiB como máximo: con `apply=false` (si no
  se dice) solo mira qué pasaría y con `apply=true` crea. Las reglas viven en
  los casos de uso; aquí se comprueba la forma de lo que entra y sale.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-24T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "epic" con el título "Acceso"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "bug" con el título "=1+1; no es una fórmula"
    Y que "luis" creó en el proyecto "APP" el sprint "Sprint 1"
    Y que "luis" creó en el proyecto "APP" la versión "1.0"

  # --- Exportar ---

  Escenario: Se descarga un archivo con todas las tareas
    Cuando "sara" exporta el proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta es la descarga del archivo "APP.csv"
    Y la primera línea del archivo es «Clave,Tipo,Título,Descripción,Estado,Grupo del estado,Asignado,Creador,Prioridad,Puntos,Etiquetas,Sprint,Versión,Padre,Fecha de inicio,Fecha de vencimiento,Creada,Actualizada»
    Y el archivo tiene una línea que empieza por «APP-1,Épica,Acceso,,Por hacer,Por hacer,,sara,»
    # Lo que una hoja de cálculo ejecutaría lleva una comilla delante.
    Y el archivo tiene una línea que empieza por «APP-2,Error,"'=1+1; no es una fórmula",»
    Y el archivo tiene 2 tareas

  Escenario: En inglés, con punto y coma y solo lo que se busca
    Cuando "luis" exporta el proyecto "APP" con "?q=tipo%20%3D%20%C3%A9pica&language=en&separator=semicolon"
    Entonces el servidor responde 200
    Y la primera línea del archivo es «Key;Type;Title;Description;Status;Status group;Assignee;Reporter;Priority;Points;Labels;Sprint;Version;Parent;Start date;Due date;Created;Updated»
    Y el archivo tiene una línea que empieza por «APP-1;Epic;Acceso;;Por hacer;To do;;sara;»
    Y el archivo tiene 1 tareas

  Escenario: Una consulta con un error no descarga nada
    Cuando "luis" exporta el proyecto "APP" con "?q=nada%20%3D%201"
    Entonces el servidor responde 422 con el error de consulta "query_unknown_field"
    Y el problema dice la posición 0 y el término "nada"
    Cuando "luis" exporta el proyecto "APP" con "?q=sprint%20%3D%20%22Sprint%209%22"
    Entonces el servidor responde 422 con el error de consulta "query_unknown_value"

  Esquema del escenario: Un parámetro que no se entiende
    Cuando "luis" exporta el proyecto "APP" con "<resto>"
    Entonces el servidor responde 400 con el error "malformed_request"

    Ejemplos:
      | resto          |
      | ?language=fr   |
      | ?separator=tab |
      | ?separator=    |
      | ?q=%FF         |

  # --- Mirar e importar ---

  Escenario: Mirar dice qué pasaría y no crea nada
    Cuando "luis" mira en el proyecto "APP" el archivo
      """
      Summary,Status,Assignee,Sprint,Fix Version/s,Watchers
      Uno,Revisión,pedro,Sprint 9,9.9,x
      Dos,En curso,sara,Sprint 1,1.0,y
      ,Por hacer,,,,z
      """
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la importación responde
      """
      {"rows": 3, "ready": 2, "missing_statuses": ["Revisión"], "can_create_statuses": true,
       "unknown_people": ["pedro"], "unknown_sprints": ["Sprint 9"], "unknown_versions": ["9.9"],
       "ignored_columns": ["Watchers"], "problems": [{"row": 4, "code": "issue_title_missing"}]}
      """
    Y el proyecto "APP" sigue con 2 tareas
    Y el flujo de "APP" queda con los estados "Por hacer, En curso, Hecho"

  Escenario: Mirar dice si los estados que faltan se pueden crear
    Cuando "sara" mira en el proyecto "APP" el archivo
      """
      Summary,Status
      Uno,Revisión
      """
    Entonces la importación responde
      """
      {"rows": 1, "ready": 1, "missing_statuses": ["Revisión"], "can_create_statuses": false,
       "unknown_people": [], "unknown_sprints": [], "unknown_versions": [],
       "ignored_columns": [], "problems": []}
      """

  Escenario: Importar crea las tareas y dice las filas que no
    Cuando "sara" importa en el proyecto "APP" el archivo
      """
      Summary,Issue Type,Status,Assignee,Priority,Story Points,Labels,Sprint,Fix Version/s,Due date,Parent,Description
      Uno,Story,En curso,luis,High,3,web,Sprint 1,1.0,2026-12-31,APP-1,"Con ñ, y coma"
      ,Story,,,,,,,,,,
      Dos,Sub-task,,,,,,,,,NO-9,
      """
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la importación responde
      """
      {"created": 1, "failed": [{"row": 3, "code": "issue_title_missing", "created": false},
                                {"row": 4, "code": "parent_not_found", "created": false}]}
      """
    Y el proyecto "APP" sigue con 3 tareas
    Cuando "luis" exporta el proyecto "APP" con "?language=en"
    Entonces el archivo tiene una línea que empieza por «APP-3,Story,Uno,"Con ñ, y coma",En curso,In progress,luis,sara,High,3,web,Sprint 1,1.0,APP-1,,2026-12-31,»

  Escenario: Quien configura el proyecto crea los estados que faltan
    Cuando "luis" importa en el proyecto "APP" el archivo creando los estados que faltan
      """
      Summary,Status,Status Category
      Uno,Revisión,In Progress
      """
    Entonces el servidor responde 200
    Y la importación responde
      """
      {"created": 1, "failed": []}
      """
    Y el flujo de "APP" queda con los estados "Por hacer, En curso, Hecho, Revisión"

  Escenario: Sin permiso para crear estados no se crea nada
    Cuando "sara" importa en el proyecto "APP" el archivo creando los estados que faltan
      """
      Summary,Status
      Uno,Revisión
      """
    Entonces el servidor responde 403 con el error "not_allowed"
    Y el proyecto "APP" sigue con 2 tareas
    Y el flujo de "APP" queda con los estados "Por hacer, En curso, Hecho"

  Escenario: Lo que se exporta se puede volver a importar y crea copias
    Cuando "luis" exporta el proyecto "APP"
    Y "luis" importa en el proyecto "APP" lo descargado
    Entonces la importación responde
      """
      {"created": 2, "failed": []}
      """
    Y el proyecto "APP" sigue con 4 tareas

  # --- Lo que no se puede leer ---

  Esquema del escenario: Un archivo que no se puede leer dice por qué
    Cuando "luis" <verbo> en el proyecto "APP" un archivo <archivo>
    Entonces el servidor responde 422 con el error "<código>"
    Y el proyecto "APP" sigue con 2 tareas

    Ejemplos:
      | verbo   | archivo                 | código              |
      | mira    | vacío                   | csv_empty           |
      | importa | vacío                   | csv_empty           |
      | mira    | que no es UTF-8         | csv_unreadable      |
      | importa | con comillas sin cerrar | csv_unreadable      |
      | importa | sin columna de título   | csv_no_title_column |
      | mira    | de 501 filas            | csv_too_many_rows   |
      | importa | de 501 filas            | csv_too_many_rows   |

  Escenario: Caben 5 MiB justos
    Cuando "luis" mira en el proyecto "APP" un archivo de 5 MiB justos
    Entonces el servidor responde 200

  Esquema del escenario: Más de 5 MiB no caben, lo diga o no la petición
    Cuando "luis" <verbo> en el proyecto "APP" un archivo de 5 MiB y un byte <cómo>
    Entonces el servidor responde 413 con el error "payload_too_large"
    Y el proyecto "APP" sigue con 2 tareas

    Ejemplos:
      | verbo   | cómo                |
      | mira    | diciendo su tamaño  |
      | importa | diciendo su tamaño  |
      | mira    | sin decir su tamaño |
      | importa | sin decir su tamaño |

  Esquema del escenario: Un parámetro de la importación que no se entiende
    Cuando "luis" pide en el proyecto "APP" la importación "<resto>"
    Entonces el servidor responde 400 con el error "malformed_request"
    Y el proyecto "APP" sigue con 2 tareas

    Ejemplos:
      | resto                                |
      | ?apply=si                            |
      | ?apply=                              |
      | ?apply=true&create_statuses=1        |
      | ?create_statuses=yes                 |

  # --- El límite de escrituras (D51) ---

  Escenario: Importar gasta una escritura por cada 10 filas
    Dado que el servidor permite 3 escrituras por minuto por cuenta
    # Una ventana nueva: las escrituras de los antecedentes ya cuentan.
    Y que el reloj del servidor marca "2026-12-24T16:00:00Z"
    Cuando "luis" importa en el proyecto "APP" un archivo de 30 filas
    Entonces el servidor responde 200
    Y el proyecto "APP" sigue con 32 tareas
    Dado que el reloj del servidor marca "2026-12-24T17:00:00Z"
    Cuando "luis" importa en el proyecto "APP" un archivo de 31 filas
    Entonces el servidor responde 429 con el error "too_many_requests"
    Y la respuesta pide reintentar en 60 segundos
    Y el proyecto "APP" sigue con 32 tareas

  Escenario: Mirar un archivo grande gasta una sola escritura
    Dado que el servidor permite 3 escrituras por minuto por cuenta
    Y que el reloj del servidor marca "2026-12-24T16:00:00Z"
    Cuando "luis" mira en el proyecto "APP" un archivo de 31 filas
    Y "luis" mira en el proyecto "APP" un archivo de 31 filas
    Y "luis" mira en el proyecto "APP" un archivo de 31 filas
    Entonces el servidor responde 200

  Escenario: Quien no puede importar lo sabe antes de gastar por las filas
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Y que el servidor permite 3 escrituras por minuto por cuenta
    Y que el reloj del servidor marca "2026-12-24T16:00:00Z"
    Cuando "sara" importa en el proyecto "APP" un archivo de 31 filas
    Entonces el servidor responde 403 con el error "not_allowed"

  # --- Permisos ---

  Escenario: Quien solo lee exporta pero no importa
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" exporta el proyecto "APP"
    Entonces el servidor responde 200
    Cuando "sara" mira en el proyecto "APP" el archivo
      """
      Summary
      Uno
      """
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "sara" importa en el proyecto "APP" el archivo
      """
      Summary
      Uno
      """
    Entonces el servidor responde 403 con el error "not_allowed"
    Y el proyecto "APP" sigue con 2 tareas

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" exporta el proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"
    Cuando "ana" importa en el proyecto "APP" el archivo
      """
      Summary
      Uno
      """
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Sin sesión no se exporta ni se importa
    Cuando alguien sin sesión exporta el proyecto "APP"
    Entonces el servidor responde 401 con el error "invalid_session"
    Cuando alguien sin sesión importa en el proyecto "APP" un archivo
    Entonces el servidor responde 401 con el error "invalid_session"
