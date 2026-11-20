# language: es
@E4-1 @pendiente
Característica: Ninguna tarea nace en un estado que se está quitando
  Como admin del proyecto
  quiero que, al quitar un estado, ninguna tarea creada en ese instante
  se quede en él,
  para que ninguna tarea quede en un estado que ya no existe.

  Para quitar un estado, `workflow` pide antes a `issues` que lo retire si
  no tiene tareas (D41). `issues` cuenta las tareas del proyecto que se ven
  en ese estado y, si no hay ninguna, guarda una marca de retirada en la
  misma operación: una reserva con un plazo de 60 segundos. Mientras la
  reserva vale, o desde que llega `StatusRemoved` y la marca es definitiva,
  crear una tarea en ese estado se rechaza con «el flujo cambió mientras
  tanto». Si `workflow` no llega a guardar la eliminación, libera la
  reserva, o caduca sola. La marca no se borra: guarda una barrera, y una
  creación que leyó el flujo antes de ella se rechaza aunque la reserva ya
  se haya liberado o sustituido.

  Estos casos de uso no autorizan: los llama `workflow` después de
  comprobar que quien quita el estado puede configurar el flujo (D37).

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:00:00Z"

  # Reservar

  Escenario: Se reserva un estado sin tareas
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC"
    Entonces se concede la reserva del estado "Por hacer" del proyecto "PC" hasta el "2026-11-20T10:01:00Z"

  Escenario: No se reserva un estado con tareas
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC"
    Entonces la reserva se rechaza porque el estado tiene tareas
    Y el estado "Por hacer" del proyecto "PC" no está retirado

  Escenario: Las tareas de otro proyecto no cuentan
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC"
    Entonces se concede la reserva del estado "Por hacer" del proyecto "PC" hasta el "2026-11-20T10:01:00Z"

  Escenario: No se reserva un estado que ya tiene una reserva vigente
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:00:30Z"
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC"
    Entonces la reserva se rechaza porque el flujo cambió mientras tanto

  Escenario: Una reserva caducada se sustituye por otra
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:02:00Z"
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC"
    Entonces se concede la reserva del estado "Por hacer" del proyecto "PC" hasta el "2026-11-20T10:03:00Z"
    Y es una reserva distinta de la anterior

  # Crear respeta la marca

  Escenario: No se crea una tarea en un estado reservado
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el proyecto "PC" no tiene ninguna tarea
    Y no se emite el evento "IssueCreated"

  Escenario: Una creación rechazada por la reserva no gasta número
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Y que "luis" intentó crear en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que se liberó la reserva del estado "Por hacer" del proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"

  Escenario: Se crean tareas en los demás estados del proyecto
    Dado que se reservó el estado "En curso" del proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"

  Escenario: La reserva de un estado no afecta al mismo estado de otro proyecto
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que se reservó el estado "Por hacer" del proyecto "WEB"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"

  Escenario: Una reserva caducada no impide crear tareas
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:01:00Z"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"

  Escenario: Una creación que leyó el flujo con la reserva vigente se rechaza aunque guarde después del plazo
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación" leyendo el flujo el "2026-11-20T10:00:59Z" y guardándola el "2026-11-20T10:01:30Z"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el proyecto "PC" no tiene ninguna tarea

  Escenario: Retirar y crear a la vez no dejan una tarea en el estado retirado
    Cuando se pide retirar el estado "Por hacer" del proyecto "PC" a la vez que "luis" crea en él una tarea
    Entonces solo una de las dos operaciones sale adelante
    Y si la tarea se creó, la reserva se rechazó porque el estado tiene tareas
    Y si la reserva se concedió, la creación se rechazó porque el flujo cambió mientras tanto

  # Liberar

  Escenario: Liberada la reserva, se vuelven a crear tareas en el estado
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Cuando se libera la reserva del estado "Por hacer" del proyecto "PC"
    Y "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"

  Escenario: Liberar una reserva caducada no quita la reserva de otro
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:02:00Z"
    Y que se volvió a reservar el estado "Por hacer" del proyecto "PC"
    Cuando se libera la primera reserva del estado "Por hacer" del proyecto "PC"
    Entonces el estado "Por hacer" del proyecto "PC" sigue reservado hasta el "2026-11-20T10:03:00Z"

  Escenario: Una creación que leyó el flujo antes de liberar la reserva se rechaza
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:00:20Z"
    Y que se liberó la reserva del estado "Por hacer" del proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación" leyendo el flujo el "2026-11-20T10:00:10Z" y guardándola el "2026-11-20T10:00:30Z"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el proyecto "PC" no tiene ninguna tarea

  Escenario: El instante de lectura es el de antes de pedir el flujo, no el de recibirlo
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:00:20Z"
    Y que se liberó la reserva del estado "Por hacer" del proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación" empezando a leer el flujo el "2026-11-20T10:00:15Z", recibiéndolo el "2026-11-20T10:00:25Z" y guardándola el "2026-11-20T10:00:30Z"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el proyecto "PC" no tiene ninguna tarea

  # Secuencia del hallazgo de la revisión del PR #41: una eliminación se
  # confirma con la primera reserva y «StatusRemoved» tarda en llegar; otra
  # eliminación que leyó el flujo antiguo sustituye la reserva caducada,
  # pierde por revisión y libera la suya. La barrera sigue rechazando las
  # lecturas de antes de la primera eliminación.

  Escenario: Liberar una reserva que sustituyó a otra no deja pasar lecturas anteriores a la primera
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:02:00Z"
    Y que se volvió a reservar el estado "Por hacer" del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:02:01Z"
    Y que se liberó la reserva del estado "Por hacer" del proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación" leyendo el flujo el "2026-11-20T10:00:30Z" y guardándola el "2026-11-20T10:02:05Z"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el proyecto "PC" no tiene ninguna tarea
    Y no se emite el evento "IssueCreated"

  Escenario: Tras liberar una reserva que sustituyó a otra, las lecturas nuevas crean con normalidad
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:02:00Z"
    Y que se volvió a reservar el estado "Por hacer" del proyecto "PC"
    Y que el reloj marca "2026-11-20T10:02:01Z"
    Y que se liberó la reserva del estado "Por hacer" del proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación" leyendo el flujo el "2026-11-20T10:02:05Z" y guardándola el "2026-11-20T10:02:05Z"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"

  # Retirada definitiva

  Escenario: Con «StatusRemoved» la retirada es definitiva y no caduca
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Cuando se recibe el evento "StatusRemoved" del estado "Por hacer" del proyecto "PC"
    Y el reloj marca "2026-11-20T11:00:00Z"
    Y "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque el flujo cambió mientras tanto
    Y el proyecto "PC" no tiene ninguna tarea

  Escenario: «StatusRemoved» retira el estado aunque no hubiera reserva
    Cuando se recibe el evento "StatusRemoved" del estado "Por hacer" del proyecto "PC"
    Entonces el estado "Por hacer" del proyecto "PC" está retirado para siempre

  Escenario: Recibir otra vez «StatusRemoved» no cambia nada
    Dado que se recibió el evento "StatusRemoved" del estado "Por hacer" del proyecto "PC"
    Cuando se recibe otra vez el evento "StatusRemoved" del estado "Por hacer" del proyecto "PC"
    Entonces el estado "Por hacer" del proyecto "PC" está retirado para siempre

  Escenario: Liberar una retirada definitiva no hace nada
    Dado que se reservó el estado "Por hacer" del proyecto "PC"
    Y que se recibió el evento "StatusRemoved" del estado "Por hacer" del proyecto "PC"
    Cuando se libera la reserva del estado "Por hacer" del proyecto "PC"
    Entonces el estado "Por hacer" del proyecto "PC" está retirado para siempre
