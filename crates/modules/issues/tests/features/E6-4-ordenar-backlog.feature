# language: es
@E6-4
Característica: Ordenar el backlog
  Como miembro del proyecto
  quiero ordenar el backlog arrastrando las tareas
  para decidir qué se hará antes.

  La vista del backlog muestra el sprint activo, los sprints planificados y
  el backlog (las tareas sin sprint), cada uno en el orden del proyecto: el
  mismo `Rank` del tablero (D54, D57). Al ordenar, la petición dice junto a
  qué tarea cae, `after` o `before`, y el servidor calcula el rango. La
  vecina tiene que estar en el mismo sitio que la tarea: en su sprint, o en
  el backlog si no tiene ninguno, en cualquier estado. Ordenar no cambia el
  estado, no sube la revisión ni cambia `updated_at`, y emite `IssueRanked`.
  Las épicas y las subtareas no están en la vista del backlog: ni se ordenan
  en ella ni son vecinas.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que el proyecto "PC" tiene los sprints "PC Sprint 1" y "PC Sprint 2"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Entrar con contraseña"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo error con el título "El menú no abre"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Medir el tiempo de carga"
    Y que "luis" planificó la tarea "PC-3" en el sprint "PC Sprint 1"

  Escenario: Ordenar una tarea del backlog después de otra
    Cuando "luis" ordena en el backlog la tarea "PC-1" después de "PC-2"
    Entonces el backlog del proyecto "PC" tiene las tareas "PC-2", "PC-1" y "PC-4"
    Y la tarea "PC-1" queda justo debajo de "PC-2" en la columna "Por hacer"
    Y la tarea "PC-1" está en la revisión 1
    Y la tarea "PC-1" está en el estado "Por hacer"
    Y no se emite el evento "IssueTransitioned"
    Y se emite el evento "IssueRanked" por "luis" para la tarea "PC-1"

  Escenario: Poner una tarea arriba del todo del backlog con before
    Cuando "luis" ordena en el backlog la tarea "PC-4" antes de "PC-1"
    Entonces el backlog del proyecto "PC" tiene las tareas "PC-4", "PC-1" y "PC-2"

  Escenario: La vecina puede estar en otro estado
    Dado "luis" mueve la tarea "PC-2" de "Por hacer" a "En curso"
    Cuando "luis" ordena en el backlog la tarea "PC-1" después de "PC-2"
    Entonces el backlog del proyecto "PC" tiene las tareas "PC-2", "PC-1" y "PC-4"
    Y la tarea "PC-1" está en el estado "Por hacer"
    Y la tarea "PC-1" está en la revisión 1

  Escenario: Ordenar las tareas de un sprint
    Dado que "luis" planificó la tarea "PC-4" en el sprint "PC Sprint 1"
    Cuando "luis" ordena en el backlog la tarea "PC-3" después de "PC-4"
    Entonces el sprint "PC Sprint 1" tiene las tareas "PC-4" y "PC-3"
    Y se emite el evento "IssueRanked" por "luis" para la tarea "PC-3"

  Escenario: Ordenar en una columna que se está retirando se admite
    Dado que el estado "Por hacer" del proyecto "PC" se está retirando
    Cuando "luis" ordena en el backlog la tarea "PC-1" después de "PC-4"
    Entonces el backlog del proyecto "PC" tiene las tareas "PC-2", "PC-4" y "PC-1"
    Y se emite el evento "IssueRanked" por "luis" para la tarea "PC-1"

  Escenario: Una vecina de un sprint produce changed_meanwhile para una tarea del backlog
    Cuando "luis" ordena en el backlog la tarea "PC-1" después de "PC-3"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y el backlog del proyecto "PC" tiene las tareas "PC-1", "PC-2" y "PC-4"
    Y no se emite el evento "IssueRanked"

  Escenario: Una vecina del backlog produce changed_meanwhile para una tarea de un sprint
    Cuando "luis" ordena en el backlog la tarea "PC-3" antes de "PC-1"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y no se emite el evento "IssueRanked"

  Escenario: Una vecina de otro sprint produce changed_meanwhile
    Dado que "luis" planificó la tarea "PC-4" en el sprint "PC Sprint 2"
    Cuando "luis" ordena en el backlog la tarea "PC-3" después de "PC-4"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y no se emite el evento "IssueRanked"

  Escenario: Una vecina borrada produce changed_meanwhile
    Dado "luis" elimina la tarea "PC-2"
    Cuando "luis" ordena en el backlog la tarea "PC-1" después de "PC-2"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y no se emite el evento "IssueRanked"

  Escenario: La propia tarea no puede ser su vecina
    Cuando "luis" ordena en el backlog la tarea "PC-1" después de "PC-1"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y no se emite el evento "IssueRanked"

  Escenario: Una vecina de otro proyecto produce changed_meanwhile
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Cuando "luis" ordena en el backlog la tarea "PC-1" después de "WEB-1"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y no se emite el evento "IssueRanked"

  Escenario: Sin hueco entre la vecina y la siguiente, el rango está agotado
    Dado que en el backlog del proyecto "PC" las tareas "PC-100" y "PC-101" no dejan hueco entre ellas
    Cuando "luis" ordena en el backlog la tarea "PC-1" después de "PC-100"
    Entonces la operación se rechaza porque el rango está agotado
    Y la tarea "PC-1" está en la revisión 1
    Y no se emite el evento "IssueRanked"

  Escenario: Una épica o una subtarea no se ordenan en el backlog
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Firmar el paquete" y como padre la tarea "PC-1"
    Cuando "luis" ordena en el backlog la tarea "PC-5" después de "PC-1"
    Entonces la operación se rechaza porque la tarea no se ordena en el backlog
    Cuando "luis" ordena en el backlog la tarea "PC-6" después de "PC-1"
    Entonces la operación se rechaza porque la tarea no se ordena en el backlog
    Y no se emite el evento "IssueRanked"

  Escenario: Una épica o una subtarea no son vecinas en el backlog
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Firmar el paquete" y como padre la tarea "PC-1"
    Cuando "luis" ordena en el backlog la tarea "PC-2" después de "PC-5"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Cuando "luis" ordena en el backlog la tarea "PC-2" antes de "PC-6"
    Entonces la operación se rechaza porque la tarea cambió mientras tanto
    Y no se emite el evento "IssueRanked"

  Escenario: Quien solo lee no puede ordenar el backlog
    Cuando "sara" ordena en el backlog la tarea "PC-1" después de "PC-2"
    Entonces la operación se rechaza porque no tiene permiso
    Y no se emite el evento "IssueRanked"

  Escenario: Quien no es miembro no encuentra el proyecto al ordenar el backlog
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" ordena en el backlog la tarea "PC-1" después de "PC-2"
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Y no se emite el evento "IssueRanked"

  Escenario: Ordenar el backlog no entra en el historial
    Cuando "luis" ordena en el backlog la tarea "PC-1" después de "PC-2"
    Y "sara" consulta el historial de la tarea "PC-1"
    Entonces ve este historial de la tarea "PC-1":
      | tipo         | actor | campo | antes | después | origen | destino |
      | IssueCreated | luis  |       |       |         |        |         |
