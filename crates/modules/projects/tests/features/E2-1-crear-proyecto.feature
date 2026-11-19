# language: es
@E2-1
Característica: Crear un proyecto desde una plantilla
  Como miembro de la organización
  quiero crear en ella un proyecto desde una plantilla
  y quedar como su admin.

  En el MVP solo existe la plantilla Scrum (D23). Quién puede crear
  proyectos en una organización lo decide el módulo de identidad; aquí la
  organización solo responde sí o no (D24).

  Antecedentes:
    Dado la organización "Acme"
    Y que "ana" puede crear proyectos en "Acme"

  Escenario: Un miembro crea un proyecto Scrum y queda como su admin
    Cuando "ana" crea en "Acme" el proyecto "Aplicación móvil" con la clave "APP" y la plantilla Scrum
    Entonces existe en "Acme" el proyecto "APP" con el nombre "Aplicación móvil"
    Y el proyecto "APP" usa la plantilla Scrum
    Y "ana" es admin del proyecto "APP"
    Y el proyecto "APP" tiene 1 miembro
    Y se emite el evento "ProjectCreated" del proyecto "APP" por "ana"

  Escenario: Las tareas del proyecto nuevo empiezan a numerarse en 1
    Cuando "ana" crea en "Acme" el proyecto "Aplicación móvil" con la clave "APP" y la plantilla Scrum
    Entonces la próxima tarea del proyecto "APP" será "APP-1"

  Escenario: El evento lleva el identificador y el momento de la creación
    Dado que el próximo identificador generado es "0196d1c4-6f00-7000-8000-00000000a001"
    Y que el reloj marca "2026-11-13T10:00:00Z"
    Cuando "ana" crea en "Acme" el proyecto "Aplicación móvil" con la clave "APP" y la plantilla Scrum
    Entonces el proyecto "APP" tiene el identificador "0196d1c4-6f00-7000-8000-00000000a001"
    Y el evento "ProjectCreated" lleva el momento "2026-11-13T10:00:00Z"

  Esquema del escenario: El evento lleva el idioma en que se creó el proyecto
    Cuando "ana" crea en "Acme" el proyecto "Aplicación móvil" con la clave "APP" y la plantilla Scrum en <idioma>
    Entonces el evento "ProjectCreated" lleva el idioma <idioma>

    Ejemplos:
      | idioma  |
      | español |
      | inglés  |

  Escenario: La clave se guarda en mayúsculas y sin espacios a los lados
    Cuando "ana" crea en "Acme" el proyecto "Aplicación móvil" con la clave " app2 " y la plantilla Scrum
    Entonces existe en "Acme" el proyecto "APP2" con el nombre "Aplicación móvil"

  Escenario: El nombre se guarda sin espacios a los lados
    Cuando "ana" crea en "Acme" el proyecto "  Aplicación móvil  " con la clave "APP" y la plantilla Scrum
    Entonces existe en "Acme" el proyecto "APP" con el nombre "Aplicación móvil"

  Esquema del escenario: Una clave no válida se rechaza
    Cuando "ana" crea en "Acme" el proyecto "Aplicación móvil" con la clave "<clave>" y la plantilla Scrum
    Entonces la creación se rechaza porque la clave <motivo>
    Y "Acme" no tiene ningún proyecto
    Y no se emite el evento "ProjectCreated"

    Ejemplos:
      | clave       | motivo                         |
      | A           | es demasiado corta             |
      | ABCDEFGHIJK | es demasiado larga             |
      | 1APP        | no empieza por una letra       |
      | AP-P        | tiene caracteres no permitidos |
      | AÑO         | tiene caracteres no permitidos |
      | AP P        | tiene caracteres no permitidos |

  Esquema del escenario: Un nombre no válido se rechaza
    Cuando "ana" crea en "Acme" el proyecto "<nombre>" con la clave "APP" y la plantilla Scrum
    Entonces la creación se rechaza porque el nombre <motivo>
    Y "Acme" no tiene ningún proyecto

    Ejemplos:
      | nombre                                                                            | motivo            |
      |                                                                                   | falta             |
      | Un nombre de proyecto tan largo que pasa de los ochenta caracteres permitidos aquí | es demasiado largo |

  Escenario: Dos proyectos de una organización no comparten la clave
    Dado que "luis" puede crear proyectos en "Acme"
    Y que "ana" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "luis" crea en "Acme" el proyecto "Otra aplicación" con la clave "app" y la plantilla Scrum
    Entonces la creación se rechaza porque la clave ya existe en la organización
    Y existe en "Acme" el proyecto "APP" con el nombre "Aplicación móvil"
    Y se emite un solo evento "ProjectCreated"

  Escenario: Otra organización puede usar la misma clave
    Dado la organización "Globex"
    Y que "pedro" puede crear proyectos en "Globex"
    Y que "ana" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "pedro" crea en "Globex" el proyecto "Aplicación de Globex" con la clave "APP" y la plantilla Scrum
    Entonces existe en "Globex" el proyecto "APP" con el nombre "Aplicación de Globex"
    Y existe en "Acme" el proyecto "APP" con el nombre "Aplicación móvil"
    Y "pedro" es admin del proyecto "APP" de "Globex"

  Escenario: Dos personas crean a la vez proyectos con la misma clave y solo uno se crea
    Dado que "luis" puede crear proyectos en "Acme"
    Cuando "ana" y "luis" crean a la vez en "Acme" un proyecto con la clave "APP"
    Entonces solo una de las dos creaciones se acepta
    Y la otra creación se rechaza porque la clave ya existe en la organización
    Y se emite un solo evento "ProjectCreated"

  Escenario: Quien no puede crear proyectos en la organización no crea ninguno
    Dado la organización "Globex"
    Y que "pedro" puede crear proyectos en "Globex"
    Cuando "pedro" crea en "Acme" el proyecto "Aplicación móvil" con la clave "APP" y la plantilla Scrum
    Entonces la creación se rechaza porque no tiene permiso
    Y "Acme" no tiene ningún proyecto
    Y no se emite el evento "ProjectCreated"

  Escenario: Sin permiso no se revela qué claves existen
    Dado la organización "Globex"
    Y que "pedro" puede crear proyectos en "Globex"
    Y que "ana" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "pedro" crea en "Acme" el proyecto "Copia" con la clave "APP" y la plantilla Scrum
    Entonces la creación se rechaza porque no tiene permiso

  Escenario: Sin permiso no se valida nada más
    Cuando "pedro" crea en "Acme" el proyecto "" con la clave "1" y la plantilla Scrum
    Entonces la creación se rechaza porque no tiene permiso
