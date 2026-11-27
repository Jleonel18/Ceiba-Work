# language: es
@E6-1
Característica: Crear y editar sprints
  Como miembro del proyecto
  quiero crear y editar sprints para planificar el trabajo.

  Crear y editar piden `ManagePlanning`; listar pide `ViewProject`. Admin y
  miembro pueden gestionar; quien solo lee puede ver la lista. El nombre se
  recorta y no es único en el proyecto, el objetivo vacío se guarda como
  ausente, y las fechas son opcionales mientras el sprint está planificado.
  Editar reemplaza nombre, objetivo e intervalo de fechas y comprueba la
  revisión de forma optimista. Los eventos no guardan el objetivo.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "ana" no es miembro del proyecto "PC"

  Escenario: Un miembro crea un sprint planificado
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "  Sprint 1  ", objetivo " Entregar el acceso ", inicio "2026-12-01" y fin "2026-12-14"
    Entonces el sprint tiene el nombre "Sprint 1"
    Y el sprint tiene el objetivo "Entregar el acceso"
    Y el sprint tiene las fechas "2026-12-01" y "2026-12-14"
    Y el sprint está en estado "Planned" y revisión 1
    Y se emite "SprintCreated" sin el objetivo

  Escenario: Un admin crea un sprint sin fechas ni objetivo
    Cuando "marta" crea en el proyecto "PC" un sprint con nombre " Sprint 2 " sin objetivo ni fechas
    Entonces el sprint tiene el nombre "Sprint 2"
    Y el sprint no tiene objetivo ni fechas
    Y el sprint está en estado "Planned"

  Escenario: Los nombres de sprint no tienen que ser únicos
    Cuando "luis" crea en el proyecto "PC" dos sprints con el nombre "Planificación"
    Entonces existen dos sprints con el nombre "Planificación" en el proyecto "PC"

  Escenario: Quien solo lee no puede crear un sprint
    Cuando "sara" crea en el proyecto "PC" un sprint con nombre "Sprint"
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" crea en el proyecto "PC" un sprint con nombre "Sprint"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Una persona expulsada de la organización no puede gestionar sprints
    Dado que "marta" expulsa a "luis" de la organización del proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "Sprint"
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: Un nombre vacío se rechaza
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "   "
    Entonces la operación se rechaza porque el nombre del sprint está vacío

  Escenario: Un nombre de más de 64 caracteres se rechaza
    Cuando "luis" crea en el proyecto "PC" un sprint con un nombre de 65 caracteres
    Entonces la operación se rechaza porque el nombre del sprint es demasiado largo

  Escenario: El nombre admite 64 caracteres Unicode
    Cuando "luis" crea en el proyecto "PC" un sprint con un nombre de 64 caracteres Unicode
    Entonces el sprint se crea con esos 64 caracteres

  Escenario: Un objetivo vacío tras recortarlo queda ausente
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "Sprint" y objetivo "  "
    Entonces el sprint no tiene objetivo

  Escenario: Un objetivo de más de 1000 caracteres se rechaza
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "Sprint" y un objetivo de 1001 caracteres
    Entonces la operación se rechaza porque el objetivo es demasiado largo

  Escenario: La fecha de inicio no puede ser posterior a la fecha de fin
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "Sprint", inicio "2026-12-15" y fin "2026-12-14"
    Entonces la operación se rechaza porque las fechas del sprint están invertidas

  Escenario: Una fecha civil mal formada se rechaza
    Cuando "luis" crea en el proyecto "PC" un sprint con nombre "Sprint" e inicio "31/12/2026"
    Entonces la operación se rechaza porque la fecha del sprint no es válida

  Escenario: Un miembro edita todos los campos del sprint
    Dado que "luis" creó en el proyecto "PC" un sprint con nombre "Sprint 1" y revisión 1
    Cuando "luis" edita el sprint con nombre "Sprint 1", revisión 1, nuevo nombre "Sprint de acceso", objetivo "Entregar el acceso", inicio "2026-12-01" y fin "2026-12-14"
    Entonces el sprint tiene el nombre "Sprint de acceso" y el objetivo "Entregar el acceso"
    Y el sprint tiene las fechas "2026-12-01" y "2026-12-14"
    Y el sprint está en la revisión 2
    Y se emite "SprintEdited" en la revisión 2 sin el objetivo

  Escenario: Editar sin cambios no sube la revisión ni emite un evento
    Dado que "luis" creó en el proyecto "PC" un sprint con nombre "Sprint 1" y revisión 1
    Cuando "luis" edita el sprint con los mismos cuatro campos y revisión 1
    Entonces el sprint sigue en la revisión 1
    Y no se emite el evento "SprintEdited"

  Escenario: Una edición desde una revisión antigua se rechaza
    Dado que "luis" creó en el proyecto "PC" un sprint con nombre "Sprint 1" y revisión 1
    Y que el sprint ya se editó y quedó en la revisión 2
    Cuando "luis" edita el sprint con revisión 1 y nombre "Nombre antiguo"
    Entonces la operación se rechaza porque el sprint cambió mientras tanto
    Y el nombre guardado sigue siendo el de la revisión 2

  Escenario: Un sprint de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "WEB"
    Y que "luis" creó en el proyecto "WEB" el sprint "Sprint WEB"
    Cuando "luis" edita en el proyecto "PC" ese sprint con revisión 1 y nombre "Ajeno"
    Entonces la operación se rechaza porque el sprint no se encuentra

  Escenario: Listar devuelve planificados y activos por instantes distintos
    Dado que el proyecto "PC" tiene sprints planificados y activos con instantes de creación distintos
    Y que también tiene un sprint cerrado
    Cuando "sara" lista los sprints del proyecto "PC"
    Entonces recibe los sprints planificados y activos ordenados por instante de creación
    Y no recibe el sprint cerrado

  Escenario: El objetivo no aparece en los eventos de creación ni edición
    Cuando "luis" crea y edita un sprint en el proyecto "PC" con el objetivo "Texto del objetivo"
    Entonces los eventos "SprintCreated" y "SprintEdited" no contienen "Texto del objetivo"
