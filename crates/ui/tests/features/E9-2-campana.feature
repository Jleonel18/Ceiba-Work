# language: es
@E9-1 @E9-2
Característica: La campana de avisos
  Como usuario
  quiero ver la campana con los avisos no leídos y marcarlos como leídos
  para enterarme de lo que me toca sin buscarlo.

  La campana solo existe si la organización eligió el plugin de avisos (D72).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | luis    | owner   |
      | marta   | miembro |
    Y que en "Taller Norte" existe el proyecto "APP" · "Aplicación móvil" con estos miembros:
      | usuario | papel en el proyecto |
      | luis    | admin                |
      | marta   | miembro              |
    Y que el proyecto "APP" tiene estas tareas:
      | clave | tipo  | título                 | estado    | padre |
      | APP-1 | tarea | Publicar la aplicación | Por hacer |       |
      | APP-2 | tarea | Corregir el pie        | Por hacer |       |
    Y que la organización eligió el uso "team" con los plugins "notifications"
    Y que "marta" ya inició sesión en el navegador
    Y que "luis" mencionó a la persona en "APP-1"
    Y que "luis" asignó a la persona la tarea "APP-2"

  Escenario: Al entrar se ven los avisos y cuántos faltan por leer
    Cuando abre Mis proyectos
    Entonces la campana muestra "luis asignó APP-2, luis mencionó APP-1" con 2 sin leer

  Escenario: Sin el plugin no hay campana ni se vuelve a preguntar
    Dado que la organización eligió el uso "team" con los plugins "github"
    Cuando abre Mis proyectos
    Entonces no hay campana
    Cuando pasa un momento
    Entonces los avisos se pidieron 1 vez

  Escenario: Los avisos nuevos llegan solos
    Cuando abre Mis proyectos
    Y a la persona le avisan que "luis" comentó "APP-1"
    Y pasa un momento
    Entonces la campana muestra "luis comentó APP-1, luis asignó APP-2, luis mencionó APP-1" con 3 sin leer

  Escenario: Mirar la campana la pone al día sin marcar nada
    Cuando abre Mis proyectos
    Y a la persona le avisan que "luis" comentó "APP-1"
    Y mira la campana
    Entonces la campana muestra "luis comentó APP-1, luis asignó APP-2, luis mencionó APP-1" con 3 sin leer

  Escenario: Pulsar un aviso lo marca como leído y abre su tarea
    Cuando abre Mis proyectos
    Y pulsa el aviso de "APP-1"
    Entonces ve abierta la tarea "APP-1" en su tablero
    Y la campana tiene 1 sin leer
    Y el servidor tiene 1 aviso sin leer

  Escenario: Desde otra pestaña del mismo proyecto también abre la tarea
    Cuando abre los miembros del proyecto "APP"
    Y pulsa el aviso de "APP-2"
    Entonces ve abierta la tarea "APP-2" en su tablero

  Escenario: Una tarea más nueva que el tablero abierto se busca
    Cuando abre el proyecto "APP"
    Y "luis" menciona a la persona en la tarea nueva "APP-3"
    Y mira la campana
    Y pulsa el aviso de "APP-3"
    Entonces ve abierta la tarea "APP-3" en su tablero

  Escenario: Marcar todos como leídos
    Cuando abre Mis proyectos
    Y marca todos los avisos como leídos
    Entonces la campana tiene 0 sin leer
    Y el servidor tiene 0 avisos sin leer

  Escenario: Si no se pudieron marcar, vuelven a verse sin leer
    Cuando abre Mis proyectos
    Y el servidor no puede marcar los avisos
    Y marca todos los avisos como leídos
    Entonces la campana tiene 2 sin leer

  Escenario: Si no se pudo preguntar, se conserva lo que se veía y se vuelve a intentar
    Cuando abre Mis proyectos
    Y el servidor no puede dar los avisos
    Y a la persona le avisan que "luis" comentó "APP-1"
    Y pasa un momento
    Entonces la campana tiene 2 sin leer
    Cuando pasa un momento
    Entonces la campana tiene 3 sin leer

  Escenario: En el escritorio no hay campana
    Dado un escritorio en modo local abierto como "ana"
    Cuando abre Mis proyectos
    Entonces no hay campana
    Y los avisos se pidieron 0 veces

  Escenario: La campana aparece al activar el plugin y se va al quitarlo
    Dado que la organización eligió el uso "team" con los plugins "github"
    Y que "luis" es owner y ya inició sesión en el navegador
    Cuando abre la página Plugins
    Entonces no hay campana
    Cuando marca el plugin "notifications"
    Y guarda los plugins
    Entonces la campana tiene 2 sin leer
    Cuando quita el plugin "notifications"
    Y guarda los plugins
    Entonces no hay campana
