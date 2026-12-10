# language: es
@E3-3
Característica: El sistema rechaza lo que el papel de alguien no permite
  Como sistema
  quiero rechazar las acciones que el rol de alguien no permite,
  y que siempre quede al menos un admin en cada proyecto.

  Lo que cada papel puede hacer en un proyecto está en un único sitio, la
  tabla de `Role::allows` (docs/domain.es.md). Los demás módulos (tareas,
  flujo, sprints) no la copian: preguntan a este con `CheckProjectPermission`
  y reciben «puede», «no tiene permiso» o «no se encuentra». Como en E2-2,
  quien no es miembro del proyecto no averigua si existe. El papel solo
  cuenta mientras la persona puede trabajar en la organización, dentro de la
  admisión en que se le dio (D25). Que exista exactamente un owner en cada
  organización lo comprueban los escenarios de E3-3 del módulo de identidad.

  Antecedentes:
    Dado la organización "Acme"
    Y que "ana" es el owner de "Acme"
    Y que "marta" puede crear proyectos en "Acme"
    Y que "luis" pertenece a "Acme"
    Y que "sara" pertenece a "Acme"
    Y que "marta" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"

  # La tabla de permisos

  Esquema del escenario: Cada papel puede lo que dice la tabla y nada más
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Cuando el sistema pregunta si "luis" puede <acción> en el proyecto "APP"
    Entonces la respuesta es que <respuesta>

    Ejemplos:
      | papel        | acción                                | respuesta        |
      | admin        | ver el proyecto                       | puede            |
      | admin        | trabajar con las tareas               | puede            |
      | admin        | borrar tareas                         | puede            |
      | admin        | gestionar sprints y versiones         | puede            |
      | admin        | exportar datos                        | puede            |
      | admin        | importar datos                        | puede            |
      | admin        | configurar el proyecto                | puede            |
      | admin        | gestionar los miembros                | puede            |
      | admin        | gestionar las integraciones           | puede            |
      | admin        | renombrar o borrar el proyecto        | puede            |
      | miembro      | ver el proyecto                       | puede            |
      | miembro      | trabajar con las tareas               | puede            |
      | miembro      | borrar tareas                         | puede            |
      | miembro      | gestionar sprints y versiones         | puede            |
      | miembro      | exportar datos                        | puede            |
      | miembro      | importar datos                        | puede            |
      | miembro      | configurar el proyecto                | no tiene permiso |
      | miembro      | gestionar los miembros                | no tiene permiso |
      | miembro      | gestionar las integraciones           | no tiene permiso |
      | miembro      | renombrar o borrar el proyecto        | no tiene permiso |
      | solo lectura | ver el proyecto                       | puede            |
      | solo lectura | trabajar con las tareas               | no tiene permiso |
      | solo lectura | borrar tareas                         | no tiene permiso |
      | solo lectura | gestionar sprints y versiones         | no tiene permiso |
      | solo lectura | exportar datos                        | puede            |
      | solo lectura | importar datos                        | no tiene permiso |
      | solo lectura | configurar el proyecto                | no tiene permiso |
      | solo lectura | gestionar los miembros                | no tiene permiso |
      | solo lectura | gestionar las integraciones           | no tiene permiso |
      | solo lectura | renombrar o borrar el proyecto        | no tiene permiso |

  Escenario: Quien puede recibe también su papel
    Dado que "marta" añadió a "luis" al proyecto "APP" como solo lectura
    Cuando el sistema pregunta si "luis" puede ver el proyecto en el proyecto "APP"
    Entonces la respuesta es que puede
    Y la respuesta dice que su papel es solo lectura

  # Quién no es miembro, o ya no cuenta

  Escenario: Quien no es miembro del proyecto no averigua si existe
    Cuando el sistema pregunta si "luis" puede ver el proyecto en el proyecto "APP"
    Entonces la respuesta es que el proyecto no se encuentra

  Escenario: El owner de la organización no tiene permisos en un proyecto del que no es miembro
    # Administrar cualquier proyecto de la organización es E3-4, fuera del MVP.
    Cuando el sistema pregunta si "ana" puede gestionar los miembros en el proyecto "APP"
    Entonces la respuesta es que el proyecto no se encuentra

  Escenario: Un proyecto que no existe no se encuentra
    Cuando el sistema pregunta si "marta" puede ver el proyecto en un proyecto que no existe de "Acme"
    Entonces la respuesta es que el proyecto no se encuentra

  Escenario: Un proyecto de otra organización no se encuentra
    Dado la organización "Globex"
    Y que "marta" pertenece a "Globex"
    Cuando el sistema pregunta en "Globex" si "marta" puede ver el proyecto en el proyecto "APP" de "Acme"
    Entonces la respuesta es que el proyecto no se encuentra

  Escenario: Quien ya no puede trabajar en la organización no puede nada
    Dado que "marta" ya no puede trabajar en "Acme"
    Cuando el sistema pregunta si "marta" puede ver el proyecto en el proyecto "APP"
    Entonces la respuesta es que no tiene permiso

  Escenario: Quien fue expulsado no puede nada aunque el aviso no haya llegado
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Cuando el sistema pregunta si "luis" puede ver el proyecto en el proyecto "APP"
    Entonces la respuesta es que no tiene permiso

  Escenario: Un papel de antes de la readmisión ya no vale
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Y que "ana" readmitió a "luis" en "Acme" sin que llegue todavía el aviso
    Cuando el sistema pregunta si "luis" puede gestionar los miembros en el proyecto "APP"
    Entonces la respuesta es que el proyecto no se encuentra

  # El papel vigente es el que cuenta

  Escenario: Al cambiar el papel cambia en el acto lo que puede
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que "marta" cambió el papel de "luis" en el proyecto "APP" a solo lectura
    Cuando el sistema pregunta si "luis" puede trabajar con las tareas en el proyecto "APP"
    Entonces la respuesta es que no tiene permiso

  Escenario: Quien es quitado del proyecto deja de poder en el acto
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que "marta" quitó a "luis" del proyecto "APP"
    Cuando el sistema pregunta si "luis" puede ver el proyecto en el proyecto "APP"
    Entonces la respuesta es que el proyecto no se encuentra

  Escenario: Quien solo lee abre el proyecto y lo ve entre los suyos
    Dado que "marta" añadió a "luis" al proyecto "APP" como solo lectura
    Cuando "luis" abre en "Acme" el proyecto "APP"
    Entonces abre el proyecto "APP" con el nombre "Aplicación móvil"

  # Siempre queda al menos un admin

  Escenario: Un proyecto nace con un admin
    Entonces el proyecto "APP" tiene 1 admin
    Y "marta" es admin del proyecto "APP"

  Escenario: Ninguna vía deja el proyecto sin admin
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "marta" quita a "marta" del proyecto "APP"
    Entonces la operación se rechaza porque es el último admin del proyecto
    Cuando "marta" cambia el papel de "marta" en el proyecto "APP" a solo lectura
    Entonces la operación se rechaza porque es el último admin del proyecto
    Cuando "ana" expulsa a "marta" de "Acme"
    Entonces "ana" es admin del proyecto "APP"
    Y el proyecto "APP" tiene 1 admin

  Escenario: Un admin se quita mientras el otro se baja el papel, y el proyecto conserva un admin
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "marta" se quita del proyecto "APP" a la vez que "luis" se baja a miembro
    Entonces solo una de las dos operaciones se acepta
    Y la otra operación se rechaza porque el proyecto cambió mientras tanto
    Y el proyecto "APP" tiene 1 admin

  Escenario: Si expulsan al otro admin mientras uno se baja el papel, el proyecto conserva un admin
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "ana" expulsa a "luis" de "Acme" mientras "marta" se baja a miembro en el proyecto "APP"
    Entonces el proyecto "APP" tiene al menos un admin que cuenta
