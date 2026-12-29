# language: es
@E10-2 @E13-3
Característica: Actividad del proyecto por HTTP
  Como miembro del proyecto
  quiero leer lo que ha pasado en él, también desde un programa.

  La ruta es `GET /organizations/{org}/projects/{project}/activity` (D96).
  Se pagina como el historial de una tarea (D50), con
  `?after=<event_id>&limit=<n>` y `next`, y responde con
  `Cache-Control: no-store`. Cada entrada lleva `kind`, `event_id`,
  `actor_id` y `occurred_at`; las de una tarea, además `issue_id` e
  `issue_number`. Pide `ViewProject`.

  Antecedentes:
    Dado un servidor recién instalado
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "read_only"
    Y que en el proyecto "APP" ha pasado una vez cada cosa que cuenta la actividad

  Escenario: Cada clase de entrada trae lo suyo, de lo más nuevo a lo más viejo
    Cuando "sara" consulta la actividad del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae estas entradas de actividad:
      | tipo                  | campos adicionales                                  |
      | version_released      | name                                                |
      | version_edited        | name                                                |
      | version_created       | name                                                |
      | sprint_closed         | name                                                |
      | sprint_started        | name                                                |
      | sprint_edited         | name                                                |
      | sprint_created        | name                                                |
      | issue_deleted         | issue_id, issue_number, title                       |
      | file_removed          | issue_id, issue_number, file_name                   |
      | file_attached         | issue_id, issue_number, file_name                   |
      | issue_commented       | issue_id, issue_number                              |
      | issue_moved           | issue_id, issue_number, from, to                    |
      | issue_changed         | issue_id, issue_number, field, old_value, new_value |
      | issue_created         | issue_id, issue_number, issue_type, title           |
      | board_mode_changed    | mode                                                |
      | status_removed        | name                                                |
      | status_regrouped      | name, group                                         |
      | status_renamed        | from, to                                            |
      | status_added          | name                                                |
      | member_removed        | account_id                                          |
      | member_role_changed   | account_id, role                                    |
      | member_added          | account_id, role                                    |
      | project_rules_changed |                                                     |
      | project_edited        |                                                     |
      | project_created       |                                                     |
    Y cada entrada lleva event_id, actor_id y occurred_at en RFC 3339 y UTC
    Y la entrada de actividad "issue_created" trae "issue_type" con "bug"
    Y la entrada de actividad "status_regrouped" trae "group" con "in_progress"
    Y la entrada de actividad "board_mode_changed" trae "mode" con "kanban"
    Y la entrada de actividad "member_added" trae "role" con "read_only"

  Escenario: La actividad se lee por páginas
    Cuando "luis" consulta la actividad del proyecto "APP" de 20 en 20
    Entonces el servidor responde 200
    Y la respuesta trae 20 entradas de actividad y una página más
    Cuando "luis" pide la siguiente página de la actividad del proyecto "APP" de 20 en 20
    Entonces el servidor responde 200
    Y la respuesta trae 5 entradas de actividad y ninguna página más

  Esquema del escenario: Una página de actividad mal pedida es malformed_request
    Cuando "sara" consulta la actividad del proyecto "APP" con la consulta "<consulta>"
    Entonces el servidor responde 400 con el error "malformed_request"

    Ejemplos:
      | consulta         |
      | after=no-es-uuid |
      | limit=muchas     |

  Escenario: Quien no es miembro no encuentra la actividad del proyecto
    Cuando "ana" consulta la actividad del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Quien fue expulsado de la organización no ve la actividad
    Dado que "ana" expulsó a "sara" de "Ceiba"
    Cuando "sara" consulta la actividad del proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Sin sesión no se ve la actividad
    Cuando alguien sin sesión consulta la actividad del proyecto "APP"
    Entonces el servidor responde 401 con el error "invalid_session"
