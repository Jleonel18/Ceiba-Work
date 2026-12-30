# language: es
@E3-4
Característica: La API para administrar cualquier proyecto de la organización
  Como owner o admin desde el navegador
  quiero ver todos los proyectos de mi organización y entrar como admin
  para rescatar los que se queden sin admin (D104).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-30T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"

  Escenario: El owner ve todos los proyectos y entra en uno como admin
    Dado que "luis" añadió a "ana" al proyecto "WEB" con el papel "read_only"
    Cuando "ana" consulta los proyectos de la organización
    Entonces el servidor responde 200
    Y la respuesta trae estos proyectos de la organización:
      | clave | nombre           | miembros | admins | papel     |
      | APP   | Aplicación móvil | 1        | luis   |           |
      | WEB   | Web              | 2        | luis   | read_only |
    Cuando "ana" pasa a administrar el proyecto "APP"
    Entonces el servidor responde 201
    Y la respuesta trae el proyecto "Aplicación móvil" con la clave "APP", la plantilla "scrum" y el papel "admin"
    Y "ana" ve el proyecto "APP" entre los suyos con el papel "admin"
    Y "luis" ve el proyecto "APP" entre los suyos con el papel "admin"

  Escenario: Un admin de la organización también, y conserva el proyecto si deja de serlo
    Dado que "sara" es admin de la organización
    Cuando "sara" pasa a administrar el proyecto "APP"
    Entonces el servidor responde 201
    Cuando el navegador "ana" cambia el rol de "sara" a "member"
    Entonces el servidor responde 204
    Y "sara" ve el proyecto "APP" entre los suyos con el papel "admin"
    Cuando "sara" pasa a administrar el proyecto "WEB"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: A quien expulsan después de entrar no le sirve de nada
    Dado que "sara" es admin de la organización
    Cuando "sara" pasa a administrar el proyecto "APP"
    Entonces el servidor responde 201
    Cuando el navegador "ana" expulsa a "sara"
    Entonces "sara" abre el proyecto "APP" y el servidor responde 403 con el error "not_allowed"
    Cuando "sara" pasa a administrar el proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Quien no administra la organización no puede
    Cuando "sara" consulta los proyectos de la organización
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "sara" pasa a administrar el proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Quien ya es admin del proyecto recibe un conflicto
    Dado que "luis" añadió a "ana" al proyecto "APP" con el papel "admin"
    Cuando "ana" pasa a administrar el proyecto "APP"
    Entonces el servidor responde 409 con el error "already_project_admin"

  Escenario: Un proyecto que no existe no se encuentra
    Cuando "ana" pasa a administrar un proyecto que no existe
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Sin sesión no se ve ni se cambia nada
    Cuando un navegador sin sesión consulta los proyectos de la organización
    Entonces el servidor responde 401 con el error "invalid_session"
    Cuando un navegador sin sesión pasa a administrar el proyecto "APP"
    Entonces el servidor responde 401 con el error "invalid_session"
