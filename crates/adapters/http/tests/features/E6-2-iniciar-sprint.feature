# language: es
@E6-2 @E13-3
Característica: Iniciar un sprint mediante la API
  Como miembro del proyecto
  quiero iniciar un sprint planificado por HTTP.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-26T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "read_only"

  Escenario: Iniciar devuelve el sprint activo y no almacena la respuesta
    Dado que el proyecto "APP" tiene un sprint planificado llamado "Sprint 1" con inicio "2026-12-01" y fin "2026-12-14"
    Cuando "luis" inicia el sprint "Sprint 1" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 200
    Y el sprint de la respuesta tiene el estado "active" y revisión 2
    Y la respuesta no se puede guardar en caché

  Escenario: Un sprint activo no se puede iniciar de nuevo
    Dado que el proyecto "APP" tiene el sprint activo "Sprint activo" con fechas
    Cuando "luis" inicia el sprint "Sprint activo" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 409 con el error "sprint_already_active"

  Escenario: Otro sprint activo impide iniciar el segundo
    Dado que el proyecto "APP" tiene el sprint activo "Sprint activo" con fechas
    Y que el proyecto "APP" tiene un sprint planificado llamado "Sprint planificado" con inicio "2026-12-15" y fin "2026-12-28"
    Cuando "luis" inicia el sprint "Sprint planificado" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 409 con el error "another_sprint_active"

  Escenario: Sin fecha de inicio no se puede iniciar
    Dado que "luis" creó en el proyecto "APP" el sprint "Sprint sin fecha"
    Cuando "luis" inicia el sprint "Sprint sin fecha" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 422 con el error "sprint_dates_required"

  Escenario: Editar un sprint activo quitando fechas se rechaza
    Dado que el proyecto "APP" tiene el sprint activo "Sprint 1" con fechas
    Cuando "luis" edita el sprint activo en el proyecto "APP" con fechas ausentes
    Entonces el servidor responde 422 con el error "sprint_dates_required"

  Escenario: Una revisión antigua responde cambió mientras tanto
    Dado que "luis" creó en el proyecto "APP" el sprint "Sprint 1"
    Y que el sprint ya se editó y quedó en la revisión 2
    Cuando "luis" inicia el sprint "Sprint 1" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  Escenario: Quien solo lee no puede iniciar
    Dado que "luis" creó en el proyecto "APP" el sprint "Sprint 1"
    Cuando "sara" inicia el sprint "Sprint 1" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Quien no es miembro no encuentra el proyecto
    Dado que "luis" creó en el proyecto "APP" el sprint "Sprint 1"
    Cuando "ana" inicia el sprint "Sprint 1" en el proyecto "APP" con revisión 1
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Un sprint de otro proyecto no se encuentra
    Dado que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que "luis" creó en el proyecto "WEB" el sprint "Sprint WEB"
    Cuando "luis" inicia en el proyecto "APP" el sprint de "WEB" con revisión 1
    Entonces el servidor responde 404 con el error "sprint_not_found"

  Escenario: Un identificador de sprint que no es UUID no se encuentra
    Cuando "luis" inicia en el proyecto "APP" el sprint con identificador "no-es-uuid"
    Entonces el servidor responde 404 con el error "sprint_not_found"

  Escenario: Falta la revisión en el cuerpo
    Dado que "luis" creó en el proyecto "APP" el sprint "Sprint 1"
    Cuando "luis" inicia el sprint "Sprint 1" en el proyecto "APP" sin enviar revisión
    Entonces el servidor responde 400 con el error "malformed_request"