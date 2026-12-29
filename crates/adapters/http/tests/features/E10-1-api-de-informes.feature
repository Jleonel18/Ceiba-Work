# language: es
@E10-1 @E13-3
Característica: Informes del proyecto por HTTP
  Como miembro del proyecto
  quiero leer sus informes, también desde un programa.

  La ruta es `GET /organizations/{org}/projects/{project}/reports` (D97), con
  `?sprint=<id>` para el burndown de otro sprint que ya haya empezado.
  Responde con `Cache-Control: no-store` y pide `ViewProject`.

  Antecedentes:
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "read_only"

  Escenario: Los informes de un proyecto con un sprint cerrado y otro abierto
    Dado que en el proyecto "APP" se cerró el "Sprint 1" con una tarea de 5 puntos hecha y empezó el "Sprint 2" con otra sin puntos
    Cuando "sara" consulta los informes del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y los informes traen:
      | dónde                             | valor                      |
      | /sprints/0/name                   | "Sprint 2"                 |
      | /sprints/1/name                   | "Sprint 1"                 |
      | /burndown/name                    | "Sprint 2"                 |
      | /burndown/end_date                | "2027-01-22"               |
      | /burndown/closed_at               | null                       |
      | /burndown/steps/0/at              | "2026-12-29T13:00:00Z"     |
      | /burndown/steps/0/issues          | 1                          |
      | /burndown/steps/0/points          | 0                          |
      | /velocity/0/name                  | "Sprint 1"                 |
      | /velocity/0/committed/issues      | 1                          |
      | /velocity/0/committed/points      | 5                          |
      | /velocity/0/completed/issues      | 1                          |
      | /velocity/0/completed/points      | 5                          |
      | /velocity/1                       |                            |
      | /distribution/by_status/0/name    | "Por hacer"                |
      | /distribution/by_status/0/category | "to_do"                   |
      | /distribution/by_status/0/issues  | 1                          |
      | /distribution/by_status/1/category | "done"                    |
      | /distribution/by_status/1/issues  | 1                          |
      | /distribution/by_assignee/0/open  | 1                          |
      | /distribution/by_assignee/0/done  | 0                          |
      | /distribution/by_assignee/1/account_id | null                  |
      | /distribution/by_assignee/1/done  | 1                          |
      | /distribution/by_type/0/type      | "story"                    |
      | /distribution/by_type/0/done      | 1                          |
      | /distribution/by_type/1/type      | "bug"                      |
      | /distribution/by_type/1/open      | 1                          |
    Y la persona con más tareas sin terminar es "sara"

  Escenario: El burndown de otro sprint
    Dado que en el proyecto "APP" se cerró el "Sprint 1" con una tarea de 5 puntos hecha y empezó el "Sprint 2" con otra sin puntos
    Cuando "luis" consulta los informes del proyecto "APP" del "Sprint 1"
    Entonces el servidor responde 200
    Y los informes traen:
      | dónde                    | valor                      |
      | /burndown/name           | "Sprint 1"                 |
      | /burndown/closed_at      | "2026-12-29T12:00:00Z"     |
      | /burndown/steps/0/points | 5                          |
      | /burndown/steps/1/at     | "2026-12-29T11:00:00Z"     |
      | /burndown/steps/1/points | 0                          |

  Escenario: Un proyecto en el que no ha empezado ningún sprint
    Cuando "luis" consulta los informes del proyecto "APP"
    Entonces el servidor responde 200
    Y los informes traen:
      | dónde     | valor |
      | /burndown | null  |
      | /sprints  | []    |
      | /velocity | []    |

  Esquema del escenario: Un sprint mal pedido
    Cuando "luis" consulta los informes del proyecto "APP" con la consulta "<consulta>"
    Entonces el servidor responde <código> con el error "<error>"

    Ejemplos:
      | consulta                                    | código | error             |
      | sprint=no-es-uuid                           | 400    | malformed_request |
      | sprint=0193a9a0-0000-7000-8000-000000000001 | 404    | sprint_not_found  |

  Escenario: Quien no es miembro no encuentra los informes del proyecto
    Cuando "ana" consulta los informes del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Quien fue expulsado de la organización no ve los informes
    Dado que "ana" expulsó a "sara" de "Ceiba"
    Cuando "sara" consulta los informes del proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Sin sesión no se ven los informes
    Cuando alguien sin sesión consulta los informes del proyecto "APP"
    Entonces el servidor responde 401 con el error "invalid_session"
