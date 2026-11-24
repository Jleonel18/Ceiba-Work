# language: es
@E4-4
Característica: Comentar una tarea
  Como miembro del proyecto
  quiero comentar una tarea.

  Comentar pide `WriteIssues`, que tienen el admin y el miembro del proyecto
  y no quien solo lee (D26); al guardar se mira además la copia de los
  escritores de issues (D46), con la misma recomprobación. Quien no es
  miembro no encuentra el proyecto; una tarea eliminada (D48) o de otro
  proyecto no se encuentra.

  El cuerpo es Markdown y se guarda tal como se escribió. Uno con solo
  espacios o saltos de línea está vacío, y uno de más de 10 000 caracteres
  se rechaza. El autor es quien comenta, el identificador lo genera la
  aplicación y la fecha de creación va en UTC.

  Comentar no sube la revisión de la tarea ni cambia su última
  actualización: una edición abierta antes sigue valiendo (D45).

  El MVP no tiene menciones (D23), ni comentarios editables o borrables.
  Listar los comentarios los devuelve del más viejo al más nuevo.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"

  Escenario: Un miembro comenta una tarea y el comentario queda guardado
    Cuando "luis" comenta en la tarea "PC-1" con el texto "Listo para revisar"
    Entonces la tarea "PC-1" tiene un comentario de "luis" con el texto "Listo para revisar"
    Y la tarea "PC-1" está en la revisión 1
    Y se emite el evento "CommentAdded" por "luis" para la tarea "PC-1"

  Escenario: El Markdown se guarda tal como se escribió
    Cuando "luis" comenta en la tarea "PC-1" con el texto "**Negrita** y `código`"
    Entonces la tarea "PC-1" tiene un comentario de "luis" con el texto "**Negrita** y `código`"

  Escenario: Las menciones se guardan como texto en el MVP
    # Las menciones llegan con los avisos (E9, D23): aquí no se resuelven
    # ni avisan a nadie.
    Cuando "luis" comenta en la tarea "PC-1" con el texto "@sara revísalo"
    Entonces la tarea "PC-1" tiene un comentario de "luis" con el texto "@sara revísalo"

  Escenario: La fecha de creación y el autor no los elige quien comenta
    Cuando "luis" comenta en la tarea "PC-1" con el texto "Listo para revisar"
    Entonces el comentario de "luis" en la tarea "PC-1" lleva la fecha del reloj en UTC

  Escenario: Un comentario de solo espacios está vacío
    Cuando "luis" comenta en la tarea "PC-1" con un texto de solo espacios y saltos de línea
    Entonces la operación se rechaza porque el comentario está vacío
    Y la tarea "PC-1" no tiene comentarios

  Escenario: Un comentario de más de 10 000 caracteres se rechaza
    Cuando "luis" comenta en la tarea "PC-1" con un texto de 10001 caracteres
    Entonces la operación se rechaza porque el comentario tiene más de 10 000 caracteres
    Y la tarea "PC-1" no tiene comentarios

  Escenario: El tope cuenta caracteres, no bytes
    # 10 000 caracteres con acentos y emoji ocupan más de 10 000 bytes.
    Cuando "luis" comenta en la tarea "PC-1" con un texto de 10000 caracteres acentuados
    Entonces la tarea "PC-1" tiene un comentario de "luis"

  Escenario: Los comentarios se leen del más viejo al más nuevo
    Dado que "luis" comentó en la tarea "PC-1" con el texto "Primero"
    Y que el reloj avanza un segundo
    Y que "marta" comentó en la tarea "PC-1" con el texto "Segundo"
    Cuando "sara" consulta los comentarios de la tarea "PC-1"
    Entonces ve estos comentarios:
      | autor  | texto   |
      | luis   | Primero |
      | marta  | Segundo |

  Escenario: Quien solo lee ve los comentarios
    Dado que "luis" comentó en la tarea "PC-1" con el texto "Listo para revisar"
    Cuando "sara" consulta los comentarios de la tarea "PC-1"
    Entonces ve estos comentarios:
      | autor | texto              |
      | luis  | Listo para revisar |

  Escenario: Quien solo lee no comenta
    Cuando "sara" comenta en la tarea "PC-1" con el texto "Yo también"
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-1" no tiene comentarios

  Escenario: Comentar no sube la revisión y una edición abierta antes se guarda
    Cuando "luis" comenta en la tarea "PC-1" con el texto "Listo para revisar"
    Y "marta" edita la tarea "PC-1" con la revisión 1 y el título "Publicar la versión"
    Entonces la tarea "PC-1" tiene el título "Publicar la versión"
    Y la tarea "PC-1" está en la revisión 2

  Escenario: Quien pierde el permiso mientras comenta no guarda el comentario
    Dado que "marta" le quita a "luis" el permiso de escribir en el proyecto "PC" justo después de que se le pregunte
    Y que la copia de issues ya sabe que "luis" no puede escribir en el proyecto "PC"
    Cuando "luis" comenta en la tarea "PC-1" con el texto "Listo para revisar"
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-1" no tiene comentarios

  Escenario: Una copia desactualizada no impide comentar a quien sí puede
    Dado que la copia de issues ya sabe que "luis" no puede escribir en el proyecto "PC"
    Cuando "luis" comenta en la tarea "PC-1" con el texto "Listo para revisar"
    Entonces la tarea "PC-1" tiene un comentario de "luis" con el texto "Listo para revisar"
    Y la copia de issues sabe que "luis" puede escribir en el proyecto "PC"

  Escenario: Quien no es miembro no encuentra el proyecto
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" comenta en la tarea "PC-1" con el texto "Listo para revisar"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: La tarea de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Cuando "luis" comenta en el proyecto "PC" en la tarea "WEB-1" con el texto "Listo para revisar"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: Una tarea eliminada no admite comentarios
    Cuando "luis" elimina la tarea "PC-1"
    Y "luis" comenta en la tarea "PC-1" con el texto "Listo para revisar"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: Los comentarios de una tarea eliminada no se leen
    Cuando "luis" comenta en la tarea "PC-1" con el texto "Listo para revisar"
    Y "luis" elimina la tarea "PC-1"
    Y "marta" consulta los comentarios de la tarea "PC-1"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: Comentar y eliminar la tarea a la vez: nunca se comenta una tarea ya eliminada
    # El guardado toma el mismo bloqueo por proyecto que eliminar (D48): o el
    # comentario se guarda antes de la eliminación, o se rechaza.
    Cuando "luis" comenta en la tarea "PC-1" a la vez que "marta" elimina la tarea "PC-1"
    Entonces el comentario no se guardó en una tarea que ya estaba eliminada
    Y la tarea "PC-1" está eliminada

  Escenario: Comentar dos veces deja los dos comentarios
    Cuando "luis" comenta en la tarea "PC-1" con el texto "Primero"
    Y "luis" comenta en la tarea "PC-1" con el texto "Segundo"
    Entonces la tarea "PC-1" tiene 2 comentarios
