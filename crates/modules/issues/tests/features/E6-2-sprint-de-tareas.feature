# language: es
@E6-2
Característica: Planificar una tarea en un sprint
  Como miembro del proyecto
  quiero poner una tarea en un sprint, cambiarla de sprint o sacarla de él,
  para planificar lo que el equipo hará en cada iteración.

  El sprint es un campo más de la edición de E4-2 (D55): se envía con los
  demás campos y la revisión, pide `WriteIssues` y emite su
  `IssueFieldChanged` con el sprint de antes y el de después.

  Solo una historia, una tarea o un error llevan sprint. Una épica no se
  planifica en un sprint, y una subtarea no tiene sprint propio: está donde
  esté su padre. El sprint lo pregunta issues a planning («¿qué es este
  sprint en este proyecto?»): tiene que ser un sprint del proyecto,
  planificado o activo; uno de otro proyecto no se encuentra y a uno cerrado
  no va ninguna tarea. Un sprint que la tarea ya tenía no se vuelve a
  preguntar.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que el proyecto "PC" tiene los sprints "PC Sprint 1" y "PC Sprint 2"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso a la aplicación"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Entrar con contraseña"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Formulario" y como padre la tarea "PC-2"

  Escenario: Un miembro planifica una historia en un sprint
    Cuando "luis" planifica la tarea "PC-2" en el sprint "PC Sprint 1"
    Entonces la tarea "PC-2" está en el sprint "PC Sprint 1"
    Y la tarea "PC-2" está en la revisión 2
    Y se emite un "IssueFieldChanged" del sprint de ninguno a "PC Sprint 1"

  Escenario: Cambiar la tarea de sprint
    Dado que "luis" planificó la tarea "PC-2" en el sprint "PC Sprint 1"
    Cuando "luis" planifica la tarea "PC-2" en el sprint "PC Sprint 2"
    Entonces la tarea "PC-2" está en el sprint "PC Sprint 2"
    Y se emite un "IssueFieldChanged" del sprint de "PC Sprint 1" a "PC Sprint 2"

  Escenario: Sacar la tarea de su sprint la devuelve al backlog
    Dado que "luis" planificó la tarea "PC-2" en el sprint "PC Sprint 1"
    Cuando "luis" saca la tarea "PC-2" de su sprint
    Entonces la tarea "PC-2" no tiene sprint
    Y se emite un "IssueFieldChanged" del sprint de "PC Sprint 1" a ninguno

  Escenario: Una tarea nueva nace sin sprint
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la tarea "PC-4" no tiene sprint

  Escenario: Una épica no se planifica en un sprint
    Cuando "luis" planifica la tarea "PC-1" en el sprint "PC Sprint 1"
    Entonces la operación se rechaza porque una épica no lleva sprint
    Y la tarea "PC-1" no tiene sprint

  Escenario: Una subtarea no tiene sprint propio
    Cuando "luis" planifica la tarea "PC-3" en el sprint "PC Sprint 1"
    Entonces la operación se rechaza porque una subtarea está en el sprint de su padre
    Y la tarea "PC-3" no tiene sprint

  Escenario: Un sprint de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "OT" con la plantilla Scrum en español
    Y que el proyecto "OT" tiene el sprint "OT Sprint 1"
    Cuando "luis" planifica la tarea "PC-2" en el sprint "OT Sprint 1"
    Entonces la operación se rechaza porque el sprint no se encuentra
    Y la tarea "PC-2" no tiene sprint

  Escenario: Un sprint que no existe no se encuentra
    Cuando "luis" planifica la tarea "PC-2" en un sprint que no existe
    Entonces la operación se rechaza porque el sprint no se encuentra

  Escenario: A un sprint cerrado no va ninguna tarea
    Dado que el sprint "PC Sprint 2" del proyecto "PC" está cerrado
    Cuando "luis" planifica la tarea "PC-2" en el sprint "PC Sprint 2"
    Entonces la operación se rechaza porque el sprint está cerrado
    Y la tarea "PC-2" no tiene sprint

  Escenario: Editar otro campo conserva el sprint aunque se haya cerrado
    Dado que "luis" planificó la tarea "PC-2" en el sprint "PC Sprint 1"
    Y que el sprint "PC Sprint 1" del proyecto "PC" está cerrado
    Cuando "luis" edita la tarea "PC-2" y le pone 3 puntos
    Entonces la tarea "PC-2" tiene 3 puntos
    Y la tarea "PC-2" está en el sprint "PC Sprint 1"

  Escenario: Quien solo lee no planifica
    Cuando "sara" planifica la tarea "PC-2" en el sprint "PC Sprint 1"
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-2" no tiene sprint
