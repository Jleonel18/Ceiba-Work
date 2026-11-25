# language: es
@E4-7
Característica: Observar una tarea y ver su historial
  Como miembro del proyecto
  quiero observar una tarea y consultar sus cambios.

  Observar es una preferencia por tarea y cuenta: pide poder ver el proyecto,
  también para quien solo lee, y no cambia la tarea ni su revisión. La
  observación automática al crear, asignarse o comentar llega con E9. El
  historial es la vista de `ChangeEvent` permitida por D50: creación, campos,
  transiciones y comentarios, ordenados por instante; dos eventos simultáneos
  no tienen orden relativo garantizado. No incluye preferencias personales ni
  tareas eliminadas. El texto de la descripción nunca se guarda
  ni se muestra en el historial (D45).

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"

  Escenario: Un miembro observa una tarea y aparece entre sus observadores
    Cuando "luis" observa la tarea "PC-1"
    Entonces "luis" aparece entre los observadores de la tarea "PC-1"
    Y se emite el evento "IssueWatched" por "luis" para la tarea "PC-1"

  Escenario: Quien solo lee también puede observar
    Cuando "sara" observa la tarea "PC-1"
    Entonces "sara" aparece entre los observadores de la tarea "PC-1"
    Y se emite el evento "IssueWatched" por "sara" para la tarea "PC-1"

  Escenario: Observar dos veces deja un observador y un evento
    Cuando "luis" observa la tarea "PC-1"
    Y "luis" observa la tarea "PC-1"
    Entonces la tarea "PC-1" tiene como únicos observadores a "luis"
    Y se emiten 1 eventos "IssueWatched"

  Escenario: Dejar de observar quita al observador y emite un evento
    Dado que "luis" observa la tarea "PC-1"
    Cuando "luis" deja de observar la tarea "PC-1"
    Entonces "luis" ya no aparece entre los observadores de la tarea "PC-1"
    Y se emite el evento "IssueUnwatched" por "luis" para la tarea "PC-1"

  Escenario: Dejar de observar sin observar no emite otro evento
    Cuando "luis" deja de observar la tarea "PC-1"
    Entonces "luis" no aparece entre los observadores de la tarea "PC-1"
    Y no se emite el evento "IssueUnwatched"

  Escenario: Quien no es miembro no puede observar
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" observa la tarea "PC-1"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Quien no es miembro no puede listar observadores
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" consulta los observadores de la tarea "PC-1"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Quien no es miembro no puede ver el historial
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" consulta el historial de la tarea "PC-1"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Quien fue expulsado de la organización no puede observar, dejar de observar ni consultar la tarea
    Dado que "luis" fue expulsado de la organización del proyecto "PC"
    Cuando "luis" observa la tarea "PC-1"
    Entonces la operación se rechaza porque no tiene permiso
    Cuando "luis" consulta el historial de la tarea "PC-1"
    Entonces la operación se rechaza porque no tiene permiso
    Cuando "luis" deja de observar la tarea "PC-1"
    Entonces la operación se rechaza porque no tiene permiso
    Cuando "luis" consulta los observadores de la tarea "PC-1"
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: Una tarea eliminada no se puede observar
    Cuando "luis" elimina la tarea "PC-1"
    Y "luis" observa la tarea "PC-1"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: Una tarea eliminada no se puede dejar de observar
    Dado que "luis" observa la tarea "PC-1"
    Cuando "luis" elimina la tarea "PC-1"
    Y "luis" deja de observar la tarea "PC-1"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: Los observadores de una tarea eliminada no se leen
    Cuando "luis" elimina la tarea "PC-1"
    Y "marta" consulta los observadores de la tarea "PC-1"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: El historial de una tarea eliminada no se lee
    Cuando "luis" elimina la tarea "PC-1"
    Y "marta" consulta el historial de la tarea "PC-1"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: Una tarea de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Cuando "luis" consulta los observadores de la tarea "WEB-1" en el proyecto "PC"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: El historial de una tarea recién creada solo tiene su creación
    Cuando "sara" consulta el historial de la tarea "PC-1"
    Entonces ve este historial de la tarea "PC-1":
      | tipo        | actor | campo | antes | después | origen | destino |
      | IssueCreated | luis  |       |       |         |        |         |

  Escenario: El historial ordena creación, edición, movimiento y comentario
    Dado que el reloj marca "2026-11-24T10:00:00Z"
    Cuando "luis" edita la tarea "PC-1" así:
      | campo     | valor               |
      | título    | Publicar la versión |
    Dado que el reloj avanza un segundo
    Cuando "luis" edita la tarea "PC-1" así:
      | campo     | valor    |
      | prioridad | alta                |
    Dado que el reloj avanza un segundo
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Dado que el reloj avanza un segundo
    Cuando "luis" comenta en la tarea "PC-1" con el texto "Lista para revisar"
    Y "sara" consulta el historial de la tarea "PC-1"
    Entonces ve este historial de la tarea "PC-1":
      | tipo              | actor | campo    | antes                 | después             | origen    | destino   |
      | IssueCreated      | luis  |          |                       |                      |           |           |
      | IssueFieldChanged | luis  | title    | Publicar la aplicación | Publicar la versión |           |           |
      | IssueFieldChanged | luis  | priority | null                  | high                 |           |           |
      | IssueTransitioned | luis  |          |                       |                      | Por hacer | En curso  |
      | CommentAdded      | luis  |          |                       |                      |           |           |

  Escenario: El historial se lee por páginas
    Dado que el reloj marca "2026-11-24T10:00:00Z"
    Cuando "luis" edita la tarea "PC-1" así:
      | campo  | valor               |
      | título | Publicar la versión |
    Dado que el reloj avanza un segundo
    Cuando "luis" edita la tarea "PC-1" así:
      | campo     | valor |
      | prioridad | alta  |
    Dado que el reloj avanza un segundo
    Cuando "luis" mueve la tarea "PC-1" de "Por hacer" a "En curso"
    Y "sara" consulta el historial de la tarea "PC-1" de 3 en 3
    Entonces ve este historial de la tarea "PC-1":
      | tipo              | actor | campo    | antes                  | después             | origen | destino |
      | IssueCreated      | luis  |          |                        |                     |        |         |
      | IssueFieldChanged | luis  | title    | Publicar la aplicación | Publicar la versión |        |         |
      | IssueFieldChanged | luis  | priority | null                   | high                |        |         |
    Y quedan más entradas del historial
    Cuando "sara" pide la siguiente página del historial de la tarea "PC-1"
    Entonces ve este historial de la tarea "PC-1":
      | tipo              | actor | campo | antes | después | origen    | destino  |
      | IssueTransitioned | luis  |       |       |         | Por hacer | En curso |
    Y no quedan más entradas del historial

  Escenario: El cambio de descripción se muestra sin el texto
    Cuando "luis" edita la tarea "PC-1" y le pone la descripción "Texto privado de la descripción"
    Y "sara" consulta el historial de la tarea "PC-1"
    Entonces el historial de la tarea "PC-1" contiene un cambio de descripción de "luis" con los valores anterior y nuevo nulos
    Y el historial de la tarea "PC-1" no contiene el texto "Texto privado de la descripción"

  Escenario: Observar y dejar de observar no aparecen en el historial
    Cuando "luis" observa la tarea "PC-1"
    Y "luis" deja de observar la tarea "PC-1"
    Y "sara" consulta el historial de la tarea "PC-1"
    Entonces ve este historial de la tarea "PC-1":
      | tipo         | actor | campo | antes | después | origen | destino |
      | IssueCreated | luis  |       |       |         |        |         |

  Escenario: Quien solo lee ve el historial
    Cuando "sara" consulta el historial de la tarea "PC-1"
    Entonces ve este historial de la tarea "PC-1":
      | tipo         | actor | campo | antes | después | origen | destino |
      | IssueCreated | luis  |       |       |         |        |         |

  Escenario: Observar no cambia la revisión ni la última actualización
    Dado que el reloj avanza un segundo
    Cuando "luis" observa la tarea "PC-1"
    Entonces la tarea "PC-1" está en la revisión 1
    Y la tarea "PC-1" se creó y se actualizó por última vez el "2026-11-19T09:00:00Z"