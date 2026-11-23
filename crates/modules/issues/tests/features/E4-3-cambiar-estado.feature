# language: es
@E4-3
Característica: Cambiar el estado de una tarea
  Como miembro del proyecto
  quiero cambiar el estado de una tarea.

  Mover pide `WriteIssues`, como crear y editar, y se pregunta a `projects`
  con `CheckProjectPermission` (D26); al guardar se mira además la copia de
  los escritores de issues (D46). Las transiciones son libres: de cualquier
  estado del flujo a cualquier otro (D47).

  La petición dice de qué estado sale la tarea y a cuál va. Se guarda solo si
  la tarea sigue en el estado de origen: si otra persona la movió entretanto,
  recibe «la tarea cambió mientras tanto». Una edición de los campos hecha
  entretanto no impide moverla. Mover sube la revisión y emite
  `IssueTransitioned`; moverla al estado en el que ya está no cambia nada.

  El estado de destino tiene que ser del flujo del proyecto y no estar
  retirándose (D42); el guardado mira también la decisión de retirada del
  destino, igual que crear. Sacar una tarea de un estado que se retira sí se
  puede.

  Arrastrar tarjetas entre columnas y ordenarlas es de E5-4.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"

  Escenario: Un miembro mueve una tarea a otro estado y la revisión sube
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Entonces la tarea "PC-1" está en el estado "En curso"
    Y la tarea "PC-1" está en la revisión 2
    Y se emite el evento "IssueTransitioned" de "Por hacer" a "En curso" por "luis" para la tarea "PC-1"

  Escenario: Las transiciones son libres
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "Hecho"
    Y "luis" mueve la tarea "PC-1" de "Hecho" a "Por hacer"
    Entonces la tarea "PC-1" está en el estado "Por hacer"
    Y la tarea "PC-1" está en la revisión 3

  Escenario: Mover la tarea al estado en el que ya está no cambia nada
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "Por hacer"
    Entonces la tarea "PC-1" está en el estado "Por hacer"
    Y la tarea "PC-1" está en la revisión 1
    Y no se emite el evento "IssueTransitioned"

  Escenario: Dos movimientos desde el mismo estado: solo uno se guarda
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Y "marta" mueve la tarea "PC-1" de "Por hacer" a "Hecho"
    Entonces la tarea "PC-1" está en el estado "En curso"
    Y la operación se rechaza porque la tarea cambió mientras tanto

  Escenario: Una edición hecha entretanto no impide moverla
    Cuando "marta" edita la tarea "PC-1" con la revisión 1 y el título "Publicar la versión"
    Y "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Entonces la tarea "PC-1" está en el estado "En curso"
    Y la tarea "PC-1" tiene el título "Publicar la versión"
    Y la tarea "PC-1" está en la revisión 3

  Escenario: Mover la tarea deja desfasada una edición abierta antes
    # El formulario de E4-2 guarda la revisión con la que se abrió (D45).
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Y "marta" edita la tarea "PC-1" con la revisión 1 y el título "Publicar la versión"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y la tarea "PC-1" tiene el título "Publicar la aplicación"

  Escenario: Un estado que no es del flujo del proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" al estado "En curso" del proyecto "WEB"
    Entonces la operación se rechaza porque el estado no se encuentra
    Y la tarea "PC-1" está en el estado "Por hacer"

  Escenario: No se mueve una tarea a un estado que se está retirando
    Dado que el estado "Hecho" del proyecto "PC" se está retirando
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "Hecho"
    Entonces la operación se rechaza porque el estado se está retirando
    Y la tarea "PC-1" está en el estado "Por hacer"

  Escenario: El guardado mira la decisión de retirada del destino
    # workflow todavía ofrecía el estado al preguntarle, pero issues ya
    # decidió retirarlo (D42): no entra ninguna tarea en él.
    Dado que se retiró el estado "Hecho" del proyecto "PC" con la marca 2
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "Hecho"
    Entonces la operación se rechaza porque el estado se está retirando
    Y la tarea "PC-1" está en el estado "Por hacer"
    Y no se emite el evento "IssueTransitioned"

  Escenario: Sacar una tarea de un estado que se retira sí se puede
    Dado que el estado "Por hacer" del proyecto "PC" se está retirando
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Entonces la tarea "PC-1" está en el estado "En curso"

  Escenario: Mover y retirar el destino a la vez: nunca ganan los dos
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "Hecho" a la vez que se pide retirar el estado "Hecho" del proyecto "PC" con la marca 2
    Entonces solo una de las dos operaciones sale adelante

  Escenario: Quien pierde el permiso mientras mueve no guarda el movimiento
    Dado que "marta" le quita a "luis" el permiso de escribir en el proyecto "PC" justo después de que se le pregunte
    Y que la copia de issues ya sabe que "luis" no puede escribir en el proyecto "PC"
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-1" está en el estado "Por hacer"
    Y la tarea "PC-1" está en la revisión 1

  Escenario: Una copia desactualizada no impide mover a quien sí puede
    Dado que la copia de issues ya sabe que "luis" no puede escribir en el proyecto "PC"
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Entonces la tarea "PC-1" está en el estado "En curso"
    Y la copia de issues sabe que "luis" puede escribir en el proyecto "PC"

  Escenario: Quien solo lee no mueve
    Cuando "sara" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: Quien no es miembro no encuentra el proyecto
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: La tarea de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Cuando "luis" mueve en el proyecto "PC" la tarea "WEB-1" de "Por hacer" a "En curso"
    Entonces la operación se rechaza porque la tarea no se encuentra
