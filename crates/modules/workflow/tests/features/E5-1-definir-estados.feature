# language: es
@E5-1
Característica: Definir los estados del flujo
  Como admin del proyecto
  quiero definir los estados del flujo, cada uno con su grupo (por hacer,
  en curso, hecho), y marcar cuál es el estado «hecho» por defecto.

  Cada proyecto tiene un flujo con transiciones libres entre sus estados.
  El flujo nace con el proyecto, a partir de su plantilla (D24): el módulo
  `workflow` no importa el dominio de `projects`, sino que reacciona al
  evento `ProjectCreated`. Los estados iniciales se llaman en el idioma en
  que quien crea el proyecto usa la interfaz (D37): son datos del proyecto
  y después no se traducen. Configurar el flujo pide `ConfigureProject`, que
  solo tiene el admin del proyecto; verlo pide `ViewProject`. El permiso se
  pregunta a `projects` con `CheckProjectPermission` (D26).

  Mientras no se configuren sus columnas (E5-5), el tablero tiene una columna
  por estado, en el orden de los estados. Que no se borre un estado con
  tareas llega con el módulo `issues` (E4-1).

  Antecedentes:
    Dado que "marta" creó el proyecto "APP" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "APP"
    Y que "sara" es solo lectura del proyecto "APP"

  # El flujo de la plantilla

  Escenario: Un proyecto Scrum nace con tres estados
    Cuando "marta" consulta el flujo del proyecto "APP"
    Entonces ve estos estados:
      | estado    | grupo     | hecho por defecto |
      | Por hacer | por hacer | no                |
      | En curso  | en curso  | no                |
      | Hecho     | hecho     | sí                |
    Y el tablero del proyecto "APP" es por sprints con las columnas "Por hacer", "En curso" y "Hecho"

  Escenario: Quien crea el proyecto en inglés recibe los estados en inglés
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en inglés
    Cuando "marta" consulta el flujo del proyecto "WEB"
    Entonces ve estos estados:
      | estado      | grupo     | hecho por defecto |
      | To do       | por hacer | no                |
      | In progress | en curso  | no                |
      | Done        | hecho     | sí                |
    Y el tablero del proyecto "WEB" es por sprints con las columnas "To do", "In progress" y "Done"

  Escenario: Un proyecto creado sin idioma recibe los estados en español
    Dado que "marta" creó el proyecto "OLD" con la plantilla Scrum antes de que se guardara el idioma
    Cuando "marta" consulta el flujo del proyecto "OLD"
    Entonces ve los estados "Por hacer", "En curso" y "Hecho"

  Escenario: Recibir otra vez la creación del proyecto no cambia el flujo
    Dado que "marta" añadió al proyecto "APP" el estado "En revisión" en el grupo en curso
    Cuando se recibe otra vez el evento "ProjectCreated" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 4 estados

  Esquema del escenario: Todo el que ve el proyecto ve su flujo
    Cuando "<persona>" consulta el flujo del proyecto "APP"
    Entonces ve 3 estados

    Ejemplos:
      | persona |
      | marta   |
      | luis    |
      | sara    |

  Escenario: Quien no es miembro del proyecto no averigua si existe
    Dado que "pedro" no es miembro del proyecto "APP"
    Cuando "pedro" consulta el flujo del proyecto "APP"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  # Añadir estados

  Escenario: El admin del proyecto añade un estado
    Cuando "marta" añade al proyecto "APP" el estado "En revisión" en el grupo en curso
    Entonces el flujo del proyecto "APP" tiene estos estados:
      | estado      | grupo     |
      | Por hacer   | por hacer |
      | En curso    | en curso  |
      | Hecho       | hecho     |
      | En revisión | en curso  |
    Y el tablero del proyecto "APP" tiene las columnas "Por hacer", "En curso", "Hecho" y "En revisión"
    Y se emite el evento "StatusAdded" del proyecto "APP" por "marta" para "En revisión" en el grupo en curso

  Escenario: El evento lleva el momento en que se añadió el estado
    Dado que el reloj marca "2026-11-20T10:00:00Z"
    Cuando "marta" añade al proyecto "APP" el estado "En revisión" en el grupo en curso
    Entonces el evento "StatusAdded" lleva el momento "2026-11-20T10:00:00Z"

  Escenario: El nombre se guarda sin espacios a los lados
    Cuando "marta" añade al proyecto "APP" el estado "  Bloqueado  " en el grupo en curso
    Entonces el flujo del proyecto "APP" tiene el estado "Bloqueado"

  Esquema del escenario: No se repite un nombre en el mismo flujo
    Cuando "marta" añade al proyecto "APP" el estado "<nombre>" en el grupo hecho
    Entonces la operación se rechaza porque ya hay un estado con ese nombre

    Ejemplos:
      | nombre |
      | Hecho  |
      | hecho  |
      | HECHO  |

  Escenario: Se acepta un nombre de estado de 40 caracteres
    Cuando "marta" añade al proyecto "APP" el estado "a123456789a123456789a123456789a123456789" en el grupo en curso
    Entonces el flujo del proyecto "APP" tiene el estado "a123456789a123456789a123456789a123456789"

  Esquema del escenario: Se rechaza un nombre de estado que no cumple las reglas
    Cuando "marta" añade al proyecto "APP" el estado "<nombre>" en el grupo en curso
    Entonces la operación se rechaza porque el nombre del estado <motivo>

    Ejemplos:
      | nombre                                    | motivo                      |
      |                                           | está vacío                  |
      | a123456789a123456789a123456789a123456789b | tiene más de 40 caracteres  |

  Escenario: Un nombre con solo espacios cuenta como vacío
    Cuando "marta" añade al proyecto "APP" el estado "   " en el grupo en curso
    Entonces la operación se rechaza porque el nombre del estado está vacío

  # Cambiar un estado

  Escenario: El admin del proyecto renombra un estado
    Cuando "marta" renombra el estado "En curso" del proyecto "APP" a "Haciendo"
    Entonces el flujo del proyecto "APP" tiene el estado "Haciendo" en el grupo en curso
    Y se emite el evento "StatusRenamed" del proyecto "APP" por "marta" de "En curso" a "Haciendo"

  Escenario: El admin del proyecto cambia el grupo de un estado
    Dado que "marta" añadió al proyecto "APP" el estado "En revisión" en el grupo en curso
    Cuando "marta" pasa el estado "En revisión" del proyecto "APP" al grupo hecho
    Entonces el flujo del proyecto "APP" tiene el estado "En revisión" en el grupo hecho
    Y se emite el evento "StatusCategoryChanged" del proyecto "APP" por "marta" para "En revisión" al grupo hecho

  Escenario: El admin del proyecto cambia el orden de los estados
    Dado que "marta" añadió al proyecto "APP" el estado "En revisión" en el grupo en curso
    Cuando "marta" ordena los estados del proyecto "APP" así: "Por hacer", "En curso", "En revisión", "Hecho"
    Entonces el tablero del proyecto "APP" tiene las columnas "Por hacer", "En curso", "En revisión" y "Hecho"
    Y se emite el evento "StatusesReordered" del proyecto "APP" por "marta"

  Escenario: Ordenar los estados exige nombrarlos todos, una vez cada uno
    Cuando "marta" ordena los estados del proyecto "APP" así: "Hecho", "Por hacer"
    Entonces la operación se rechaza porque el orden no incluye todos los estados

  Escenario: Cambiar solo las mayúsculas de un nombre lo renombra
    Cuando "marta" renombra el estado "En curso" del proyecto "APP" a "EN CURSO"
    Entonces el flujo del proyecto "APP" tiene el estado "EN CURSO" en el grupo en curso

  Escenario: No se renombra un estado con el nombre de otro
    Cuando "marta" renombra el estado "En curso" del proyecto "APP" a "hecho"
    Entonces la operación se rechaza porque ya hay un estado con ese nombre

  Esquema del escenario: Un cambio que no cambia nada se rechaza
    Cuando "marta" <cambio>
    Entonces la operación se rechaza porque <motivo>
    Y no se emite ningún evento del flujo del proyecto "APP"

    Ejemplos:
      | cambio                                                                       | motivo                            |
      | renombra el estado "Hecho" del proyecto "APP" a "Hecho"                      | el estado ya tiene ese nombre     |
      | pasa el estado "En curso" del proyecto "APP" al grupo en curso               | el estado ya está en ese grupo    |
      | ordena los estados del proyecto "APP" así: "Por hacer", "En curso", "Hecho" | los estados ya están en ese orden |

  # Quitar estados

  Escenario: El admin del proyecto quita un estado
    Dado que "marta" añadió al proyecto "APP" el estado "En revisión" en el grupo en curso
    Cuando "marta" quita el estado "En revisión" del proyecto "APP"
    Entonces el flujo del proyecto "APP" tiene 3 estados
    Y el tablero del proyecto "APP" tiene las columnas "Por hacer", "En curso" y "Hecho"
    Y se emite el evento "StatusRemoved" del proyecto "APP" por "marta" para "En revisión"

  # Al menos un estado en cada grupo

  Esquema del escenario: No se queda ningún grupo sin estados
    Cuando "marta" <cambio>
    Entonces la operación se rechaza porque el grupo <grupo> se quedaría sin estados

    Ejemplos:
      | cambio                                                      | grupo     |
      | quita el estado "Por hacer" del proyecto "APP"              | por hacer |
      | pasa el estado "En curso" del proyecto "APP" al grupo hecho | en curso  |

  # El estado hecho por defecto

  Escenario: El admin del proyecto elige otro estado hecho por defecto
    Dado que "marta" añadió al proyecto "APP" el estado "Publicado" en el grupo hecho
    Cuando "marta" marca el estado "Publicado" del proyecto "APP" como hecho por defecto
    Entonces el estado hecho por defecto del proyecto "APP" es "Publicado"
    Y se emite el evento "DefaultDoneStatusChanged" del proyecto "APP" por "marta" para "Publicado"

  Escenario: Solo un estado del grupo hecho puede ser el hecho por defecto
    Cuando "marta" marca el estado "En curso" del proyecto "APP" como hecho por defecto
    Entonces la operación se rechaza porque el estado no es del grupo hecho

  Escenario: Marcar el que ya es el hecho por defecto no cambia nada
    Cuando "marta" marca el estado "Hecho" del proyecto "APP" como hecho por defecto
    Entonces la operación se rechaza porque ya es el estado hecho por defecto

  Esquema del escenario: El estado hecho por defecto no se quita ni cambia de grupo
    Dado que "marta" añadió al proyecto "APP" el estado "Publicado" en el grupo hecho
    Cuando "marta" <cambio>
    Entonces la operación se rechaza porque es el estado hecho por defecto

    Ejemplos:
      | cambio                                                      |
      | quita el estado "Hecho" del proyecto "APP"                  |
      | pasa el estado "Hecho" del proyecto "APP" al grupo en curso |

  # Permisos

  Esquema del escenario: Solo el admin del proyecto configura el flujo
    Cuando "<persona>" añade al proyecto "APP" el estado "En revisión" en el grupo en curso
    Entonces la operación se rechaza porque no tiene permiso
    Y el flujo del proyecto "APP" tiene 3 estados

    Ejemplos:
      | persona |
      | luis    |
      | sara    |

  Escenario: Quien no es miembro no averigua si el proyecto existe al configurarlo
    Dado que "pedro" no es miembro del proyecto "APP"
    Cuando "pedro" quita el estado "En curso" del proyecto "APP"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Un estado que no existe en el flujo no se encuentra
    Cuando "marta" renombra el estado "Inexistente" del proyecto "APP" a "Otro"
    Entonces la operación se rechaza porque el estado no se encuentra

  # Cambios a la vez

  Escenario: De dos cambios a la vez sobre el flujo solo se guarda uno
    Cuando "marta" y otro admin cambian a la vez el flujo del proyecto "APP"
    Entonces una de las dos operaciones se guarda
    Y la otra operación se rechaza porque el flujo cambió mientras tanto
