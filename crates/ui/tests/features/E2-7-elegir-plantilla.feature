# language: es
@E2-7 @E13-3
Característica: Elegir la plantilla al crear un proyecto
  Como miembro de la organización
  quiero crear un proyecto desde las plantillas Kanban y seguimiento de
  errores, además de Scrum, para empezar con los estados que necesita ese
  trabajo.

  El modal ofrece las tres, con los estados que trae cada una; Scrum viene
  elegida (D32, D83).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "lucia.m" pertenece a "Taller Norte"
    Y que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos

  Esquema del escenario: Se crea con la plantilla elegida
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Soporte" y la clave "SOP"
    Y elige la plantilla <plantilla>
    Entonces la plantilla <plantilla> está elegida
    Cuando pulsa «Crear proyecto» en el modal
    Entonces se pide crear el proyecto "Soporte" con la clave "SOP" y la plantilla <plantilla>
    Y ve el proyecto "SOP" · "Soporte"

    Ejemplos:
      | plantilla              |
      | Scrum                  |
      | Kanban                 |
      | seguimiento de errores |

  Escenario: Elegir la plantilla no toca lo que ya escribió
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes"
    Y elige la plantilla Kanban
    Entonces la clave sugerida es "PC"

  Escenario: Al volver a abrir el modal, Scrum viene elegida
    Cuando pulsa «Crear proyecto»
    Y elige la plantilla Kanban
    Y pulsa «Cancelar»
    Y pulsa «Crear proyecto»
    Entonces la plantilla Scrum está elegida

  Escenario: Mientras se crea no se cambia la plantilla
    Dado que el servidor tarda en responder
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Soporte" y la clave "SOP"
    Y pulsa «Crear proyecto» en el modal
    Y elige la plantilla Kanban
    Entonces la plantilla Scrum está elegida
