# language: es
@E6-2
Característica: Iniciar un sprint planificado
  Como miembro del proyecto
  quiero iniciar un sprint planificado para comenzar el trabajo.

  Iniciar pide `ManagePlanning`, exige las dos fechas y cambia el estado a
  `Active` con una revisión nueva. No puede haber otro sprint activo en el
  mismo proyecto; los eventos no guardan el objetivo.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "ana" no es miembro del proyecto "PC"

  Escenario: Un miembro inicia un sprint planificado con fechas
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "Sprint 1", inicio "2026-12-01" y fin "2026-12-14"
    Y "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces el sprint está en estado "Active" y revisión 2
    Y se emite "SprintStarted" sin el objetivo

  Escenario: Un admin también puede iniciar un sprint
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "Sprint 1", inicio "2026-12-01" y fin "2026-12-14"
    Y "marta" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces el sprint está en estado "Active"

  Escenario: Quien solo lee no puede iniciar un sprint
    Dado que "luis" creó en el proyecto "PC" el sprint "Sprint 1"
    Cuando "sara" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: Quien no es miembro no encuentra el proyecto
    Dado que "luis" creó en el proyecto "PC" el sprint "Sprint 1"
    Cuando "ana" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Una persona expulsada de la organización no puede iniciar un sprint
    Dado que "luis" creó en el proyecto "PC" el sprint "Sprint 1"
    Y que "marta" expulsa a "luis" de la organización del proyecto "PC"
    Cuando "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: No se inicia un sprint sin fecha de inicio
    Dado que "luis" creó en el proyecto "PC" un sprint con solo fecha de fin "2026-12-14"
    Cuando "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque faltan las fechas del sprint

  Escenario: No se inicia un sprint sin fecha de fin
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "Sprint 1" e inicio "2026-12-01"
    Y "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque faltan las fechas del sprint

  Escenario: Un sprint activo no se inicia de nuevo
    Dado que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Cuando "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque el sprint ya está activo

  Escenario: Otro sprint activo impide iniciar el segundo
    Dado que el proyecto "PC" tiene el sprint activo "Sprint activo" con fechas
    Y que "luis" creó en el proyecto "PC" un sprint con nombre "Sprint planificado", inicio "2026-12-01" y fin "2026-12-14"
    Cuando "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque ya hay otro sprint activo
    Y el sprint sigue en estado "Planned"

  Escenario: Un sprint activo en otro proyecto no impide iniciar
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "WEB"
    Y que el proyecto "WEB" tiene el sprint activo "Sprint WEB" con fechas
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "Sprint PC", inicio "2026-12-01" y fin "2026-12-14"
    Y "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces el sprint está en estado "Active"

  Escenario: Una revisión antigua se rechaza
    Dado que "luis" creó en el proyecto "PC" el sprint "Sprint 1"
    Y que el sprint ya se editó y quedó en la revisión 2
    Cuando "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque el sprint cambió mientras tanto

  Escenario: Un sprint de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "WEB"
    Y que "luis" creó en el proyecto "WEB" el sprint "Sprint WEB"
    Cuando "luis" inicia ese sprint en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque el sprint no se encuentra

  Escenario: Editar un sprint activo quitando una fecha se rechaza
    Dado que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Cuando "luis" edita el sprint activo quitando la fecha de inicio
    Entonces la operación se rechaza porque un sprint activo necesita sus dos fechas

  Escenario: Editar el nombre de un sprint activo funciona
    Dado que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Cuando "luis" edita el nombre del sprint activo a "Sprint actualizado"
    Entonces el sprint tiene el nombre "Sprint actualizado" y sigue en estado "Active"