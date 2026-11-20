# language: es
@E4-1
Característica: Ver las tareas de un proyecto
  Como miembro del proyecto
  quiero ver las tareas que se crearon en él,
  para encontrarlas en el tablero.

  Quien puede ver el proyecto (`ViewProject`: admin, miembro y solo lectura)
  ve todas sus tareas, por número (D43). El permiso se pregunta a
  `projects`; quien no es miembro no averigua si el proyecto existe. Las
  claves se componen con la clave actual del proyecto.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"

  @pendiente
  Escenario: Quien puede ver el proyecto ve sus tareas, por número
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión con correo"
    Y que "marta" creó en el proyecto "PC" una tarea de tipo error con el título "La pantalla de inicio no carga"
    Cuando "sara" consulta las tareas del proyecto "PC"
    Entonces ve estas tareas:
      | clave | tipo     | título                         | estado    |
      | PC-1  | historia | Iniciar sesión con correo      | Por hacer |
      | PC-2  | error    | La pantalla de inicio no carga | Por hacer |

  @pendiente
  Escenario: Un proyecto sin tareas no tiene ninguna que ver
    Cuando "luis" consulta las tareas del proyecto "PC"
    Entonces no ve ninguna tarea

  @pendiente
  Escenario: Las tareas de otro proyecto no salen
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Cuando "luis" consulta las tareas del proyecto "PC"
    Entonces ve estas tareas:
      | clave | tipo  | título                 | estado    |
      | PC-1  | tarea | Publicar la aplicación | Por hacer |

  @pendiente
  Escenario: Quien no es miembro no ve las tareas ni sabe si el proyecto existe
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" consulta las tareas del proyecto "PC"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  @pendiente
  Escenario: Quien ya no puede trabajar en la organización no ve las tareas
    Dado que "luis" fue expulsado de la organización del proyecto "PC"
    Cuando "luis" consulta las tareas del proyecto "PC"
    Entonces la operación se rechaza porque no tiene permiso
