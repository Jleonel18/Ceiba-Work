# language: es
@E2-7
Característica: Crear un proyecto desde la plantilla que pide su trabajo
  Como miembro de la organización
  quiero crear un proyecto desde las plantillas Kanban y seguimiento de
  errores, además de Scrum, para empezar con los estados que necesita ese
  trabajo.

  El proyecto guarda la plantilla con la que se creó y `ProjectCreated` la
  lleva, para que cada módulo prepare su parte (D24, D83). Los estados de
  cada una los prepara `workflow`: sus escenarios están en
  E2-7-estados-de-la-plantilla.feature. Las reglas de la creación son las
  mismas con todas (E2-1).

  Antecedentes:
    Dado la organización "Acme"
    Y que "ana" puede crear proyectos en "Acme"

  Esquema del escenario: El proyecto guarda la plantilla y el evento la lleva
    Cuando "ana" crea en "Acme" el proyecto "Soporte" con la clave "SOP" y la plantilla <plantilla>
    Entonces existe en "Acme" el proyecto "SOP" con el nombre "Soporte"
    Y el proyecto "SOP" usa la plantilla <plantilla>
    Y "ana" es admin del proyecto "SOP"
    Y se emite el evento "ProjectCreated" del proyecto "SOP" por "ana"

    Ejemplos:
      | plantilla              |
      | Scrum                  |
      | Kanban                 |
      | seguimiento de errores |

  Escenario: Quien no puede crear proyectos tampoco los crea con otra plantilla
    Cuando "pedro" crea en "Acme" el proyecto "Soporte" con la clave "SOP" y la plantilla Kanban
    Entonces la creación se rechaza porque no tiene permiso
    Y "Acme" no tiene ningún proyecto
