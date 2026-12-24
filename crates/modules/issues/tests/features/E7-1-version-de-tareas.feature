# language: es
@E7-1
Característica: La versión de una tarea
  Como miembro del proyecto
  quiero decir en cada tarea a qué versión pertenece, y que al publicar una
  versión lo que quedó abierto pase a la que elijo o se quede sin versión.

  La versión es un campo más de la edición de E4-2 (D84): pide `WriteIssues`
  y emite su `IssueFieldChanged`. Una tarea tiene como mucho una versión. La
  llevan las épicas, las historias, las tareas y los errores; una subtarea va
  en la de su padre. Issues pregunta a planning qué es esa versión en este
  proyecto: una de otro proyecto no se encuentra y a una publicada no va
  ninguna tarea. La versión que la tarea ya tenía no se vuelve a preguntar.

  Al publicarla, issues mueve las tareas abiertas en reacción a
  `VersionReleased`, y registra que está publicada en la misma transacción,
  como al cerrar un sprint (D56). «Abierta» es estar en un estado que no es
  del grupo hecho.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que el proyecto "PC" tiene las versiones "1.0" y "1.1"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso a la aplicación"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Entrar con contraseña"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Formulario" y como padre la tarea "PC-2"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo error con el título "Botón roto"

  Escenario: Un miembro pone una historia en una versión
    Cuando "luis" pone la tarea "PC-2" en la versión "1.0"
    Entonces la tarea "PC-2" está en la versión "1.0"
    Y la tarea "PC-2" está en la revisión 2
    Y se emite un "IssueFieldChanged" de la versión de ninguna a "1.0"

  Escenario: Una épica también se entrega en una versión
    Cuando "luis" pone la tarea "PC-1" en la versión "1.0"
    Entonces la tarea "PC-1" está en la versión "1.0"

  Escenario: Cambiar la tarea de versión
    Dado que "luis" puso la tarea "PC-2" en la versión "1.0"
    Cuando "luis" pone la tarea "PC-2" en la versión "1.1"
    Entonces la tarea "PC-2" está en la versión "1.1"
    Y se emite un "IssueFieldChanged" de la versión de "1.0" a "1.1"

  Escenario: Quitar la versión
    Dado que "luis" puso la tarea "PC-2" en la versión "1.0"
    Cuando "luis" quita la versión de la tarea "PC-2"
    Entonces la tarea "PC-2" no tiene versión
    Y se emite un "IssueFieldChanged" de la versión de "1.0" a ninguna

  Escenario: Editar sin decir la versión la conserva
    Dado que "luis" puso la tarea "PC-2" en la versión "1.0"
    Cuando "luis" edita la tarea "PC-2" sin decir la versión
    Entonces la tarea "PC-2" está en la versión "1.0"

  Escenario: Una subtarea no tiene versión propia
    Cuando "luis" pone la tarea "PC-3" en la versión "1.0"
    Entonces la operación se rechaza porque una subtarea va en la versión de su padre
    Y la tarea "PC-3" no tiene versión

  Escenario: Una versión de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "OT" con la plantilla Scrum en español
    Y que el proyecto "OT" tiene la versión "Otra"
    Cuando "luis" pone la tarea "PC-2" en la versión "Otra"
    Entonces la operación se rechaza porque la versión no se encuentra

  Escenario: A una versión publicada no va ninguna tarea
    Dado que la versión "1.0" está publicada
    Cuando "luis" pone la tarea "PC-2" en la versión "1.0"
    Entonces la operación se rechaza porque la versión está publicada
    Y la tarea "PC-2" no tiene versión

  Escenario: Quien solo lee no cambia la versión
    Cuando "sara" pone la tarea "PC-2" en la versión "1.0"
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: Al publicar, lo abierto pasa a la versión elegida y lo hecho se queda
    Dado que "luis" puso la tarea "PC-1" en la versión "1.0"
    Y que "luis" puso la tarea "PC-2" en la versión "1.0"
    Y que "luis" puso la tarea "PC-4" en la versión "1.0"
    Y "luis" mueve la tarea "PC-4" de "Por hacer" a "Hecho"
    Cuando "marta" publica la versión "1.0" del proyecto "PC" llevando lo abierto a "1.1"
    Entonces la tarea "PC-1" está en la versión "1.1"
    Y la tarea "PC-2" está en la versión "1.1"
    Y la tarea "PC-4" está en la versión "1.0"
    Y se mueven 2 tareas con su "IssueFieldChanged" de la versión hecho por "marta"

  Escenario: Al publicar, lo abierto puede quedarse sin versión
    Dado que "luis" puso la tarea "PC-2" en la versión "1.0"
    Cuando "marta" publica la versión "1.0" del proyecto "PC" dejando lo abierto sin versión
    Entonces la tarea "PC-2" no tiene versión
    Y la tarea "PC-2" está en la revisión 3

  Escenario: Repetir la reacción no mueve nada otra vez
    Dado que "luis" puso la tarea "PC-4" en la versión "1.0"
    Y "luis" mueve la tarea "PC-4" de "Por hacer" a "Hecho"
    Y que "marta" publicó la versión "1.0" del proyecto "PC" dejando lo abierto sin versión
    Y "luis" mueve la tarea "PC-4" de "Hecho" a "Por hacer"
    Cuando issues recibe otra vez la publicación de la versión "1.0"
    Entonces la tarea "PC-4" está en la versión "1.0"

  Escenario: Si la versión elegida ya se publicó, lo abierto se queda sin versión
    Dado que "luis" puso la tarea "PC-2" en la versión "1.0"
    Y que "marta" publicó la versión "1.1" del proyecto "PC" dejando lo abierto sin versión
    Cuando "marta" publica la versión "1.0" del proyecto "PC" llevando lo abierto a "1.1"
    Entonces la tarea "PC-2" no tiene versión

  Escenario: A una versión publicada no entra ninguna tarea aunque planning tarde en saberlo
    Dado que issues registró la publicación de la versión "1.0" del proyecto "PC" mientras planning aún la da por abierta
    Cuando "luis" pone la tarea "PC-2" en la versión "1.0"
    Entonces la operación se rechaza porque la versión está publicada

  Escenario: Una tarea hecha sigue en su versión publicada aunque se edite
    Dado que "luis" puso la tarea "PC-4" en la versión "1.0"
    Y "luis" mueve la tarea "PC-4" de "Por hacer" a "Hecho"
    Y que "marta" publicó la versión "1.0" del proyecto "PC" dejando lo abierto sin versión
    Cuando "luis" edita la tarea "PC-4" y le pone 3 puntos
    Entonces la tarea "PC-4" tiene 3 puntos
    Y la tarea "PC-4" está en la versión "1.0"
