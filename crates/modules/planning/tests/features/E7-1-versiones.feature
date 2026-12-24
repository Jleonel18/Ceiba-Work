# language: es
@E7-1
Característica: Crear, editar y publicar versiones
  Como miembro del proyecto
  quiero crear, editar y publicar versiones para saber qué se entrega y
  cuándo.

  Crear, editar y publicar piden `ManagePlanning`; ver la lista pide
  `ViewProject`, como en los sprints (D84). El nombre es único en el proyecto
  sin distinguir mayúsculas; la descripción y la fecha prevista son
  opcionales. Publicar deja la versión `Released` para siempre, guarda el
  momento y emite `VersionReleased`, que dice a dónde van las tareas que
  quedaron abiertas: a otra versión sin publicar del mismo proyecto o a
  ninguna. Las tareas no las toca planning: las mueve issues en reacción.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "ana" no es miembro del proyecto "PC"
    Y que el proyecto "PC" tiene las versiones "1.0" y "1.1"

  Escenario: Un miembro crea una versión
    Cuando "luis" crea en el proyecto "PC" la versión "  2.0  " con la descripción " Acceso con clave " y la fecha "2027-01-15"
    Entonces la versión "2.0" está sin publicar en la revisión 1
    Y la versión "2.0" tiene la descripción "Acceso con clave" y la fecha "2027-01-15"
    Y se emite "VersionCreated" sin la descripción

  Escenario: Una versión solo necesita nombre
    Cuando "marta" crea en el proyecto "PC" la versión "2.0"
    Entonces la versión "2.0" no tiene descripción ni fecha

  Escenario: El nombre de una versión es único en su proyecto
    Cuando "luis" crea en el proyecto "PC" la versión "1.0"
    Entonces la versión se rechaza porque ya hay otra con ese nombre

  Escenario: El nombre es único sin distinguir mayúsculas
    Dado que el proyecto "PC" tiene la versión "Beta"
    Cuando "luis" crea en el proyecto "PC" la versión "BETA"
    Entonces la versión se rechaza porque ya hay otra con ese nombre

  Escenario: Otro proyecto puede usar el mismo nombre
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Cuando "marta" crea en el proyecto "WEB" la versión "1.0"
    Entonces la versión se guarda

  Esquema del escenario: Datos que no valen
    Cuando "luis" crea en el proyecto "PC" una versión con <dato>
    Entonces la versión se rechaza porque <motivo>

    Ejemplos:
      | dato                                | motivo                             |
      | un nombre vacío                     | el nombre está vacío               |
      | un nombre de 65 caracteres          | el nombre es demasiado largo       |
      | una descripción de 1001 caracteres  | la descripción es demasiado larga  |
      | la fecha "15/01/2027"               | la fecha no es válida              |

  Escenario: Quien solo lee no gestiona versiones
    Cuando "sara" crea en el proyecto "PC" la versión "2.0"
    Entonces la versión se rechaza porque no tiene permiso

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "ana" crea en el proyecto "PC" la versión "2.0"
    Entonces la versión se rechaza porque el proyecto no se encuentra

  Escenario: Quien solo lee ve todas las versiones, publicadas o no
    Dado que "luis" publicó la versión "1.0" del proyecto "PC" dejando lo abierto sin versión
    Cuando "sara" lista las versiones del proyecto "PC"
    Entonces recibe las versiones "1.0" y "1.1" en ese orden

  Escenario: Un miembro edita una versión
    Cuando "luis" edita la versión "1.0" del proyecto "PC" desde la revisión 1 y la llama "1.0.1"
    Entonces la versión "1.0" se llama ahora "1.0.1" y está en la revisión 2
    Y se emite "VersionEdited" sin la descripción

  Escenario: Editar sin cambiar nada no emite un evento
    Cuando "luis" edita la versión "1.0" del proyecto "PC" desde la revisión 1 y la llama "1.0"
    Entonces la versión "1.0" está sin publicar en la revisión 1
    Y no se emite "VersionEdited"

  Escenario: Una versión no toma el nombre de otra
    Cuando "luis" edita la versión "1.0" del proyecto "PC" desde la revisión 1 y la llama "1.1"
    Entonces la versión se rechaza porque ya hay otra con ese nombre

  Escenario: Una edición desde una revisión antigua se rechaza
    Dado que "luis" editó la versión "1.0" del proyecto "PC" y la llamó "1.0.1"
    Cuando "luis" edita la versión "1.0" del proyecto "PC" desde la revisión 1 y la llama "Otra"
    Entonces la versión se rechaza porque cambió mientras tanto

  Escenario: Una versión de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Cuando "marta" edita la versión "1.0" del proyecto "WEB" desde la revisión 1 y la llama "Ajena"
    Entonces la versión se rechaza porque la versión no se encuentra

  Escenario: Publicar una versión llevando lo abierto a otra
    Cuando "luis" publica la versión "1.0" del proyecto "PC" desde la revisión 1 y lleva lo abierto a "1.1"
    Entonces la versión "1.0" está publicada en la revisión 2 con el momento en que se publicó
    Y se emite "VersionReleased" que lleva lo abierto a "1.1"
    Y se avisa a los demás de "VersionReleased"

  Escenario: Publicar una versión dejando lo abierto sin versión
    Cuando "luis" publica la versión "1.0" del proyecto "PC" desde la revisión 1 y deja lo abierto sin versión
    Entonces la versión "1.0" está publicada en la revisión 2 con el momento en que se publicó
    Y se emite "VersionReleased" que deja lo abierto sin versión

  Escenario: Quien solo lee no publica
    Cuando "sara" publica la versión "1.0" del proyecto "PC" desde la revisión 1 y deja lo abierto sin versión
    Entonces la versión se rechaza porque no tiene permiso
    Y la versión "1.0" está sin publicar en la revisión 1

  Escenario: Publicar desde una revisión antigua se rechaza
    Cuando "luis" publica la versión "1.0" del proyecto "PC" desde la revisión 7 y deja lo abierto sin versión
    Entonces la versión se rechaza porque cambió mientras tanto

  Escenario: Una versión publicada no se publica otra vez
    Dado que "luis" publicó la versión "1.0" del proyecto "PC" dejando lo abierto sin versión
    Cuando "luis" publica la versión "1.0" del proyecto "PC" desde la revisión 2 y deja lo abierto sin versión
    Entonces la versión se rechaza porque ya está publicada

  Escenario: Una versión publicada no se edita
    Dado que "luis" publicó la versión "1.0" del proyecto "PC" dejando lo abierto sin versión
    Cuando "luis" edita la versión "1.0" del proyecto "PC" desde la revisión 2 y la llama "1.0.1"
    Entonces la versión se rechaza porque ya está publicada

  Escenario: Lo abierto no se queda en la misma versión
    Cuando "luis" publica la versión "1.0" del proyecto "PC" desde la revisión 1 y lleva lo abierto a "1.0"
    Entonces la versión se rechaza porque el destino no es una versión sin publicar
    Y la versión "1.0" está sin publicar en la revisión 1

  Escenario: Lo abierto no va a una versión publicada
    Dado que "luis" publicó la versión "1.1" del proyecto "PC" dejando lo abierto sin versión
    Cuando "luis" publica la versión "1.0" del proyecto "PC" desde la revisión 1 y lleva lo abierto a "1.1"
    Entonces la versión se rechaza porque el destino no es una versión sin publicar

  Escenario: Lo abierto no va a una versión de otro proyecto
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que el proyecto "WEB" tiene la versión "Web 1"
    Cuando "luis" publica la versión "1.0" del proyecto "PC" desde la revisión 1 y lleva lo abierto a "Web 1"
    Entonces la versión se rechaza porque el destino no es una versión sin publicar
