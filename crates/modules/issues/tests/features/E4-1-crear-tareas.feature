# language: es
@E4-1
Característica: Crear épicas, historias, tareas, errores y subtareas
  Como miembro del proyecto
  quiero crear épicas, historias, tareas, errores y subtareas.

  Una tarea (`Issue`) tiene un tipo (`IssueType`): épica, historia, tarea,
  error o subtarea. La jerarquía es épica → historia, tarea o error →
  subtarea. Su clave es la del proyecto y un número, `PC-1`, que empieza en 1
  en cada proyecto y nunca se reutiliza. Nace en el primer estado del grupo
  «por hacer» del flujo del proyecto (D37), que `issues` pregunta a
  `workflow` por un puerto propio, sin importar su dominio.

  Crear pide `WriteIssues`, que tienen el admin y el miembro del proyecto y
  no quien solo lee. El permiso se pregunta a `projects` con
  `CheckProjectPermission` (D26): quien no es miembro del proyecto no
  averigua si existe. Este módulo acepta el mismo margen que `workflow`
  (D37, D40): el guardado no vuelve a preguntar el permiso.

  Quedan fuera de esta historia el asignado, la prioridad, los puntos, el
  sprint, las etiquetas y las fechas (E4-2), cambiar el estado (E4-3) y
  eliminar (E4-8). Una tarea nace sin ninguno de ellos.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"

  # Crear una tarea de cada tipo

  Esquema del escenario: Un miembro crea una tarea de cada tipo sin padre
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo <tipo> con el título "Iniciar sesión con correo"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo <tipo> con el título "Iniciar sesión con correo"
    Y la tarea "PC-1" no tiene padre
    Y se emite el evento "IssueCreated" del proyecto "PC" por "luis" para la tarea "PC-1"

    Ejemplos:
      | tipo     |
      | épica    |
      | historia |
      | tarea    |
      | error    |

  Escenario: Un miembro crea una subtarea dentro de una tarea
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo subtarea con el título "Firmar el paquete" y como padre la tarea "PC-1"
    Entonces existe en el proyecto "PC" la tarea "PC-2" de tipo subtarea con el título "Firmar el paquete"
    Y la tarea "PC-2" tiene como padre la tarea "PC-1"

  Escenario: Una tarea nace con quien la creó como informante, en su fecha y en la revisión 1
    Dado que el reloj marca "2026-11-20T10:00:00Z"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo error con el título "La pantalla de inicio no carga"
    Entonces la tarea "PC-1" fue informada por "luis"
    Y la tarea "PC-1" se creó y se actualizó por última vez el "2026-11-20T10:00:00Z"
    Y la tarea "PC-1" está en la revisión 1

  Escenario: El evento lleva el identificador de la tarea y el momento de la creación
    Dado que el próximo identificador generado es "0196d1c4-6f00-7000-8000-00000000b001"
    Y que el reloj marca "2026-11-20T10:00:00Z"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la tarea "PC-1" tiene el identificador "0196d1c4-6f00-7000-8000-00000000b001"
    Y el evento "IssueCreated" lleva el momento "2026-11-20T10:00:00Z"

  Escenario: El evento lleva lo que otros módulos necesitan saber de la tarea
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso a la aplicación"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión con correo" y como padre la tarea "PC-1"
    Entonces el evento "IssueCreated" de la tarea "PC-2" lleva el tipo historia, el título "Iniciar sesión con correo", el estado "Por hacer" y como padre la tarea "PC-1"

  # La clave

  Escenario: Las tareas de un proyecto se numeran desde 1 y de uno en uno
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión con correo"
    Y "marta" crea en el proyecto "PC" una tarea de tipo error con el título "La pantalla de inicio no carga"
    Y "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces el proyecto "PC" tiene estas tareas:
      | clave | tipo     | título                         |
      | PC-1  | historia | Iniciar sesión con correo      |
      | PC-2  | error    | La pantalla de inicio no carga |
      | PC-3  | tarea    | Publicar la aplicación         |

  Escenario: Cada proyecto lleva su propia numeración
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Cuando "marta" crea en el proyecto "WEB" una tarea de tipo tarea con el título "Montar el sitio"
    Entonces existe en el proyecto "WEB" la tarea "WEB-1" de tipo tarea con el título "Montar el sitio"

  Escenario: Una creación rechazada no gasta número
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que "luis" intentó crear en el proyecto "PC" una tarea de tipo tarea con el título ""
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Escribir la guía"
    Entonces existe en el proyecto "PC" la tarea "PC-2" de tipo tarea con el título "Escribir la guía"

  Escenario: Dos creaciones a la vez en el mismo proyecto reciben números distintos
    Cuando "luis" y "marta" crean a la vez una tarea en el proyecto "PC"
    Entonces las dos operaciones se guardan
    Y el proyecto "PC" tiene las tareas "PC-1" y "PC-2"

  # El título y la descripción

  Escenario: El título se guarda sin espacios a los lados
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "  Publicar la aplicación  "
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"

  Escenario: Se acepta un título de 255 caracteres
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con un título de 255 caracteres
    Entonces existe en el proyecto "PC" la tarea "PC-1" con un título de 255 caracteres

  Escenario: Se rechaza un título vacío
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título ""
    Entonces la operación se rechaza porque el título está vacío
    Y el proyecto "PC" no tiene ninguna tarea
    Y no se emite el evento "IssueCreated"

  Escenario: Un título con solo espacios cuenta como vacío
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "   "
    Entonces la operación se rechaza porque el título está vacío

  Escenario: Se rechaza un título de más de 255 caracteres
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con un título de 256 caracteres
    Entonces la operación se rechaza porque el título tiene más de 255 caracteres
    Y el proyecto "PC" no tiene ninguna tarea

  Escenario: La descripción es opcional
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la tarea "PC-1" no tiene descripción

  Escenario: La descripción se guarda tal como se escribió
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión con correo" y la descripción "Como **usuario** quiero entrar con mi correo.\n\n- Pide la contraseña\n- Recuerda el dispositivo\n"
    Entonces la tarea "PC-1" tiene la descripción "Como **usuario** quiero entrar con mi correo.\n\n- Pide la contraseña\n- Recuerda el dispositivo\n"

  # La jerarquía

  Esquema del escenario: Una historia, una tarea o un error pueden pertenecer a una épica
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso a la aplicación"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo <tipo> con el título "Iniciar sesión con correo" y como padre la tarea "PC-1"
    Entonces la tarea "PC-2" tiene como padre la tarea "PC-1"

    Ejemplos:
      | tipo     |
      | historia |
      | tarea    |
      | error    |

  Esquema del escenario: Una subtarea cuelga de una historia, una tarea o un error
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo <tipo del padre> con el título "Iniciar sesión con correo"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo subtarea con el título "Validar el correo" y como padre la tarea "PC-1"
    Entonces la tarea "PC-2" tiene como padre la tarea "PC-1"

    Ejemplos:
      | tipo del padre |
      | historia       |
      | tarea          |
      | error          |

  Escenario: Una subtarea sin padre se rechaza
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo subtarea con el título "Validar el correo"
    Entonces la operación se rechaza porque una subtarea necesita una tarea padre
    Y el proyecto "PC" no tiene ninguna tarea

  Esquema del escenario: El padre de una subtarea no puede ser una épica ni otra subtarea
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión con correo"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo subtarea con el título "Validar el correo" y como padre la tarea "PC-1"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso a la aplicación"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo subtarea con el título "Validar el formato" y como padre la tarea "<padre>"
    Entonces la operación se rechaza porque el padre de una subtarea no puede ser una épica ni otra subtarea

    Ejemplos:
      | padre |
      | PC-3  |
      | PC-2  |

  Escenario: Una épica no tiene padre
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo épica con el título "Acceso a la aplicación"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo épica con el título "Cuentas" y como padre la tarea "PC-1"
    Entonces la operación se rechaza porque una épica no puede tener padre

  Esquema del escenario: El padre de una historia, una tarea o un error tiene que ser una épica
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo <tipo del padre> con el título "Iniciar sesión con correo"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo <tipo> con el título "Validar el correo" y como padre la tarea "PC-1"
    Entonces la operación se rechaza porque el padre de una historia, una tarea o un error tiene que ser una épica

    Ejemplos:
      | tipo     | tipo del padre |
      | historia | historia       |
      | tarea    | tarea          |
      | error    | error          |

  Escenario: Un padre que no existe no se encuentra
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo subtarea con el título "Validar el correo" y como padre la tarea "PC-9"
    Entonces la operación se rechaza porque la tarea padre no se encuentra
    Y el proyecto "PC" no tiene ninguna tarea

  Escenario: Un padre de otro proyecto no se encuentra
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo épica con el título "Sitio público"
    Cuando "marta" crea en el proyecto "PC" una tarea de tipo historia con el título "Iniciar sesión con correo" y como padre la tarea "WEB-1" del proyecto "WEB"
    Entonces la operación se rechaza porque la tarea padre no se encuentra
    Y el proyecto "PC" no tiene ninguna tarea

  Escenario: Un padre de otro proyecto no se distingue de uno que no existe, aunque el título no valga
    # Si no, el error del título delataría que esa tarea existe en otro proyecto.
    Dado que "marta" creó el proyecto "WEB" con la plantilla Scrum en español
    Y que "marta" creó en el proyecto "WEB" una tarea de tipo épica con el título "Sitio público"
    Cuando "marta" crea en el proyecto "PC" una tarea de tipo historia con el título "" y como padre la tarea "WEB-1" del proyecto "WEB"
    Entonces la operación se rechaza porque la tarea padre no se encuentra

  # El estado inicial

  Escenario: Una tarea nace en el primer estado del grupo por hacer
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la tarea "PC-1" está en el estado "Por hacer"

  Escenario: Si el flujo cambia, la tarea nace en el primer estado por hacer según su orden
    Dado que "marta" añadió al proyecto "PC" el estado "Pendiente" en el grupo por hacer
    Y que "marta" ordenó los estados del proyecto "PC" así: "Pendiente", "Por hacer", "En curso", "Hecho"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la tarea "PC-1" está en el estado "Pendiente"

  Escenario: El primer estado por hacer no tiene que ser el primero del flujo
    Dado que "marta" ordenó los estados del proyecto "PC" así: "En curso", "Por hacer", "Hecho"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la tarea "PC-1" está en el estado "Por hacer"

  Escenario: Una subtarea también nace en el primer estado por hacer, sea cual sea el de su padre
    # Cambiar el estado llega con E4-3; aquí el flujo cambia después de crear el padre.
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Y que "marta" añadió al proyecto "PC" el estado "Pendiente" en el grupo por hacer
    Y que "marta" ordenó los estados del proyecto "PC" así: "Pendiente", "Por hacer", "En curso", "Hecho"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo subtarea con el título "Firmar el paquete" y como padre la tarea "PC-1"
    Entonces la tarea "PC-2" está en el estado "Pendiente"
    Y la tarea "PC-1" está en el estado "Por hacer"

  Escenario: Si el flujo del proyecto todavía no está preparado, no se crea nada
    Dado que "marta" creó el proyecto "NEW" con la plantilla Scrum en español sin que se haya preparado todavía su flujo
    Cuando "marta" crea en el proyecto "NEW" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque el flujo del proyecto todavía no está preparado
    Y el proyecto "NEW" no tiene ninguna tarea
    Y no se emite el evento "IssueCreated"

  # Permisos

  Esquema del escenario: El admin y el miembro del proyecto crean tareas
    Cuando "<persona>" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"
    Y la tarea "PC-1" fue informada por "<persona>"

    Ejemplos:
      | persona |
      | marta   |
      | luis    |

  Escenario: Quien solo lee no crea tareas
    Cuando "sara" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque no tiene permiso
    Y el proyecto "PC" no tiene ninguna tarea
    Y no se emite el evento "IssueCreated"

  Escenario: Quien no es miembro del proyecto no averigua si existe
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Y el proyecto "PC" no tiene ninguna tarea

  Escenario: Quien no es miembro recibe «no se encuentra» aunque lo que envíe no sea válido
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" crea en el proyecto "PC" una tarea de tipo subtarea con el título ""
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Un miembro de otra organización no encuentra el proyecto
    Dado que "carla" es miembro de otra organización
    Cuando "carla" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Y el proyecto "PC" no tiene ninguna tarea

  Escenario: Quien fue expulsado de la organización no puede crear tareas
    Dado que "luis" fue expulsado de la organización del proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque no tiene permiso
    Y el proyecto "PC" no tiene ninguna tarea

  Escenario: Quien pierde el permiso mientras crea no guarda la tarea
    # projects todavía le dejaba escribir al preguntarle, pero se lo quitó
    # justo después y la copia de los escritores de issues ya lo sabe (D46).
    Dado que "marta" le quita a "luis" el permiso de escribir en el proyecto "PC" justo después de que se le pregunte
    Y que la copia de issues ya sabe que "luis" no puede escribir en el proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque no tiene permiso
    Y el proyecto "PC" no tiene ninguna tarea
    Y no se emite el evento "IssueCreated"

  Escenario: Una copia desactualizada no impide crear a quien sí puede
    # La copia dice que no puede, pero projects le deja escribir: la copia
    # estaba desactualizada (una cuenta reactivada, una reacción guardada
    # fuera de orden). Se pregunta otra vez, se corrige y se guarda (D46).
    Dado que la copia de issues ya sabe que "luis" no puede escribir en el proyecto "PC"
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces existe en el proyecto "PC" la tarea "PC-1" de tipo tarea con el título "Publicar la aplicación"
    Y la copia de issues sabe que "luis" puede escribir en el proyecto "PC"

  Escenario: Quien baja de papel deja de poder crear tareas en el acto
    Dado que "marta" cambió el papel de "luis" en el proyecto "PC" a solo lectura
    Cuando "luis" crea en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"
    Entonces la operación se rechaza porque no tiene permiso
