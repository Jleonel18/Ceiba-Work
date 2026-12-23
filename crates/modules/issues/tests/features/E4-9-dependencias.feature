# language: es
@E4-9
Característica: Decir qué tareas bloquean a otra
  Como miembro del proyecto
  quiero decir que una tarea está bloqueada por otras,
  para que se vea qué hay que terminar antes.

  «Bloqueada por» es un campo más de la edición de E4-2 (D78): se envía con
  los demás campos y la revisión, pide `WriteIssues` y emite su
  `IssueFieldChanged` con las tareas de antes y las de después. Quien no lo
  envía no lo cambia.

  Bloquean las tareas del mismo proyecto, de cualquier tipo, hasta 20. Una
  tarea no se bloquea a sí misma, ni directamente ni a través de otras: si
  A espera a B, B no puede esperar a A. Es información, no un candado: una
  tarea bloqueada se puede mover igual. Al eliminar una tarea, deja de
  bloquear a las demás.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Diseñar la pantalla"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Entrar con contraseña"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"

  Escenario: Una tarea nueva no está bloqueada
    Entonces a la tarea "PC-1" no la bloquea ninguna

  Escenario: Un miembro dice qué bloquea a una tarea
    Cuando "luis" marca la tarea "PC-3" como bloqueada por "PC-2, PC-1"
    Entonces a la tarea "PC-3" la bloquean "PC-1, PC-2"
    Y la tarea "PC-3" está en la revisión 2
    Y se emite un "IssueFieldChanged" de lo que bloquea de ninguna a "PC-1, PC-2"

  Escenario: Quitar lo que bloquea a una tarea
    Dado que "luis" marcó la tarea "PC-3" como bloqueada por "PC-1, PC-2"
    Cuando "luis" marca la tarea "PC-3" como bloqueada por "PC-2"
    Entonces a la tarea "PC-3" la bloquean "PC-2"
    Y se emite un "IssueFieldChanged" de lo que bloquea de "PC-1, PC-2" a "PC-2"

  Escenario: Editar otro campo conserva lo que la bloquea
    Dado que "luis" marcó la tarea "PC-3" como bloqueada por "PC-1"
    Cuando "luis" edita la tarea "PC-3" y le pone 3 puntos
    Entonces la tarea "PC-3" tiene 3 puntos
    Y a la tarea "PC-3" la bloquean "PC-1"

  Escenario: Mover una tarea bloqueada no lo impide ni la desbloquea
    Dado que "luis" marcó la tarea "PC-3" como bloqueada por "PC-1"
    Cuando "luis" mueve la tarea "PC-3" de "Por hacer" a "En curso"
    Entonces la tarea "PC-3" está en el estado "En curso"
    Y a la tarea "PC-3" la bloquean "PC-1"

  Escenario: Una tarea no se bloquea a sí misma
    Cuando "luis" marca la tarea "PC-3" como bloqueada por "PC-3"
    Entonces la operación se rechaza porque una tarea no se bloquea a sí misma
    Y a la tarea "PC-3" no la bloquea ninguna

  Escenario: Dos tareas no se esperan una a la otra
    Dado que "luis" marcó la tarea "PC-2" como bloqueada por "PC-1"
    Cuando "luis" marca la tarea "PC-1" como bloqueada por "PC-2"
    Entonces la operación se rechaza porque las tareas se esperarían en círculo
    Y a la tarea "PC-1" no la bloquea ninguna

  Escenario: Tampoco a través de otras
    Dado que "luis" marcó la tarea "PC-2" como bloqueada por "PC-1"
    Y que "luis" marcó la tarea "PC-3" como bloqueada por "PC-2"
    Cuando "luis" marca la tarea "PC-1" como bloqueada por "PC-3"
    Entonces la operación se rechaza porque las tareas se esperarían en círculo

  Escenario: La misma tarea dos veces cuenta una
    Cuando "luis" marca la tarea "PC-3" como bloqueada por "PC-1, PC-1"
    Entonces a la tarea "PC-3" la bloquean "PC-1"

  Escenario: Una tarea de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "OT" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "OT" una tarea de tipo tarea con el título "De otro proyecto"
    Cuando "luis" marca la tarea "PC-3" como bloqueada por "OT-1"
    Entonces la operación se rechaza porque la tarea que bloquea no se encuentra

  Escenario: Una tarea eliminada deja de bloquear
    Dado que "luis" marcó la tarea "PC-3" como bloqueada por "PC-1, PC-2"
    Y "luis" elimina la tarea "PC-1"
    Entonces a la tarea "PC-3" la bloquean "PC-2"

  Escenario: Una tarea lleva hasta 20 tareas que la bloquean
    Cuando "luis" marca la tarea "PC-3" como bloqueada por 21 tareas nuevas
    Entonces la operación se rechaza porque la bloquean más de 20 tareas

  Escenario: Quien solo lee no lo cambia
    Cuando "sara" marca la tarea "PC-3" como bloqueada por "PC-1"
    Entonces la operación se rechaza porque no tiene permiso
    Y a la tarea "PC-3" no la bloquea ninguna
