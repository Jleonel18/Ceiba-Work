# language: es
@E2-6
Característica: Decidir las reglas de un proyecto
  Como admin del proyecto
  quiero decidir las reglas del proyecto: sprints en paralelo, qué pasa con
  las subtareas al borrar una tarea y si se puede publicar una versión con
  tareas abiertas.

  Un proyecto nace con un sprint activo a la vez, con las subtareas
  borrándose con su tarea y con versiones que se publican preguntando a
  dónde va lo abierto. Las reglas las cumplen `planning` e `issues`, que las
  preguntan cada vez (D86).

  Antecedentes:
    Dado la organización "Acme"
    Y que "marta" puede crear proyectos en "Acme"
    Y que "luis" pertenece a "Acme"
    Y que "sara" pertenece a "Acme"
    Y que "marta" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"

  Escenario: Un proyecto nace con las reglas por defecto
    Entonces las reglas del proyecto "APP" son:
      | regla                              | valor |
      | sprints en paralelo                | no    |
      | borrar con subtareas               | sí    |
      | publicar con tareas abiertas       | sí    |

  Escenario: El admin cambia las reglas
    Cuando "marta" cambia las reglas del proyecto "APP" a:
      | regla                              | valor |
      | sprints en paralelo                | sí    |
      | borrar con subtareas               | no    |
      | publicar con tareas abiertas       | no    |
    Entonces la operación se acepta
    Y las reglas del proyecto "APP" son:
      | regla                              | valor |
      | sprints en paralelo                | sí    |
      | borrar con subtareas               | no    |
      | publicar con tareas abiertas       | no    |
    Y se emite un solo evento "ProjectRulesChanged"

  Escenario: Guardar las mismas reglas no cambia nada
    Cuando "marta" cambia las reglas del proyecto "APP" a:
      | regla                              | valor |
      | sprints en paralelo                | no    |
      | borrar con subtareas               | sí    |
      | publicar con tareas abiertas       | sí    |
    Entonces la operación se acepta
    Y no se emite el evento "ProjectRulesChanged"

  Escenario: Cambiar los datos del proyecto no cambia sus reglas
    Dado que "marta" permitió los sprints en paralelo en el proyecto "APP"
    Cuando "marta" cambia el proyecto "APP" a "Tienda" con la clave "APP" y la descripción ""
    Entonces la operación se acepta
    Y las reglas del proyecto "APP" son:
      | regla                              | valor |
      | sprints en paralelo                | sí    |
      | borrar con subtareas               | sí    |
      | publicar con tareas abiertas       | sí    |

  Esquema del escenario: Solo un admin del proyecto cambia las reglas
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Cuando "luis" permite los sprints en paralelo en el proyecto "APP"
    Entonces la operación se rechaza porque no tiene permiso
    Y no se emite el evento "ProjectRulesChanged"

    Ejemplos:
      | papel        |
      | miembro      |
      | solo lectura |

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "sara" permite los sprints en paralelo en el proyecto "APP"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Un cambio sobre una revisión antigua no pisa el de otra persona
    Dado que "marta" permitió los sprints en paralelo en el proyecto "APP"
    Cuando "marta" cambia las reglas del proyecto "APP" con la revisión 1
    Entonces la operación se rechaza porque el proyecto cambió mientras tanto
