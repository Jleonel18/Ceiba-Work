# language: es
@E6-1 @E13-3
Característica: API para crear y editar sprints
  Como miembro del proyecto
  quiero consultar y gestionar los sprints de mi proyecto mediante la API.

  Las rutas cuelgan de `/organizations/{org}/projects/{project}/sprints`.
  Crear y editar piden `ManagePlanning`; listar pide `ViewProject`. La API
  devuelve códigos estables y un sprint con fechas civiles o `null`.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-26T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "read_only"

  Escenario: Un miembro crea un sprint y recibe el objeto completo
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "member"
    Cuando "sara" crea en el proyecto "APP" un sprint con el cuerpo {"name":"  Sprint 1  ","goal":"Entregar acceso","start_date":"2026-12-01","end_date":"2026-12-14"}
    Entonces el servidor responde 201
    Y el sprint de la respuesta tiene todos los campos previstos
    Y el sprint de la respuesta tiene el nombre "Sprint 1" y el objetivo "Entregar acceso"
    Y el sprint de la respuesta tiene las fechas "2026-12-01" y "2026-12-14"
    Y el sprint de la respuesta tiene el estado "planned" y revisión 1

  Escenario: Crear admite campos opcionales nulos
    Cuando "luis" crea en el proyecto "APP" un sprint con el cuerpo {"name":"Sprint sin fechas","goal":"  ","start_date":null,"end_date":null}
    Entonces el servidor responde 201
    Y el sprint de la respuesta tiene objetivo, inicio y fin "null"

  Escenario: Listar sprints devuelve el JSON del listado
    Dado que el proyecto "APP" tiene un sprint planificado llamado "Sprint 1" con inicio "2026-12-01" y fin "2026-12-14"
    Cuando "sara" lista los sprints del proyecto "APP"
    Entonces el servidor responde 200 con el objeto "sprints"
    Y el primer sprint tiene todos los campos previstos
    Y el estado del primer sprint está en "snake_case"

  Escenario: Un miembro edita y recibe el sprint guardado
    Dado que "luis" cambió el papel de "sara" en el proyecto "APP" a "member"
    Y que "sara" creó en el proyecto "APP" el sprint "Sprint 1" en la revisión 1
    Cuando "sara" edita el sprint en el proyecto "APP" con el cuerpo {"revision":1,"name":"Sprint de acceso","goal":"Primera entrega","start_date":"2026-12-01","end_date":"2026-12-14"}
    Entonces el servidor responde 200
    Y el sprint de la respuesta tiene el nombre "Sprint de acceso" y revisión 2
    Y el sprint de la respuesta tiene el estado "planned"

  Escenario: Un cuerpo mal formado se rechaza
    Cuando "luis" envía un cuerpo JSON mal formado para crear un sprint en el proyecto "APP"
    Entonces el servidor responde 400 con el error "malformed_request"

  Esquema del escenario: Las validaciones del sprint tienen códigos propios
    Cuando "luis" crea en el proyecto "APP" un sprint con el cuerpo <cuerpo>
    Entonces el servidor responde 422 con el error "<código>"

    Ejemplos:
      | cuerpo                                                                                          | código                |
      | {"name":"   "}                                                                                | sprint_name_missing   |
      | {"name":"<65 caracteres>"}                                                                    | sprint_name_too_long  |
      | {"name":"Sprint","goal":"<1001 caracteres>"}                                               | sprint_goal_too_long  |
      | {"name":"Sprint","start_date":"2026-12-15","end_date":"2026-12-14"}                    | sprint_dates_reversed |
      | {"name":"Sprint","start_date":"31/12/2026"}                                                 | sprint_date_malformed |
      | {"name":"Sprint","start_date":"+026-+1-+5"}                                                 | sprint_date_malformed |
      | {"name":"Spr\\u0000int"}                                                                      | sprint_name_invalid_character |
      | {"name":"Sprint","goal":"a\\u0000b"}                                                          | sprint_goal_invalid_character |

  Escenario: Quien solo lee puede listar, pero no crear
    Cuando "sara" crea en el proyecto "APP" un sprint con el cuerpo {"name":"Sprint"}
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" lista los sprints del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Una edición con revisión vieja responde cambió mientras tanto
    Dado que "luis" creó en el proyecto "APP" el sprint "Sprint 1" en la revisión 1
    Y que el sprint ya se editó y quedó en la revisión 2
    Cuando "luis" edita el sprint en el proyecto "APP" con la revisión 1
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: Un sprint cerrado no se puede editar
    Dado que el proyecto "APP" tiene un sprint cerrado llamado "Sprint cerrado"
    Cuando "luis" edita el sprint cerrado en el proyecto "APP"
    Entonces el servidor responde 409 con el error "sprint_closed"

  Escenario: Un sprint de otro proyecto no se encuentra
    Dado que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que "luis" creó en el proyecto "WEB" el sprint "Sprint WEB"
    Cuando "luis" edita en el proyecto "APP" el sprint de "WEB"
    Entonces el servidor responde 404 con el error "sprint_not_found"

  Escenario: Un identificador de sprint que no es UUID no se encuentra
    Cuando "luis" edita en el proyecto "APP" el sprint con identificador "no-es-uuid"
    Entonces el servidor responde 404 con el error "sprint_not_found"
