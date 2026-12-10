# language: es
@E5-4
Característica: Ordenar tareas en el proyecto
  Como miembro del proyecto
  quiero cambiar el orden de las tareas en el tablero.

  `Rank` es una posición fraccionaria de texto para todo el proyecto (D54).
  Cada columna muestra sus tareas por rango. La petición indica la vecina y el
  servidor calcula el rango. Reordenar sin cambiar el estado no sube la revisión
  ni cambia `updated_at`; `IssueRanked` no forma parte del historial.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"

  Escenario: Mover a otra columna después de una tarjeta cambia estado y orden
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Preparar la versión"
    Y "luis" mueve la tarea "PC-2" de "Por hacer" a "En curso"
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso" después de "PC-2"
    Entonces la tarea "PC-1" está en el estado "En curso"
    Y la tarea "PC-1" queda justo debajo de "PC-2" en la columna "En curso"
    Y la tarea "PC-1" está en la revisión 2
    Y se emite el evento "IssueTransitioned" de "Por hacer" a "En curso" por "luis" para la tarea "PC-1"
    Y se emite el evento "IssueRanked" por "luis" para la tarea "PC-1"

  Escenario: Reordenar dentro de una columna no sube la revisión
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Preparar la versión"
    Cuando "luis" reordena la tarea "PC-1" en la columna "Por hacer" después de "PC-2"
    Entonces la tarea "PC-1" está en la revisión 1
    Y no se emite el evento "IssueTransitioned"
    Y se emite el evento "IssueRanked" por "luis" para la tarea "PC-1"

  Escenario: Poner una tarea arriba del todo con before
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Preparar la versión"
    Cuando "luis" reordena la tarea "PC-2" en la columna "Por hacer" antes de "PC-1"
    Entonces la tarea "PC-2" queda justo encima de "PC-1" en la columna "Por hacer"

  Escenario: Reordenar dentro de una columna que se está retirando se admite
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Preparar la versión"
    Y que el estado "Por hacer" del proyecto "PC" se está retirando
    Cuando "luis" reordena la tarea "PC-1" en la columna "Por hacer" después de "PC-2"
    Entonces la tarea "PC-1" queda justo debajo de "PC-2" en la columna "Por hacer"
    Y la tarea "PC-1" está en la revisión 1
    Y se emite el evento "IssueRanked" por "luis" para la tarea "PC-1"

  Escenario: Una columna de destino vacía conserva el rango sin vecina
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso" sin vecina
    Entonces la tarea "PC-1" está en el estado "En curso"
    Y la tarea "PC-1" conserva su rango original
    Y no se emite el evento "IssueRanked"

  Escenario: Una vecina en otro estado produce changed_meanwhile sin cambios ni eventos
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Preparar la versión"
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso" después de "PC-2"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y la tarea "PC-1" está en el estado "Por hacer"
    Y la tarea "PC-1" está en la revisión 1
    Y no se emite el evento "IssueTransitioned"
    Y no se emite el evento "IssueRanked"

  Escenario: Una vecina borrada produce changed_meanwhile sin cambios ni eventos
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Preparar la versión"
    Y "luis" elimina la tarea "PC-2"
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso" después de "PC-2"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y la tarea "PC-1" está en el estado "Por hacer"
    Y la tarea "PC-1" está en la revisión 1
    Y no se emite el evento "IssueTransitioned"
    Y no se emite el evento "IssueRanked"

  Escenario: Una vecina de otro proyecto produce changed_meanwhile sin cambios ni eventos
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso" después de "WEB-1"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y la tarea "PC-1" está en el estado "Por hacer"
    Y la tarea "PC-1" está en la revisión 1
    Y no se emite el evento "IssueTransitioned"
    Y no se emite el evento "IssueRanked"

  Escenario: La propia tarea no puede ser su vecina
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso" después de "PC-1"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y la tarea "PC-1" está en el estado "Por hacer"
    Y la tarea "PC-1" está en la revisión 1
    Y no se emite el evento "IssueTransitioned"
    Y no se emite el evento "IssueRanked"

  Escenario: Quien solo lee no puede reordenar
    Cuando "sara" reordena la tarea "PC-1" en la columna "Por hacer" después de "PC-1"
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-1" está en la revisión 1
    Y no se emite el evento "IssueRanked"

  Escenario: Quien no es miembro no encuentra el proyecto al reordenar
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" reordena la tarea "PC-1" en la columna "Por hacer" después de "PC-1"
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Y no se emite el evento "IssueRanked"

  Escenario: Una tarea nueva queda al final de su columna
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Preparar la versión"
    Entonces la tarea "PC-2" queda al final de la columna "Por hacer"

  Escenario: IssueRanked no aparece en el historial de la tarea
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Preparar la versión"
    Cuando "luis" reordena la tarea "PC-1" en la columna "Por hacer" después de "PC-2"
    Y "sara" consulta el historial de la tarea "PC-1"
    Entonces ve este historial de la tarea "PC-1":
      | tipo        | actor | campo | antes | después | origen | destino |
      | IssueCreated | luis  |       |       |         |        |         |