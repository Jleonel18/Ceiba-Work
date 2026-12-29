# language: es
@E5-5
Característica: Soltar una tarjeta junto a una vecina de otro estado
  Como miembro del proyecto
  quiero cambiar el orden de las tareas en una columna que junta varios
  estados.

  En el tablero la vecina puede estar en otro estado que la tarea (D98):
  quien la suelta dice en cuál la ve y, si no lo dice, es el de destino. El
  servidor sigue rechazando una vecina que ya no está ahí.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Preparar la versión"
    Y "luis" mueve la tarea "PC-2" de "Por hacer" a "En curso"

  Escenario: Reordenar junto a una vecina de otro estado conserva el estado
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "Por hacer" después de "PC-2" viéndola en "En curso"
    Entonces la tarea "PC-1" está en el estado "Por hacer"
    Y la tarea "PC-1" queda justo debajo de "PC-2" en el proyecto
    Y la tarea "PC-1" está en la revisión 1
    Y se emite el evento "IssueRanked" por "luis" para la tarea "PC-1"

  Escenario: Cambiar de estado junto a una vecina de un tercer estado
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "Hecho" antes de "PC-2" viéndola en "En curso"
    Entonces la tarea "PC-1" está en el estado "Hecho"
    Y la tarea "PC-1" queda justo encima de "PC-2" en el proyecto

  Escenario: La vecina ya no está donde se la veía
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso" después de "PC-2" viéndola en "Hecho"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y la tarea "PC-1" está en el estado "Por hacer"

  Escenario: Sin decir dónde se la ve, se busca en el estado de destino
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "Por hacer" después de "PC-2"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
