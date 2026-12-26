# language: es
@E8-2 @E13-3
Característica: API de filtros guardados
  Como miembro del proyecto
  quiero guardar, compartir, editar y borrar filtros mediante la API.

  Las rutas cuelgan de `/organizations/{org}/projects/{project}/filters`. Un
  filtro es privado salvo que se comparta; para quien no lo ve, no existe.
  El idioma pedido (`es` o `en`) solo cambia las palabras de la consulta.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-24T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"

  Escenario: Guardar un filtro devuelve el filtro completo
    Cuando "luis" guarda en el proyecto "APP" un filtro con el cuerpo {"name":" Errores ","query":"tipo = error","columns":["key","title"],"shared":false}
    Entonces el servidor responde 201
    Y la respuesta no se puede guardar en caché
    Y el filtro de la respuesta tiene {"name":"Errores","query":"tipo = error","columns":["key","title"],"shared":false,"revision":1,"owner_id":"<luis>"}

  Escenario: Sin columnas ni compartir es privado y con las columnas de siempre
    Cuando "luis" guarda en el proyecto "APP" un filtro con el cuerpo {"name":"Todo","query":""}
    Entonces el servidor responde 201
    Y el filtro de la respuesta tiene {"columns":["key","type","title","status","assignee","priority","due"],"shared":false}

  Escenario: La lista trae los propios y los compartidos en el idioma pedido
    Dado que "luis" guardó en el proyecto "APP" el filtro "Suyo" con la consulta «tipo = error»
    Y que "sara" guardó en el proyecto "APP" el filtro "De todos" compartido con la consulta «tipo = error»
    Y que "sara" guardó en el proyecto "APP" el filtro "Secreto" con la consulta «tipo = error»
    Cuando "luis" lista los filtros del proyecto "APP" en "en"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la lista trae los filtros "De todos" y "Suyo"
    Y los filtros de la lista tienen la consulta «type = bug»

  Escenario: Editar un filtro
    Dado que "luis" guardó en el proyecto "APP" el filtro "Suyo" con la consulta «tipo = error»
    Cuando "luis" edita en el proyecto "APP" el filtro "Suyo" con el cuerpo {"name":"Mío","query":"tipo = tarea","shared":true,"revision":1}
    Entonces el servidor responde 200
    Y el filtro de la respuesta tiene {"name":"Mío","query":"tipo = tarea","shared":true,"revision":2}

  Escenario: Editar sobre una revisión anterior
    Dado que "luis" guardó en el proyecto "APP" el filtro "Suyo" con la consulta «tipo = error»
    Y que "luis" editó en el proyecto "APP" el filtro "Suyo" con el cuerpo {"name":"Mío","query":"","shared":false,"revision":1}
    Cuando "luis" edita en el proyecto "APP" el filtro "Suyo" con el cuerpo {"name":"Otro","query":"","shared":false,"revision":1}
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: Borrar un filtro
    Dado que "luis" guardó en el proyecto "APP" el filtro "Suyo" con la consulta «tipo = error»
    Cuando "luis" borra en el proyecto "APP" el filtro "Suyo"
    Entonces el servidor responde 204
    Y "luis" no tiene filtros en el proyecto "APP"

  Escenario: El privado de otra persona no existe
    Dado que "sara" guardó en el proyecto "APP" el filtro "Secreto" con la consulta «tipo = error»
    Cuando "luis" borra en el proyecto "APP" el filtro "Secreto"
    Entonces el servidor responde 404 con el error "filter_not_found"

  Escenario: Un identificador que no es de ningún filtro
    Cuando "luis" borra en el proyecto "APP" el filtro con identificador "nada"
    Entonces el servidor responde 404 con el error "filter_not_found"

  Escenario: Quien solo lee guarda en privado y no comparte
    Dado que "luis" añadió a "ana" al proyecto "APP" con el papel "read_only"
    Cuando "ana" guarda en el proyecto "APP" un filtro con el cuerpo {"name":"Mío","query":"","shared":true}
    Entonces el servidor responde 403 con el error "not_allowed"

  Esquema del escenario: Un filtro que no vale
    Cuando "luis" guarda en el proyecto "APP" un filtro con el cuerpo <cuerpo>
    Entonces el servidor responde <estado> con el error "<código>"

    Ejemplos:
      | cuerpo                                                                                  | estado | código                        |
      | {"name":"  ","query":""}                                                                | 422    | filter_name_missing           |
      | {"name":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","query":""} | 422    | filter_name_too_long          |
      | {"name":"a\\u0007","query":""}                                                          | 422    | filter_name_invalid_character |
      | {"name":"a","query":"","columns":[]}                                                    | 422    | filter_columns_invalid        |
      | {"name":"a","query":"","columns":["nada"]}                                              | 422    | filter_columns_invalid        |
      | {"query":""}                                                                            | 400    | malformed_request             |
      | {"name":"a"}                                                                            | 400    | malformed_request             |

  Escenario: Un filtro con una consulta que no se entiende
    Cuando "luis" guarda en el proyecto "APP" un filtro con el cuerpo {"name":"a","query":"nada = 1"}
    Entonces el servidor responde 422 con el error de consulta "query_unknown_field"
    Y el problema dice la posición 0 y el término "nada"

  Escenario: No se guardan más de cien filtros por persona
    Dado que "luis" guardó 100 filtros en el proyecto "APP"
    Cuando "luis" guarda en el proyecto "APP" un filtro con el cuerpo {"name":"Uno más","query":""}
    Entonces el servidor responde 409 con el error "too_many_filters"

  Escenario: Un idioma desconocido
    Cuando "luis" pide en el proyecto "APP" los filtros "?language=fr"
    Entonces el servidor responde 400 con el error "malformed_request"

  Escenario: Quien no es del proyecto no lo encuentra
    Cuando "ana" lista los filtros del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Sin sesión no hay filtros
    Cuando alguien sin sesión lista los filtros del proyecto "APP"
    Entonces el servidor responde 401 con el error "invalid_session"
