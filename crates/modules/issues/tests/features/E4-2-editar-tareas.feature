# language: es
@E4-2
Característica: Editar los campos de una tarea
  Como miembro del proyecto
  quiero editar el asignado, la prioridad, los puntos, la épica, las etiquetas
  y las fechas de una tarea.

  Editar pide `WriteIssues`, que tienen el admin y el miembro del proyecto y
  no quien solo lee, y se pregunta a `projects` con `CheckProjectPermission`
  (D26), como crear. A quien se asigna tiene que poder escribir en el
  proyecto; quien ya estaba asignado se conserva aunque ya no pueda, para que
  su tarea se siga pudiendo editar. La épica sigue las mismas reglas que al
  crear (D40).

  Al guardar se mira además la copia de los escritores que issues guarda de
  cada proyecto (D46): si ya sabe que quien edita o el nuevo asignado no pueden
  escribir, no se guarda nada aunque la pregunta de antes lo permitiera.

  Cada campo que cambia emite su `IssueFieldChanged`, y la edición que
  cambia algo sube la revisión una sola vez, aunque cambie varios campos; una
  que no cambia nada no sube la revisión ni emite eventos. La edición se guarda solo si la tarea sigue en la revisión
  desde la que se hizo: de dos ediciones desde la misma revisión, una se
  guarda y la otra recibe «la tarea cambió mientras tanto».

  Quedan fuera de esta historia el sprint (S5) y la versión (fuera del MVP),
  cambiar el estado (E4-3) y eliminar (E4-8).

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso a la aplicación"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"

  Escenario: Un miembro edita todos los campos y la revisión sube
    Cuando "luis" edita la tarea "PC-2" así:
      | campo       | valor               |
      | título      | Publicar la versión |
      | prioridad   | alta                |
      | puntos      | 5                   |
      | épica       | PC-1                |
      | etiquetas   | backend, urgente    |
      | inicio      | 2026-12-01          |
      | vencimiento | 2026-12-31          |
    Entonces la tarea "PC-2" tiene el título "Publicar la versión"
    Y la tarea "PC-2" tiene prioridad "alta"
    Y la tarea "PC-2" tiene 5 puntos
    Y la tarea "PC-2" tiene como padre la tarea "PC-1"
    Y la tarea "PC-2" tiene las etiquetas "backend" y "urgente"
    Y la tarea "PC-2" tiene inicio el "2026-12-01" y vencimiento el "2026-12-31"
    Y la tarea "PC-2" está en la revisión 2

  Escenario: Un miembro asigna la tarea a otro miembro
    Cuando "luis" edita la tarea "PC-2" y le asigna a "marta"
    Entonces la tarea "PC-2" está asignada a "marta"

  Escenario: Editar sin cambiar nada no sube la revisión ni emite eventos
    Cuando "luis" edita la tarea "PC-2" sin cambiar nada
    Entonces la tarea "PC-2" está en la revisión 1
    Y no se emite el evento "IssueFieldChanged"

  Escenario: Cada campo que cambia emite su evento
    Cuando "luis" edita la tarea "PC-2" y le pone la prioridad "alta" y 3 puntos
    Entonces se emiten 2 eventos "IssueFieldChanged"

  Escenario: Cambiar la descripción emite su evento sin el texto
    Cuando "luis" edita la tarea "PC-2" y le pone la descripción "La clave del servidor es 1234"
    Y "luis" edita la tarea "PC-2" y le quita la descripción
    Entonces se emiten 2 eventos "IssueFieldChanged"
    Y ningún evento "IssueFieldChanged" de la descripción lleva su texto

  Escenario: Una épica no lleva puntos
    Cuando "luis" edita la tarea "PC-1" y le pone 3 puntos
    Entonces la operación se rechaza porque una épica no lleva puntos

  Escenario: El inicio no puede ser posterior al vencimiento
    Cuando "luis" edita la tarea "PC-2" con inicio "2026-12-31" y vencimiento "2026-12-01"
    Entonces la operación se rechaza porque el inicio es posterior al vencimiento

  Escenario: Una fecha mal escrita se rechaza
    Cuando "luis" edita la tarea "PC-2" con inicio "31/12/2026"
    Entonces la operación se rechaza porque la fecha no es válida

  Escenario: El asignado tiene que poder escribir en el proyecto
    Cuando "luis" edita la tarea "PC-2" y le asigna a "sara"
    Entonces la operación se rechaza porque el asignado no puede escribir

  Esquema del escenario: La tarea de quien ya no puede escribir se sigue editando
    Dado que "luis" asignó la tarea "PC-2" a "marta"
    Y que <qué pasó con marta>
    Y que la copia de issues ya sabe que "marta" no puede escribir en el proyecto "PC"
    Cuando "luis" edita la tarea "PC-2" con la revisión 2 y el título "Publicar la versión"
    Entonces la tarea "PC-2" tiene el título "Publicar la versión"
    Y la tarea "PC-2" está asignada a "marta"
    Y la tarea "PC-2" está en la revisión 3

    Ejemplos:
      | qué pasó con marta                                                    |
      | "marta" salió del proyecto "PC"                                       |
      | "luis" cambió el papel de "marta" en el proyecto "PC" a solo lectura  |

  Escenario: A quien salió del proyecto no se le vuelve a asignar una tarea
    Dado que "luis" asignó la tarea "PC-2" a "marta"
    Y que "marta" salió del proyecto "PC"
    Y que "luis" asignó la tarea "PC-2" a "luis"
    Cuando "luis" edita la tarea "PC-2" y le asigna a "marta"
    Entonces la operación se rechaza porque el asignado no puede escribir
    Y la tarea "PC-2" está asignada a "luis"

  Escenario: Las etiquetas se recortan y se ordenan
    Cuando "luis" edita la tarea "PC-2" y le pone las etiquetas " urgente ", "backend"
    Entonces la tarea "PC-2" tiene las etiquetas "backend" y "urgente"

  Escenario: Una etiqueta repetida sin distinguir mayúsculas se rechaza
    Cuando "luis" edita la tarea "PC-2" y le pone las etiquetas "backend", "Backend"
    Entonces la operación se rechaza porque la etiqueta está repetida

  Escenario: Se rechazan más de 10 etiquetas
    Cuando "luis" edita la tarea "PC-2" y le pone 11 etiquetas
    Entonces la operación se rechaza porque hay más de 10 etiquetas

  Escenario: Una etiqueta con coma se rechaza
    # La interfaz separa las etiquetas con comas: una que las lleve no se
    # podría volver a escribir sin partirla.
    Cuando "luis" edita la tarea "PC-2" y le pone las etiquetas "backend, urgente"
    Entonces la operación se rechaza porque las etiquetas no llevan comas

  Escenario: Se rechaza una etiqueta de más de 32 caracteres
    Cuando "luis" edita la tarea "PC-2" y le pone una etiqueta de 33 caracteres
    Entonces la operación se rechaza porque la etiqueta tiene más de 32 caracteres

  Escenario: Dos ediciones desde la misma revisión: solo una se guarda
    Cuando "luis" edita la tarea "PC-2" con la revisión 1 y el título "Publicar la versión"
    Y "marta" edita la tarea "PC-2" con la revisión 1 y el título "Publicar el sitio"
    Entonces la tarea "PC-2" tiene el título "Publicar la versión"
    Y la operación se rechaza porque la tarea cambió mientras tanto

  Escenario: Quien pierde el permiso mientras edita no guarda la edición
    # projects todavía le dejaba escribir al preguntarle, pero se lo quitó
    # justo después y la copia de los escritores de issues ya lo sabe (D46).
    Dado que "marta" le quita a "luis" el permiso de escribir en el proyecto "PC" justo después de que se le pregunte
    Y que la copia de issues ya sabe que "luis" no puede escribir en el proyecto "PC"
    Cuando "luis" edita la tarea "PC-2" y le pone la prioridad "alta" y 3 puntos
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-2" está en la revisión 1
    Y no se emite el evento "IssueFieldChanged"

  Escenario: El asignado que pierde el permiso mientras se edita no queda asignado
    Dado que "luis" le quita a "marta" el permiso de escribir en el proyecto "PC" justo después de que se le pregunte
    Y que la copia de issues ya sabe que "marta" no puede escribir en el proyecto "PC"
    Cuando "luis" edita la tarea "PC-2" y le asigna a "marta"
    Entonces la operación se rechaza porque el asignado no puede escribir
    Y la tarea "PC-2" está en la revisión 1

  Escenario: Una copia desactualizada no impide editar a quien sí puede
    Dado que la copia de issues ya sabe que "luis" no puede escribir en el proyecto "PC"
    Y que la copia de issues ya sabe que "marta" no puede escribir en el proyecto "PC"
    Cuando "luis" edita la tarea "PC-2" y le asigna a "marta"
    Entonces la tarea "PC-2" está asignada a "marta"
    Y la copia de issues sabe que "luis" puede escribir en el proyecto "PC"
    Y la copia de issues sabe que "marta" puede escribir en el proyecto "PC"

  Escenario: La copia de los escritores sigue lo que dice projects
    Cuando "marta" cambia el papel de "luis" en el proyecto "PC" a solo lectura
    Y issues registra lo que projects dice ahora de "luis" en el proyecto "PC"
    Entonces la copia de issues sabe que "luis" no puede escribir en el proyecto "PC"
    Cuando "marta" cambia el papel de "luis" en el proyecto "PC" a miembro
    Y issues registra lo que projects dice ahora de "luis" en el proyecto "PC"
    Y issues registra lo que projects dice ahora de "luis" en el proyecto "PC"
    Entonces la copia de issues sabe que "luis" puede escribir en el proyecto "PC"

  Escenario: Quien solo lee no edita
    Cuando "sara" edita la tarea "PC-2" con la revisión 1 y el título "Otra cosa"
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: Quien no es miembro no encuentra el proyecto
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" edita la tarea "PC-2" con la revisión 1 y el título "Otra cosa"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: La tarea de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Cuando "luis" edita en el proyecto "PC" la tarea "WEB-1" con la revisión 1 y el título "Otra cosa"
    Entonces la operación se rechaza porque la tarea no se encuentra
