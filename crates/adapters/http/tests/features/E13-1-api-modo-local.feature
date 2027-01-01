# language: es
@E13-1
Característica: La API dentro del escritorio, en modo local
  Como usuario sin servidor
  quiero trabajar en modo local, con los datos guardados en mi equipo,
  para usar el sistema sin instalar ni administrar un servidor.

  El escritorio ejecuta dentro la misma API que el servidor, sobre SQLite, y
  la ventana la alcanza por un protocolo propio de Tauri, sin puerto de red
  (D63). En modo local el adaptador no lee ninguna cookie: cada petición
  actúa como la cuenta local, y los casos de uso siguen comprobando sus
  permisos como en el servidor. Lo que no tiene sentido con una sola
  persona responde 404.

  Antecedentes:
    Dado una API en modo local recién instalada

  Escenario: Antes del primer arranque la API dice que está en modo local y sin abrir
    Cuando la aplicación consulta el estado del servidor
    Entonces el servidor responde 200
    Y la respuesta dice que el modo es "local"
    Y la respuesta dice que el espacio de trabajo no está abierto

  Escenario: Antes del primer arranque no se puede trabajar
    Cuando la aplicación consulta quién soy
    Entonces el servidor responde 401 con el error "invalid_session"

  Escenario: El primer arranque abre el espacio de trabajo sin email ni contraseña
    Cuando la aplicación abre el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Entonces el servidor responde 201
    Y la respuesta trae el identificador de la cuenta y el de la organización
    Y no se envía ninguna cookie de sesión

  Escenario: Después del primer arranque cada petición actúa como la cuenta local
    Dado que la aplicación abrió el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Cuando la aplicación consulta quién soy
    Entonces el servidor responde 200
    Y la respuesta dice que soy "ana", sin email
    Y la respuesta dice que soy owner de la organización "Mi trabajo"

  Escenario: El espacio de trabajo se abre una sola vez
    Dado que la aplicación abrió el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Cuando la aplicación abre el espacio de trabajo local como "luis" con la organización "Otra"
    Entonces el servidor responde 403 con el error "registration_closed"

  Escenario: Fundar una organización como en el servidor no existe en modo local
    Cuando "ana" funda la organización "Ceiba" desde el navegador
    Entonces el servidor responde 404 con el error "not_found"

  Esquema del escenario: Lo que no tiene sentido con una sola persona no existe en modo local
    Dado que la aplicación abrió el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Y que la aplicación creó el proyecto "Prueba local" con la clave "LOC"
    Cuando la aplicación pide "<petición>"
    Entonces el servidor responde 404 con el error "not_found"

    Ejemplos:
      | petición                                                          |
      | POST /accounts                                                    |
      | POST /sessions                                                    |
      | GET /sessions                                                     |
      | DELETE /sessions/current                                          |
      | PUT /account/password                                             |
      | POST /account/deactivation                                        |
      | POST /sessions/reactivation                                       |
      | POST /password-resets                                             |
      | POST /organizations/join                                          |
      | POST /account/organizations                                       |
      | GET /account/notifications                                        |
      | PUT /organizations/{org}/name                                     |
      | POST /organizations/{org}/departure                               |
      | GET /organizations/{org}/team-code                                |
      | POST /organizations/{org}/team-code                               |
      | GET /organizations/{org}/members                                  |
      | POST /organizations/{org}/members/ana/password-reset              |
      | POST /organizations/{org}/members/ana/expulsion                   |
      | PUT /organizations/{org}/members/ana/role                         |
      | GET /organizations/{org}/ownership-transfer                       |
      | POST /organizations/{org}/ownership-transfer                      |
      | DELETE /organizations/{org}/ownership-transfer/x                  |
      | POST /organizations/{org}/ownership-transfer/x/acceptance         |
      | POST /organizations/{org}/ownership-transfer/x/rejection          |
      | GET /organizations/{org}/administration/projects                  |
      | POST /organizations/{org}/administration/projects/{LOC}           |
      | POST /organizations/{org}/projects/join                           |
      | GET /organizations/{org}/projects/{LOC}/members                   |
      | GET /organizations/{org}/projects/{LOC}/code                      |
      | POST /mcp                                                         |
      | GET /organizations/{org}/access-tokens                            |
      | POST /organizations/{org}/access-tokens                           |

  Escenario: El recorrido del MVP funciona en modo local
    Dado que la aplicación abrió el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Cuando la aplicación crea el proyecto "Prueba local" con la clave "LOC"
    Entonces el servidor responde 201
    Cuando la aplicación crea en el proyecto "LOC" una tarea de tipo "story" con el título "Diseñar el tablero"
    Entonces el servidor responde 201
    Cuando la aplicación crea en el proyecto "LOC" una tarea de tipo "story" con el título "Guardar en SQLite"
    Entonces el servidor responde 201
    Cuando la aplicación crea en el proyecto "LOC" un sprint con el cuerpo {"name": "Sprint 1", "start_date": "2026-12-14", "end_date": "2026-12-25"}
    Entonces el servidor responde 201
    Cuando la aplicación crea en el proyecto "LOC" un sprint con el cuerpo {"name": "Sprint 2", "start_date": "2026-12-28", "end_date": "2027-01-08"}
    Entonces el servidor responde 201
    Cuando la aplicación planifica las tareas "LOC-1" y "LOC-2" en el sprint "Sprint 1"
    Y la aplicación inicia el sprint "Sprint 1"
    Entonces el servidor responde 200
    Cuando la aplicación mueve la tarea "LOC-1" al estado "Hecho"
    Entonces el servidor responde 200
    Cuando la aplicación cierra el sprint "Sprint 1" moviendo lo pendiente al sprint "Sprint 2"
    Entonces el servidor responde 200
    Y la tarea "LOC-1" sigue en el sprint "Sprint 1"
    Y la tarea "LOC-2" está en el sprint "Sprint 2"
    Y el historial de la tarea "LOC-1" lo firma "ana"
