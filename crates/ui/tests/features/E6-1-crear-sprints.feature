# language: es
@E6-1 @E13-3
Característica: Gestionar sprints desde la página del proyecto
  Como miembro del proyecto
  quiero consultar, crear y editar sprints desde una pestaña del proyecto.

  La pestaña «Sprints» aparece junto a «Tablero» y «Miembros». Quien solo
  lee ve los sprints pero no los controles de escritura. Crear y editar usan
  el mismo diálogo. Ante un error incierto se vuelve a leer, nunca se reenvía
  la escritura sin que la persona lo pida.

  Estos escenarios comprueban el estado que la interfaz entrega a la vista.
  Cómo se escriben las fechas, el estado y «Sin fechas» lo prueban las
  pruebas de `apps/web/src/view/sprints.rs`; que un nombre se pinte como
  texto, la prueba de humo `apps/web/smoke/board.js` en el navegador (D52).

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

  Escenario: La pestaña entrega la lista de sprints con sus fechas y su estado
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC" y pulsa la pestaña «Sprints»
    Entonces está en la pestaña «Sprints» con su propia dirección
    Y el sprint "Sprint 1" tiene inicio "2026-12-01" y fin "2026-12-14"
    Y el sprint "Sprint 1" está planificado

  Escenario: Un sprint sin fechas llega a la vista sin fechas
    Dado que el proyecto "PC" tiene un sprint planificado llamado "Sin fechas" sin fechas
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Entonces el sprint "Sin fechas" no tiene fechas

  Escenario: Crear abre el diálogo con el nombre sugerido
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Crear sprint»
    Entonces se abre el diálogo para crear un sprint
    Y el nombre inicial es "PC Sprint 2"
    Y el diálogo ofrece los campos «Nombre», «Objetivo», «Inicio» y «Fin»

  Escenario: Editar abre el mismo diálogo con los valores del sprint
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Editar» en el sprint "Sprint 1"
    Entonces se abre el diálogo de sprint con el nombre "Sprint 1"
    Y el diálogo muestra el objetivo y las fechas guardadas del sprint

  Escenario: Quien solo lee ve la lista sin botones de escritura
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Entonces ve el sprint "Sprint 1"
    Y no ve «Crear sprint» ni «Editar»

  Escenario: Las validaciones se muestran junto al campo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente escritura con "sprint_name_too_long"
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Crear sprint»
    Y escribe como nombre del sprint una cadena de 65 caracteres
    Y pulsa «Guardar» en el diálogo de sprint
    Entonces ve junto al nombre que no puede pasar de 64 caracteres

  Escenario: Una fecha que el navegador no pudo leer no se envía
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Editar» en el sprint "Sprint 1"
    Y el navegador no puede leer una de las fechas al pulsar «Guardar»
    Entonces ve junto a las fechas que hay que escribir una fecha válida
    Y no se envió ninguna edición de sprint

  Escenario: Si el sprint cambió mientras tanto, se vuelve a leer la lista
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente edición de sprint con "changed_meanwhile"
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y edita el sprint "Sprint 1" y pulsa «Guardar»
    Entonces ve el aviso «Alguien cambió el sprint mientras tanto. Volvimos a cargar la lista; inténtalo otra vez.»
    Y se vuelve a pedir la lista de sprints

  Escenario: Sin respuesta se vuelve a leer y no se reenvía la escritura
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde a la siguiente creación de sprint
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y pulsa «Crear sprint»
    Y escribe el nombre del sprint "Sprint 2"
    Y pulsa «Guardar» en el diálogo de sprint
    Entonces ve el aviso «No sabemos si se guardó.»
    Y se vuelve a pedir la lista de sprints
    Y se envió una sola petición para crear el sprint

  Escenario: not_allowed vuelve a pedir el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente edición de sprint con "not_allowed"
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y edita el sprint "Sprint 1" y pulsa «Guardar»
    Entonces se vuelve a pedir el proyecto "PC"
    Y ya no se muestran los controles para gestionar sprints

  Escenario: Un sprint cerrado mientras tanto avisa y vuelve a leer la lista
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente edición de sprint con "sprint_closed"
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Y edita el sprint "Sprint 1" y pulsa «Guardar»
    Entonces ve el aviso de que el sprint ya está cerrado
    Y se vuelve a pedir la lista de sprints

  Escenario: Si la lista responde not_allowed y el papel no cambió, se puede reintentar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor responde "not_allowed" al pedir la lista de sprints
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Entonces se vuelve a pedir el proyecto "PC"
    Y la lista de sprints no se pudo cargar
    Cuando pulsa «Reintentar» en la lista de sprints
    Entonces el sprint "Sprint 1" está planificado

  Escenario: project_not_found muestra la vista de proyecto no encontrado
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor responde "project_not_found" al pedir la lista de sprints
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Entonces la vista del proyecto es "NotFound"

  Escenario: Un nombre con etiquetas HTML llega a la vista sin cambios
    Dado que el proyecto "PC" tiene un sprint planificado llamado "<img onerror>"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Sprints» del proyecto "PC"
    Entonces la vista recibe el nombre "<img onerror>" tal cual
