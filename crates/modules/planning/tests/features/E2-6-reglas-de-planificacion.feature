# language: es
@E2-6
Característica: Las reglas del proyecto al iniciar sprints y publicar versiones
  Como admin del proyecto
  quiero que los sprints y las versiones sigan las reglas que decidí.

  `planning` pregunta las reglas a `projects` en cada operación (D86).
  Volver a un sprint a la vez no cierra los que ya están activos: solo
  impide iniciar otro. Con «no publicar con tareas abiertas», `planning`
  pregunta a `issues` si la versión tiene alguna fuera del grupo hecho.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"

  Escenario: Con sprints en paralelo se inicia un segundo sprint
    Dado que el proyecto "PC" permite sprints en paralelo
    Y que el proyecto "PC" tiene el sprint activo "Equipo A" con fechas
    Y que "luis" creó en el proyecto "PC" un sprint con nombre "Equipo B", inicio "2026-12-01" y fin "2026-12-14"
    Cuando "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces el sprint está en estado "Active" y revisión 2
    Y el proyecto "PC" tiene 2 sprints activos

  Escenario: Volver a un sprint a la vez no cierra los activos y no deja iniciar otro
    Dado que el proyecto "PC" permite sprints en paralelo
    Y que el proyecto "PC" tiene el sprint activo "Equipo A" con fechas
    Y que el proyecto "PC" tiene el sprint activo "Equipo B" con fechas
    Y que el proyecto "PC" ya no permite sprints en paralelo
    Y que "luis" creó en el proyecto "PC" un sprint con nombre "Equipo C", inicio "2026-12-01" y fin "2026-12-14"
    Cuando "luis" inicia el sprint actual en el proyecto "PC" con revisión 1
    Entonces la operación se rechaza porque ya hay otro sprint activo
    Y el proyecto "PC" tiene 2 sprints activos

  Escenario: Una versión con tareas abiertas no se publica si el proyecto lo impide
    Dado que el proyecto "PC" tiene la versión "1.0"
    Y que el proyecto "PC" no deja publicar con tareas abiertas
    Y que la versión "1.0" tiene tareas abiertas
    Cuando "luis" publica la versión "1.0" del proyecto "PC" desde la revisión 1 y deja lo abierto sin versión
    Entonces la versión se rechaza porque tiene tareas abiertas
    Y la versión "1.0" está sin publicar en la revisión 1

  Escenario: Una versión sin tareas abiertas se publica aunque el proyecto lo impida
    Dado que el proyecto "PC" tiene la versión "1.0"
    Y que el proyecto "PC" no deja publicar con tareas abiertas
    Cuando "luis" publica la versión "1.0" del proyecto "PC" desde la revisión 1 y deja lo abierto sin versión
    Entonces la versión "1.0" está publicada en la revisión 2 con el momento en que se publicó

  Escenario: Si el proyecto lo permite, una versión con tareas abiertas se publica
    Dado que el proyecto "PC" tiene la versión "1.0"
    Y que la versión "1.0" tiene tareas abiertas
    Cuando "luis" publica la versión "1.0" del proyecto "PC" desde la revisión 1 y deja lo abierto sin versión
    Entonces la versión "1.0" está publicada en la revisión 2 con el momento en que se publicó
