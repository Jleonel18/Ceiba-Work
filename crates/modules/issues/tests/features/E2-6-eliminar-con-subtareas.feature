# language: es
@E2-6
Característica: Eliminar una tarea con sus subtareas
  Como admin del proyecto
  quiero decidir qué pasa con las subtareas al borrar una tarea.

  Si las reglas del proyecto lo dejan, eliminar una tarea elimina también
  sus subtareas, todo o nada. Quien elimina dice cuántas subtareas acepta
  perder: si la tarea tiene más, no se elimina nada (D86). Las hijas de una
  épica no son subtareas y siguen impidiendo eliminarla (D48).

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Firmar el paquete" y como padre la tarea "PC-1"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Subir el paquete" y como padre la tarea "PC-1"

  Escenario: Aceptando perder las subtareas, se eliminan con su tarea
    Cuando "luis" elimina la tarea "PC-1" con 2 subtareas
    Entonces la tarea "PC-1" está eliminada
    Y la tarea "PC-2" está eliminada
    Y la tarea "PC-3" está eliminada
    Y se emiten 3 eventos "IssueDeleted"

  Escenario: Si tiene más subtareas de las aceptadas, no se elimina nada
    Cuando "luis" elimina la tarea "PC-1" con 1 subtareas
    Entonces la operación se rechaza porque la tarea tiene hijas
    Y la tarea "PC-1" no está eliminada
    Y la tarea "PC-2" no está eliminada
    Y no se emite el evento "IssueDeleted"

  Escenario: Una subtarea eliminada antes no cuenta
    Dado que "luis" eliminó la tarea "PC-3"
    Cuando "luis" elimina la tarea "PC-1" con 1 subtareas
    Entonces la tarea "PC-1" está eliminada
    Y la tarea "PC-2" está eliminada

  Escenario: Si el proyecto lo impide, no se elimina nada
    Dado que el proyecto "PC" no deja borrar tareas con subtareas
    Cuando "luis" elimina la tarea "PC-1" con 2 subtareas
    Entonces la operación se rechaza porque la tarea tiene hijas
    Y la tarea "PC-1" no está eliminada

  Escenario: Las hijas de una épica no se eliminan con ella
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión" y como padre la tarea "PC-4"
    Cuando "luis" elimina la tarea "PC-4" con 5 subtareas
    Entonces la operación se rechaza porque la tarea tiene hijas
    Y la tarea "PC-5" no está eliminada
