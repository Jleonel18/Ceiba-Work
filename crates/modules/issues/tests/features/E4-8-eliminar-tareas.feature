# language: es
@E4-8
Característica: Eliminar una tarea
  Como miembro del proyecto
  quiero eliminar una tarea.

  Eliminar pide `DeleteIssues`, que tienen el admin y el miembro del proyecto
  y no quien solo lee (D26); al guardar se mira además la copia de los
  escritores de issues (D46). El borrado es lógico (D48): la tarea deja de
  verse, no vale como padre, no cuenta para retirar un estado y su número no
  vuelve a usarse. Emite `IssueDeleted`.

  Una tarea con hijas que se ven no se elimina: hay que eliminarlas o
  cambiarles el padre antes. Eliminar no compara la revisión: si la tarea
  sigue viéndose, se elimina.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"

  Escenario: Un miembro elimina una tarea y deja de verse
    Cuando "luis" elimina la tarea "PC-2"
    Entonces la tarea "PC-2" está eliminada
    Y se emite el evento "IssueDeleted" por "luis" para la tarea número 2 con el título "Publicar la aplicación"
    Cuando "marta" consulta las tareas del proyecto "PC"
    Entonces ve estas tareas:
      | clave | tipo  | título | estado    |
      | PC-1  | épica | Acceso | Por hacer |

  Escenario: El número de una tarea eliminada no vuelve a usarse
    Cuando "luis" elimina la tarea "PC-2"
    Y "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Escribir la guía"
    Entonces existe en el proyecto "PC" la tarea "PC-3" de tipo tarea con el título "Escribir la guía"

  Escenario: Se elimina aunque alguien la haya editado entretanto
    Cuando "marta" edita la tarea "PC-2" con la revisión 1 y el título "Publicar la versión"
    Y "luis" elimina la tarea "PC-2"
    Entonces la tarea "PC-2" está eliminada

  Escenario: Una tarea con hijas no se elimina
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión" y como padre la tarea "PC-1"
    Cuando "luis" elimina la tarea "PC-1"
    Entonces la operación se rechaza porque la tarea tiene hijas
    Y la tarea "PC-1" no está eliminada
    Y no se emite el evento "IssueDeleted"

  Escenario: Una tarea con subtareas no se elimina
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Firmar el paquete" y como padre la tarea "PC-2"
    Cuando "luis" elimina la tarea "PC-2"
    Entonces la operación se rechaza porque la tarea tiene hijas

  Escenario: Eliminadas las hijas, el padre se puede eliminar
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión" y como padre la tarea "PC-1"
    Cuando "luis" elimina la tarea "PC-3"
    Y "luis" elimina la tarea "PC-1"
    Entonces la tarea "PC-1" está eliminada

  Escenario: Eliminar dos veces la misma tarea
    Cuando "luis" elimina la tarea "PC-2"
    Y "marta" elimina la tarea "PC-2"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: Una tarea eliminada no se edita
    Cuando "luis" elimina la tarea "PC-2"
    Y "marta" edita la tarea "PC-2" con la revisión 1 y el título "Publicar la versión"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: Una tarea eliminada no se mueve
    Cuando "luis" elimina la tarea "PC-2"
    Y "marta" mueve la tarea "PC-2" de "Por hacer" a "En curso"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: Una tarea eliminada no vale como padre
    Cuando "luis" elimina la tarea "PC-1"
    Y "luis" crea en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión" y como padre la tarea "PC-1"
    Entonces la operación se rechaza porque la tarea padre no se encuentra

  Escenario: Una tarea eliminada no cuenta al retirar su estado
    Cuando "luis" elimina la tarea "PC-1"
    Y "luis" elimina la tarea "PC-2"
    Y se pide retirar el estado "Por hacer" del proyecto "PC" con la marca 2
    Entonces el estado "Por hacer" del proyecto "PC" queda retirado con la marca 2

  Escenario: Eliminar el padre y crearle una hija a la vez: nunca ganan los dos
    Cuando "luis" elimina la tarea "PC-1" a la vez que "marta" le crea una historia hija
    Entonces solo una de las dos operaciones sale adelante

  Escenario: Quien pierde el permiso mientras elimina no elimina la tarea
    Dado que "marta" le quita a "luis" el permiso de escribir en el proyecto "PC" justo después de que se le pregunte
    Y que la copia de issues ya sabe que "luis" no puede escribir en el proyecto "PC"
    Cuando "luis" elimina la tarea "PC-2"
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-2" no está eliminada

  Escenario: Quien solo lee no elimina
    Cuando "sara" elimina la tarea "PC-2"
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: Quien no es miembro no encuentra el proyecto
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" elimina la tarea "PC-2"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: La tarea de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Cuando "luis" elimina en el proyecto "PC" la tarea "WEB-1"
    Entonces la operación se rechaza porque la tarea no se encuentra
