# language: es
@E4-1
Característica: Ninguna tarea nace en un estado que se está quitando
  Como admin del proyecto
  quiero que, al quitar un estado, ninguna tarea creada en ese instante
  se quede en él,
  para que ninguna tarea quede en un estado que ya no existe.

  Para quitar un estado, `workflow` lo marca antes como «retirándose» y
  después pide a `issues` que lo retire para esa marca, identificada por la
  revisión del flujo en que se guardó (D42). `issues` cuenta las tareas del
  proyecto que se ven en ese estado y decide en la misma operación:
  «retirado» si no hay ninguna, «tiene tareas» si hay alguna. La decisión de
  una marca es definitiva y se responde igual si se vuelve a pedir. Una marca
  más reciente solo sustituye a una decisión «tiene tareas»; una más antigua
  se rechaza.

  Desde «retirado», crear una tarea en ese estado se rechaza con «el flujo
  cambió mientras tanto», sin mirar el reloj: después de la marca, ninguna
  lectura del flujo ofrece el estado, así que solo llega a guardarse una
  creación que leyó el flujo antes. Ya no hay plazo, ni reservas que se
  liberen, ni barrera (D41 sustituida por D42).

  Estos casos de uso no autorizan: los llama `workflow` después de
  comprobar que quien quita el estado puede configurar el flujo (D37).

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"

  # Decidir

  @pendiente
  Escenario: Se retira un estado sin tareas
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC" con la marca 2
    Entonces el estado "Por hacer" del proyecto "PC" queda retirado con la marca 2

  @pendiente
  Escenario: No se retira un estado con tareas, y la decisión se guarda
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC" con la marca 2
    Entonces la retirada se rechaza porque el estado tiene tareas
    Y el estado "Por hacer" del proyecto "PC" queda con tareas para la marca 2

  @pendiente
  Escenario: Las tareas de otro proyecto no cuentan
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC" con la marca 2
    Entonces el estado "Por hacer" del proyecto "PC" queda retirado con la marca 2

  @pendiente
  Escenario: Pedirlo otra vez con la misma marca responde lo mismo
    Dado que se retiró el estado "Por hacer" del proyecto "PC" con la marca 2
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC" con la marca 2
    Entonces el estado "Por hacer" del proyecto "PC" queda retirado con la marca 2

  @pendiente
  Escenario: Una marca más antigua que la decidida se rechaza
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que se pidió retirar el estado "Por hacer" del proyecto "PC" con la marca 5
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC" con la marca 2
    Entonces la retirada se rechaza porque la marca es antigua
    Y el estado "Por hacer" del proyecto "PC" queda con tareas para la marca 5

  @pendiente
  Escenario: Una marca más reciente vuelve a decidir tras «tiene tareas»
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que se pidió retirar el estado "Por hacer" del proyecto "PC" con la marca 2
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC" con la marca 5
    Entonces la retirada se rechaza porque el estado tiene tareas
    Y el estado "Por hacer" del proyecto "PC" queda con tareas para la marca 5

  @pendiente
  Escenario: Una retirada decidida no se reabre con otra marca
    Dado que se retiró el estado "Por hacer" del proyecto "PC" con la marca 2
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC" con la marca 5
    Entonces el estado "Por hacer" del proyecto "PC" queda retirado con la marca 2

  # Crear respeta la decisión

  @pendiente
  Escenario: No se crea una tarea en un estado retirado
    Dado que se retiró el estado "Por hacer" del proyecto "PC" con la marca 2
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el proyecto "PC" no tiene ninguna tarea
    Y no se emite el evento "IssueCreated"

  @pendiente
  Escenario: Una creación rechazada por la retirada no gasta número
    Dado que se retiró el estado "Por hacer" del proyecto "PC" con la marca 2
    Y que "luis" intentó crear en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que el estado inicial del proyecto "PC" pasa a ser "En curso"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"

  @pendiente
  Escenario: Tras «tiene tareas», se siguen creando tareas en el estado
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que se pidió retirar el estado "Por hacer" del proyecto "PC" con la marca 2
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Probar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-2" de tipo tarea con el título "Probar la aplicación"

  @pendiente
  Escenario: Se crean tareas en los demás estados del proyecto
    Dado que se retiró el estado "En curso" del proyecto "PC" con la marca 2
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"

  @pendiente
  Escenario: La retirada de un estado no afecta al mismo estado de otro proyecto
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que se retiró el estado "Por hacer" del proyecto "WEB" con la marca 2
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"

  # Sin plazo: lo que importa es el orden, no el reloj.

  @pendiente
  Escenario: Una creación que leyó el flujo antes de la retirada se rechaza aunque guarde una hora después
    Dado que el reloj marca "2026-11-20T10:00:00Z"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación" y, mientras lee el flujo, se retira el estado "Por hacer" con la marca 2 y el reloj pasa a "2026-11-20T11:00:00Z"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el proyecto "PC" no tiene ninguna tarea

  @pendiente
  Escenario: Un estado retirado no admite tareas pasado cualquier tiempo
    Dado que el reloj marca "2026-11-20T10:00:00Z"
    Y que se retiró el estado "Por hacer" del proyecto "PC" con la marca 2
    Y que el reloj marca "2026-11-21T10:00:00Z"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto

  @pendiente
  Escenario: Retirar y crear a la vez no dejan una tarea en el estado retirado
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC" con la marca 2 a la vez que "luis" crea en él una tarea
    Entonces solo una de las dos operaciones sale adelante
    Y si la tarea se creó, la retirada se rechazó porque el estado tiene tareas
    Y si el estado se retiró, la creación se rechazó porque el flujo cambió mientras tanto
