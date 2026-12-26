# language: es
@E8-4
Característica: Cambiar o eliminar muchas tareas a la vez
  Como miembro del proyecto
  quiero cambiar o eliminar varias tareas de una vez.

  Las dos operaciones piden `DeleteIssues`, la fila «eliminar tareas y
  cambios en bloque» de la tabla (D26), y lo preguntan una vez antes de nada.
  Después cada tarea pasa por los mismos casos de uso que si se cambiara o se
  eliminara sola, así que valen sus reglas, sus eventos y sus comprobaciones.
  No es todo o nada: cada tarea acaba cambiada o rechazada con su motivo, en
  el orden en que se pidieron, y una repetida cuenta una vez. Como mucho, 200.

  Solo cambia lo elegido; el resto queda como esté en ese momento. Si la
  tarea cambió mientras tanto, se lee otra vez y se intenta una sola vez más.
  Cuando se elige también un estado, antes de mover se comprueba que lo demás
  se pueda cambiar, y se mueve primero: ni un cambio rechazado ni un
  movimiento rechazado tocan la tarea.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Escribir la guía"
    Y que el proyecto "PC" tiene el sprint "Sprint 1"
    Y que el proyecto "PC" tiene la versión "1.0"

  Escenario: Cambiar varias tareas a la vez, en el orden pedido
    Cuando "luis" cambia las tareas "PC-3" y "PC-2" del proyecto "PC" así:
      | campo     | valor |
      | prioridad | alta  |
    Entonces se cambian las tareas "PC-3" y "PC-2", en ese orden
    Y ninguna tarea se rechaza
    Y la tarea "PC-2" tiene prioridad "alta"
    Y la tarea "PC-3" tiene prioridad "alta"
    Y la tarea "PC-2" está en la revisión 2

  Escenario: Solo cambia el campo elegido
    Dado que "luis" asignó la tarea "PC-2" a "marta"
    Y que "luis" le puso a la tarea "PC-2" las etiquetas "backend"
    Cuando "luis" cambia las tareas "PC-2" del proyecto "PC" así:
      | campo     | valor |
      | prioridad | baja  |
    Entonces la tarea "PC-2" tiene prioridad "baja"
    Y la tarea "PC-2" está asignada a "marta"
    Y la tarea "PC-2" tiene las etiquetas "backend"
    Y la tarea "PC-2" tiene el título "Publicar la aplicación"

  Escenario: Vaciar campos
    Dado que "luis" cambió las tareas "PC-2" del proyecto "PC" así:
      | campo     | valor    |
      | asignado  | marta    |
      | prioridad | alta     |
      | sprint    | Sprint 1 |
      | versión   | 1.0      |
    Cuando "luis" cambia las tareas "PC-2" del proyecto "PC" así:
      | campo     | valor   |
      | asignado  | nadie   |
      | prioridad | ninguna |
      | sprint    | backlog |
      | versión   | ninguna |
    Entonces la tarea "PC-2" no tiene asignado
    Y la tarea "PC-2" no tiene prioridad
    Y la tarea "PC-2" no tiene sprint
    Y la tarea "PC-2" no tiene versión

  Escenario: Cambiar el estado y otros campos a la vez
    Cuando "luis" cambia las tareas "PC-2" y "PC-3" del proyecto "PC" así:
      | campo    | valor    |
      | estado   | En curso |
      | asignado | marta    |
    Entonces ninguna tarea se rechaza
    Y la tarea "PC-2" está en el estado "En curso"
    Y la tarea "PC-3" está en el estado "En curso"
    Y la tarea "PC-2" está asignada a "marta"
    Y se emiten 2 eventos "IssueTransitioned"

  Escenario: Añadir y quitar etiquetas conserva las demás
    Dado que "luis" le puso a la tarea "PC-2" las etiquetas "backend" y "web"
    Cuando "luis" cambia las tareas "PC-2" y "PC-3" del proyecto "PC" así:
      | campo            | valor   |
      | añadir etiquetas | urgente |
      | quitar etiquetas | BACKEND |
    Entonces la tarea "PC-2" tiene las etiquetas "urgente" y "web"
    Y la tarea "PC-3" tiene las etiquetas "urgente"

  Escenario: Añadir una etiqueta que ya tiene o quitar una que no tiene no cambia nada
    Dado que "luis" le puso a la tarea "PC-2" las etiquetas "Backend"
    Cuando "luis" cambia las tareas "PC-2" del proyecto "PC" así:
      | campo            | valor   |
      | añadir etiquetas | backend |
      | quitar etiquetas | web     |
    Entonces se cambian las tareas "PC-2", en ese orden
    Y ninguna tarea se rechaza
    Y la tarea "PC-2" está en la revisión 2
    Y la tarea "PC-2" tiene las etiquetas "Backend"

  Escenario: Demasiadas etiquetas solo rechaza esa tarea
    Dado que "luis" le puso a la tarea "PC-2" 10 etiquetas
    Cuando "luis" cambia las tareas "PC-2" y "PC-3" del proyecto "PC" así:
      | campo            | valor |
      | añadir etiquetas | otra  |
    Entonces la tarea "PC-2" se rechaza porque hay más de 10 etiquetas
    Y se cambian las tareas "PC-3", en ese orden

  Escenario: Lo que una tarea no admite no impide cambiar las demás
    Cuando "luis" cambia las tareas "PC-1" y "PC-2" del proyecto "PC" así:
      | campo  | valor    |
      | sprint | Sprint 1 |
    Entonces la tarea "PC-1" se rechaza porque una épica no lleva sprint
    Y se cambian las tareas "PC-2", en ese orden
    Y la tarea "PC-2" está en el sprint "Sprint 1"

  Escenario: Una tarea de otro proyecto, eliminada o que no existe no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Y que "marta" eliminó la tarea "PC-3"
    Cuando "luis" cambia las tareas "WEB-1", "PC-3", "PC-99" y "PC-2" del proyecto "PC" así:
      | campo     | valor |
      | prioridad | alta  |
    Entonces la tarea "WEB-1" se rechaza porque la tarea no se encuentra
    Y la tarea "PC-3" se rechaza porque la tarea no se encuentra
    Y la tarea "PC-99" se rechaza porque la tarea no se encuentra
    Y se cambian las tareas "PC-2", en ese orden
    Y la tarea "WEB-1" no tiene prioridad

  Escenario: Una tarea que ya está como se pide no emite nada
    Dado que "luis" cambió las tareas "PC-2" del proyecto "PC" así:
      | campo     | valor    |
      | estado    | En curso |
      | prioridad | alta     |
    Y que se anota lo que se había emitido
    Cuando "luis" cambia las tareas "PC-2" del proyecto "PC" así:
      | campo     | valor    |
      | estado    | En curso |
      | prioridad | alta     |
    Entonces se cambian las tareas "PC-2", en ese orden
    Y no se emite nada más
    Y la tarea "PC-2" está en la revisión 3

  Escenario: Cada tarea cambiada emite sus eventos y los tiene en su historial
    Cuando "luis" cambia las tareas "PC-2" y "PC-3" del proyecto "PC" así:
      | campo     | valor    |
      | estado    | En curso |
      | prioridad | alta     |
    Entonces se emiten 2 eventos "IssueFieldChanged"
    Y en el historial de la tarea "PC-2" consta que "luis" cambió "priority" y la movió
    Y en el historial de la tarea "PC-3" consta que "luis" cambió "priority" y la movió

  Escenario: Si alguien la cambió mientras tanto, se intenta otra vez sin pisarlo
    Dado que mientras se guarda la tarea "PC-2" alguien le cambia el título a "Publicar la versión"
    Cuando "luis" cambia las tareas "PC-2" del proyecto "PC" así:
      | campo     | valor |
      | prioridad | alta  |
    Entonces ninguna tarea se rechaza
    Y la tarea "PC-2" tiene el título "Publicar la versión"
    Y la tarea "PC-2" tiene prioridad "alta"

  Escenario: Se intenta una sola vez más
    Dado que mientras se guarda la tarea "PC-2" alguien le cambia el título a "Primero"
    Y que mientras se guarda la tarea "PC-2" alguien le cambia el título a "Segundo"
    Cuando "luis" cambia las tareas "PC-2" y "PC-3" del proyecto "PC" así:
      | campo     | valor |
      | prioridad | alta  |
    Entonces la tarea "PC-2" se rechaza porque la tarea cambió mientras tanto
    Y se cambian las tareas "PC-3", en ese orden
    Y la tarea "PC-2" tiene el título "Segundo"
    Y la tarea "PC-2" no tiene prioridad

  Escenario: Si la movieron mientras tanto, se mueve desde donde está
    Dado que mientras se mueve la tarea "PC-2" alguien la pasa a "Hecho"
    Cuando "luis" cambia las tareas "PC-2" del proyecto "PC" así:
      | campo  | valor    |
      | estado | En curso |
    Entonces ninguna tarea se rechaza
    Y la tarea "PC-2" está en el estado "En curso"

  Escenario: Si ya se movió y lo demás no se puede guardar, queda movida y se avisa
    Dado que mientras se guarda la tarea "PC-2" alguien le cambia el título a "Primero"
    Y que mientras se guarda la tarea "PC-2" alguien le cambia el título a "Segundo"
    Cuando "luis" cambia las tareas "PC-2" del proyecto "PC" así:
      | campo     | valor    |
      | estado    | En curso |
      | prioridad | alta     |
    Entonces la tarea "PC-2" se rechaza porque la tarea cambió mientras tanto
    Y la tarea "PC-2" está en el estado "En curso"
    Y la tarea "PC-2" no tiene prioridad

  Escenario: Un movimiento a un estado que se está retirando no toca la tarea
    Dado que el estado "Hecho" del proyecto "PC" se está retirando
    Cuando "luis" cambia las tareas "PC-2" del proyecto "PC" así:
      | campo     | valor |
      | estado    | Hecho |
      | prioridad | alta  |
    Entonces la tarea "PC-2" se rechaza porque el estado se está retirando
    Y la tarea "PC-2" no tiene prioridad
    Y la tarea "PC-2" está en el estado "Por hacer"
    Y la tarea "PC-2" está en la revisión 1

  Escenario: Un cambio rechazado no mueve la tarea
    Cuando "luis" cambia las tareas "PC-1" y "PC-2" del proyecto "PC" así:
      | campo  | valor    |
      | estado | En curso |
      | sprint | Sprint 1 |
    Entonces la tarea "PC-1" se rechaza porque una épica no lleva sprint
    Y la tarea "PC-1" está en el estado "Por hacer"
    Y la tarea "PC-2" está en el estado "En curso"
    Y la tarea "PC-2" está en el sprint "Sprint 1"

  Escenario: A quien no puede escribir no se le asigna, salvo que la tarea ya sea suya
    Dado que "marta" asignó la tarea "PC-2" a "luis"
    Y que "marta" cambió el papel de "luis" en el proyecto "PC" a solo lectura
    Cuando "marta" cambia las tareas "PC-2" y "PC-3" del proyecto "PC" así:
      | campo    | valor |
      | asignado | luis  |
    Entonces se cambian las tareas "PC-2", en ese orden
    Y la tarea "PC-3" se rechaza porque el asignado no puede escribir

  Escenario: Sin tareas no hay nada que cambiar
    Cuando "luis" cambia 0 tareas que no existen del proyecto "PC"
    Entonces la operación se rechaza porque no se ha elegido ninguna tarea

  Escenario: Se admiten 200 tareas
    Cuando "luis" cambia 200 tareas que no existen del proyecto "PC"
    Entonces se rechazan 200 tareas

  Escenario: No se admiten más de 200 tareas
    Cuando "luis" cambia 201 tareas que no existen del proyecto "PC"
    Entonces la operación se rechaza porque hay más de 200 tareas

  Escenario: Una tarea repetida cuenta una vez
    Cuando "luis" cambia 201 veces la tarea "PC-2" del proyecto "PC"
    Entonces se cambian las tareas "PC-2", en ese orden
    Y la tarea "PC-2" está en la revisión 2

  Escenario: Hay que pedir algún cambio
    Cuando "luis" cambia las tareas "PC-2" del proyecto "PC" sin pedir ningún cambio
    Entonces la operación se rechaza porque no se pide ningún cambio

  Escenario: Quien solo lee no cambia nada, y lo sabe antes que cualquier otra cosa
    Cuando "sara" cambia 0 tareas que no existen del proyecto "PC"
    Entonces la operación se rechaza porque no tiene permiso
    Cuando "sara" cambia las tareas "PC-2" del proyecto "PC" así:
      | campo     | valor |
      | prioridad | alta  |
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-2" no tiene prioridad

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "pedro" cambia las tareas "PC-2" del proyecto "PC" así:
      | campo     | valor |
      | prioridad | alta  |
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Eliminar varias tareas a la vez
    Cuando "luis" elimina las tareas "PC-3" y "PC-2" del proyecto "PC"
    Entonces se eliminan las tareas "PC-3" y "PC-2", en ese orden
    Y ninguna tarea se rechaza
    Y la tarea "PC-2" está eliminada
    Y la tarea "PC-3" está eliminada
    Y se emiten 2 eventos "IssueDeleted"

  Escenario: Eliminar un padre y sus hijas elegidas juntas, pedidos en cualquier orden
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión" y como padre la tarea "PC-1"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Validar la clave" y como padre la tarea "PC-4"
    Cuando "luis" elimina las tareas "PC-1", "PC-4" y "PC-5" del proyecto "PC"
    Entonces se eliminan las tareas "PC-1", "PC-4" y "PC-5", en ese orden
    Y ninguna tarea se rechaza
    Y la tarea "PC-1" está eliminada
    Y la tarea "PC-5" está eliminada

  Escenario: No se elimina lo que no se eligió
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Firmar el paquete" y como padre la tarea "PC-2"
    Cuando "luis" elimina las tareas "PC-2" y "PC-3" del proyecto "PC"
    Entonces la tarea "PC-2" se rechaza porque la tarea tiene hijas
    Y se eliminan las tareas "PC-3", en ese orden
    Y la tarea "PC-2" no está eliminada
    Y la tarea "PC-4" no está eliminada
    Y la tarea "PC-4" tiene como padre la tarea "PC-2"

  Escenario: Las que no se encuentran se rechazan al eliminar
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Y que "marta" eliminó la tarea "PC-3"
    Cuando "luis" elimina las tareas "WEB-1", "PC-3", "PC-99" y "PC-2" del proyecto "PC"
    Entonces la tarea "WEB-1" se rechaza porque la tarea no se encuentra
    Y la tarea "PC-3" se rechaza porque la tarea no se encuentra
    Y la tarea "PC-99" se rechaza porque la tarea no se encuentra
    Y se eliminan las tareas "PC-2", en ese orden
    Y la tarea "WEB-1" no está eliminada

  Escenario: Al eliminar, una repetida cuenta una vez
    Cuando "luis" elimina las tareas "PC-2" y "PC-2" del proyecto "PC"
    Entonces se eliminan las tareas "PC-2", en ese orden
    Y ninguna tarea se rechaza

  Escenario: Límites al eliminar
    Cuando "luis" elimina 0 tareas que no existen del proyecto "PC"
    Entonces la operación se rechaza porque no se ha elegido ninguna tarea
    Cuando "luis" elimina 201 tareas que no existen del proyecto "PC"
    Entonces la operación se rechaza porque hay más de 200 tareas

  Escenario: Quien solo lee no elimina
    Cuando "sara" elimina las tareas "PC-2" del proyecto "PC"
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-2" no está eliminada

  Escenario: Quien no es miembro no elimina ni encuentra el proyecto
    Cuando "pedro" elimina las tareas "PC-2" del proyecto "PC"
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Y la tarea "PC-2" no está eliminada
