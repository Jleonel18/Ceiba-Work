# language: es
@E6-2 @E13-3
Característica: Iniciar un sprint desde la pestaña Sprints
  Como miembro del proyecto
  quiero confirmar el inicio de un sprint planificado.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | lucia.m | owner   |
      | pedro.r | miembro |
      | sofia.g | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
      | pedro.r | miembro              |
      | sofia.g | solo lectura         |
    Y que el proyecto "PC" tiene un sprint planificado llamado "Sprint 1" con inicio "2026-12-01" y fin "2026-12-14"

  Escenario: Quien gestiona ve Iniciar solo en los sprints planificados
    Dado que el proyecto "PC" tiene el sprint activo "Sprint activo" con fechas
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Entonces ve «Iniciar» en el sprint planificado "Sprint 1"
    Y no ve «Iniciar» en el sprint activo "Sprint activo"

  Escenario: Iniciar abre una confirmación con el nombre y las fechas
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Iniciar» en el sprint "Sprint 1"
    Entonces se abre la confirmación «Iniciar sprint» con nombre "Sprint 1" e inicio "2026-12-01" y fin "2026-12-14"
    Y la confirmación ofrece «Iniciar sprint» y «Cancelar»

  Escenario: Confirmar inicia el sprint y vuelve a cargar la lista
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y confirma «Iniciar sprint» en el sprint "Sprint 1"
    Entonces se cierra la confirmación
    Y el sprint "Sprint 1" aparece activo
    Y se vuelve a pedir la lista de sprints

  Escenario: Si faltan fechas, avisa y vuelve a cargar la lista
    Dado que el proyecto "PC" tiene un sprint planificado llamado "Sin fechas" sin fechas
    Y que el servidor rechaza el siguiente inicio de sprint con "sprint_dates_required"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Iniciar» en el sprint "Sin fechas" y confirma
    Entonces ve el aviso de fechas requeridas al iniciar
    Y se vuelve a pedir la lista de sprints

  Escenario: Otro sprint activo avisa y vuelve a cargar la lista
    Dado que el proyecto "PC" tiene el sprint activo "Sprint activo" con fechas
    Y que el servidor rechaza el siguiente inicio de sprint con "another_sprint_active"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Iniciar» en el sprint "Sprint 1" y confirma
    Entonces ve el aviso de que ya hay otro sprint activo
    Y se vuelve a pedir la lista de sprints

  Escenario: Un sprint que ya está activo avisa y vuelve a cargar la lista
    Dado que el servidor rechaza el siguiente inicio de sprint con "sprint_already_active"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Iniciar» en el sprint "Sprint 1" y confirma
    Entonces ve el aviso de que el sprint ya está activo
    Y se vuelve a pedir la lista de sprints

  Escenario: Si cambió mientras tanto, avisa y vuelve a cargar la lista
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente inicio de sprint con "changed_meanwhile"
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Iniciar» en el sprint "Sprint 1" y confirma
    Entonces ve el aviso de cambio al iniciar
    Y se vuelve a pedir la lista de sprints

  Escenario: Sin respuesta se vuelve a leer y no se reenvía el inicio
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente inicio de sprint
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Iniciar» en el sprint "Sprint 1" y confirma
    Entonces ve el aviso de resultado incierto al iniciar
    Y se vuelve a pedir la lista de sprints
    Y se envió una sola petición para iniciar un sprint

  Escenario: Si se cerró mientras tanto avisa y vuelve a cargar la lista
    Dado que el servidor rechaza el siguiente inicio de sprint con "sprint_closed"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Iniciar» en el sprint "Sprint 1" y confirma
    Entonces ve el aviso de que el sprint ya está cerrado al iniciar
    Y se vuelve a pedir la lista de sprints

  Escenario: not_allowed vuelve a pedir el proyecto y oculta los controles
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente inicio de sprint con "not_allowed"
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Iniciar» en el sprint "Sprint 1" y confirma
    Entonces se vuelve a pedir el proyecto "PC"
    Y ya no se muestran los controles para gestionar sprints

  Escenario: project_not_found muestra el proyecto no encontrado
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente inicio de sprint con "project_not_found"
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Iniciar» en el sprint "Sprint 1" y confirma
    Entonces la vista del proyecto es "NotFound"

  Escenario: Editar un sprint activo sin fechas muestra el error junto a los campos
    Dado que el proyecto "PC" tiene el sprint activo "Sprint activo" con fechas
    Y que el servidor rechaza la siguiente edición de sprint con "sprint_dates_required"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Editar» en el sprint "Sprint activo"
    Y quita una fecha y pulsa «Guardar» en el diálogo de sprint
    Entonces ve junto a las fechas que un sprint activo necesita inicio y fin

  Escenario: Quien solo lee no ve Iniciar
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Entonces ve el sprint "Sprint 1"
    Y no ve acciones de sprint, incluido «Iniciar»