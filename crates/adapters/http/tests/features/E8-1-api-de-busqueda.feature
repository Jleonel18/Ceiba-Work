# language: es
@E8-1 @E13-3
Característica: API de búsqueda de tareas
  Como miembro del proyecto
  quiero buscar tareas con una consulta mediante la API.

  `GET /organizations/{org}/projects/{project}/search?q=&language=` pide
  `ViewProject` y devuelve los identificadores de las tareas, en orden, y la
  consulta escrita en el idioma pedido (`es` si no se dice, o `en`). Un error
  de la consulta es un 422 con su código y, cuando los hay, la posición
  (en caracteres, desde 0) y el término.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-24T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "read_only"
    Y que "luis" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Y que "luis" creó en el proyecto "APP" una tarea de tipo "bug" con el título "Corregir el botón añadido"

  Escenario: Quien solo lee busca y recibe los identificadores y la consulta
    Cuando "sara" busca en el proyecto "APP" la consulta «tipo = error»
    Entonces el servidor responde 200
    Y la búsqueda trae las tareas "APP-2"
    Y la búsqueda dice la consulta «tipo = error»
    Y la respuesta no se puede guardar en caché

  Escenario: La respuesta en inglés solo cambia las palabras
    Cuando "luis" busca en el proyecto "APP" la consulta «tipo = error» en "en"
    Entonces el servidor responde 200
    Y la búsqueda trae las tareas "APP-2"
    Y la búsqueda dice la consulta «type = bug»

  Escenario: Los acentos llegan codificados en la dirección
    Cuando "luis" pide en el proyecto "APP" la búsqueda "?q=t%C3%ADtulo%20~%20%22bot%C3%B3n%22"
    Entonces el servidor responde 200
    Y la búsqueda trae las tareas "APP-2"

  Escenario: Una consulta vacía trae todas las tareas
    Cuando "luis" pide en el proyecto "APP" la búsqueda ""
    Entonces el servidor responde 200
    Y la búsqueda trae las tareas "APP-1" y "APP-2"

  Esquema del escenario: Un idioma desconocido o una consulta mal codificada
    Cuando "luis" pide en el proyecto "APP" la búsqueda "<resto>"
    Entonces el servidor responde 400 con el error "malformed_request"

    Ejemplos:
      | resto             |
      | ?q=&language=fr   |
      | ?q=%FF            |

  Esquema del escenario: Cada error de la consulta dice su código, su posición y su término
    Cuando "luis" busca en el proyecto "APP" la consulta «<consulta>»
    Entonces el servidor responde 422 con el error de consulta "<código>"
    Y el problema dice la posición <posición> y el término "<término>"

    Ejemplos:
      | consulta                | código                     | posición | término |
      | puntos = 1 2            | query_unexpected           | 11       | 2       |
      | nada = 1                | query_unknown_field        | 0        | nada    |
      | título ~ "ñ" y nada = 1 | query_unknown_field        | 15       | nada    |
      | asignado = nadie()      | query_unknown_function     | 11       | nadie   |
      | prioridad = urgente     | query_unknown_word         | 12       | urgente |
      | titulo > 3              | query_operator_not_allowed | 7        | >       |
      | puntos > mucho          | query_invalid_value        | 9        | mucho   |

  Escenario: Un texto sin cerrar dice dónde empieza
    Cuando "luis" busca en el proyecto "APP" la consulta «titulo ~ "abc»
    Entonces el servidor responde 422 con el error de consulta "query_unclosed_text"
    Y el problema dice la posición 9 y no dice el término

  Escenario: Una consulta de más de 2000 caracteres
    Cuando "luis" busca en el proyecto "APP" una consulta de 2001 caracteres
    Entonces el servidor responde 422 con el error de consulta "query_too_long"

  Escenario: Una consulta con demasiadas condiciones
    Cuando "luis" busca en el proyecto "APP" una consulta de 101 condiciones
    Entonces el servidor responde 422 con el error de consulta "query_too_complex"

  Escenario: Un nombre que el proyecto no tiene dice el término y no la posición
    Cuando "luis" busca en el proyecto "APP" la consulta «sprint = "Sprint 9"»
    Entonces el servidor responde 422 con el error de consulta "query_unknown_value"
    Y el problema no dice la posición y dice el término "Sprint 9"

  Escenario: Quien no es del proyecto no lo encuentra
    Cuando "ana" busca en el proyecto "APP" la consulta «tipo = error»
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Sin sesión no se busca
    Cuando alguien sin sesión busca en el proyecto "APP" la consulta «tipo = error»
    Entonces el servidor responde 401 con el error "invalid_session"
