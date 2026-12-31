# language: es
@E18-3
Característica: Cambiar de una organización a otra
  Como usuario que pertenece a varias organizaciones
  quiero cambiar de una a otra
  para trabajar en todas con la misma cuenta.

  Se elige en el menú de la persona. El navegador recuerda la última, un
  enlace a un proyecto de otra organización la abre, y al abrir el menú la
  lista se pone al día (D106).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y la organización "Taller Sur" con el código del equipo "K7QM-2XRD-9TFA"
    Y que "pedro" pertenece a "Taller Norte"
    Y que "pedro" pertenece a "Taller Sur"
    Y que "pedro" es admin de "Taller Sur"
    Y que en "Taller Norte" existen estos proyectos:
      | clave | nombre    | papel de pedro |
      | CEI   | Ceiba Web | Admin          |
    Y que en "Taller Sur" existen estos proyectos:
      | clave | nombre     | papel de pedro |
      | APP   | Aplicación | Miembro        |
    Y que el proyecto "APP" tiene estas tareas:
      | clave | tipo  | título                 | estado    | padre |
      | APP-1 | tarea | Publicar la aplicación | Por hacer |       |

  Regla: Se cambia desde el menú de la persona

    Escenario: El menú dice en cuáles puede trabajar y cuál está abierta
      Dado que "pedro" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Entonces el menú ofrece estas organizaciones:
        | organización | papel   | abierta |
        | Taller Norte | miembro | sí      |
        | Taller Sur   | admin   |         |

    Escenario: Al elegir otra ve sus proyectos, con su papel en ella
      Dado que "pedro" ya inició sesión en el navegador
      Y que tiene abierto el proyecto "CEI"
      Cuando elige la organización "Taller Sur"
      Entonces trabaja en "Taller Sur" como admin
      Y ve solo los proyectos "APP"
      Y el menú ofrece estas organizaciones:
        | organización | papel   | abierta |
        | Taller Norte | miembro |         |
        | Taller Sur   | admin   | sí      |
      Cuando elige la organización "Taller Norte"
      Entonces trabaja en "Taller Norte" como miembro
      Y ve solo los proyectos "CEI"

    Escenario: La campana es la de la organización abierta
      Dado que la organización eligió el uso "team" con los plugins "notifications"
      Y que "luis" mencionó a la persona en "APP-1"
      Y que los avisos son de "Taller Sur"
      Y que "pedro" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Entonces la campana tiene 0 sin leer
      Cuando elige la organización "Taller Sur"
      Entonces la campana tiene 1 sin leer

    Escenario: Elegir la que está abierta no cambia nada
      Dado que "pedro" ya inició sesión en el navegador
      Y que tiene abierto el proyecto "CEI"
      Cuando elige la organización "Taller Norte"
      Entonces ve el proyecto "CEI" · "Ceiba Web"

    Escenario: Con una sola organización no se ofrece cambiar
      Dado que "marta" pertenece a "Taller Norte"
      Y que "marta" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Entonces el menú no ofrece cambiar de organización

    Escenario: No se ofrece la organización que lo expulsó
      Dado que "pedro" fue expulsada de "Taller Sur"
      Y que "pedro" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Entonces el menú no ofrece cambiar de organización

    Escenario: Después de unirse a otra puede volver a la anterior
      Dado que "marta" pertenece a "Taller Norte"
      Y que "marta" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Cuando pulsa «Unirse a otra organización»
      Y escribe el código de la organización "K7QM-2XRD-9TFA"
      Y confirma que se une a la organización
      Entonces trabaja en "Taller Sur" como miembro
      Cuando elige la organización "Taller Norte"
      Entonces trabaja en "Taller Norte" como miembro

    Escenario: Una respuesta tardía de la anterior no cambia la pantalla
      Dado que "pedro" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Y que el servidor tarda en responder
      Cuando pulsa «Crear proyecto»
      Y escribe el nombre "Portal" y la clave "POR"
      Y pulsa «Crear proyecto» en el modal
      Y elige la organización "Taller Sur"
      Y llega la respuesta
      Entonces trabaja en "Taller Sur" como admin
      Y ve solo los proyectos "APP"

  @pendiente
  Regla: El navegador recuerda la última

    Escenario: Al volver a abrir la interfaz sigue en la misma
      Dado que "pedro" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Cuando elige la organización "Taller Sur"
      Y vuelve a abrir la interfaz en este navegador
      Entonces trabaja en "Taller Sur" como admin

    Escenario: Si ya no puede trabajar en ella, se abre otra
      Dado que "pedro" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Cuando elige la organización "Taller Sur"
      Y en el servidor expulsan a "pedro" de "Taller Sur"
      Y vuelve a abrir la interfaz en este navegador
      Entonces trabaja en "Taller Norte" como miembro

    Escenario: Otra persona del mismo navegador no la hereda
      Dado que "marta" pertenece a "Taller Norte"
      Y que "marta" pertenece a "Taller Sur"
      Y que "pedro" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Cuando elige la organización "Taller Sur"
      Y "marta" abre la interfaz con su sesión en este navegador
      Entonces trabaja en "Taller Norte" como miembro

    Escenario: Sin almacenamiento en el navegador se abre la primera por nombre
      Dado que el almacenamiento del navegador no funciona
      Y que "pedro" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Cuando elige la organización "Taller Sur"
      Entonces trabaja en "Taller Sur" como admin
      Cuando vuelve a abrir la interfaz en este navegador
      Entonces trabaja en "Taller Norte" como miembro

  @pendiente
  Regla: Un enlace lleva a la organización de su proyecto

    Escenario: El enlace de una tarea de otra organización la abre
      Dado que "pedro" ya inició sesión en el navegador
      Cuando abre el enlace de la tarea "APP-1"
      Entonces ve abierta la tarea "APP-1" en su tablero
      Y trabaja en "Taller Sur" como admin
      Y la dirección es la del proyecto "APP"

    Escenario: Se conserva la pestaña del proyecto
      Dado que "pedro" ya inició sesión en el navegador
      Cuando abre el enlace a los miembros del proyecto "APP"
      Entonces trabaja en "Taller Sur" como admin
      Y ve los miembros del proyecto "APP"

    Escenario: Con la misma clave en las dos gana la organización abierta
      Dado que en "Taller Sur" existen estos proyectos:
        | clave | nombre    | papel de pedro |
        | CEI   | Ceiba Sur | Miembro        |
      Y que "pedro" ya inició sesión en el navegador
      Cuando abre la dirección con la clave "CEI"
      Entonces ve el proyecto "CEI" · "Ceiba Web"
      Y trabaja en "Taller Norte" como miembro

    Escenario: Si no está en ninguna, no existe
      Dado que en "Taller Sur" existe el proyecto "OTR" · "Otro"
      Y que "pedro" ya inició sesión en el navegador
      Cuando abre la dirección del proyecto "OTR"
      Entonces ve que el proyecto no existe
      Y trabaja en "Taller Norte" como miembro

    Escenario: Si no se pudo preguntar en otra, se puede reintentar sin perder la tarea
      Dado que "pedro" ya inició sesión en el navegador
      Y que el servidor falla una vez al buscar el proyecto en "Taller Sur"
      Cuando abre el enlace de la tarea "APP-1"
      Entonces ve que el proyecto no se pudo abrir
      Cuando pulsa «Reintentar»
      Entonces ve abierta la tarea "APP-1" en su tablero
      Y trabaja en "Taller Sur" como admin

    Escenario: Si se va a otra página mientras se busca, no se cambia
      Dado que "pedro" ya inició sesión en el navegador
      Y que la búsqueda del proyecto en otras organizaciones tarda
      Cuando abre el enlace de la tarea "APP-1"
      Y vuelve a Mis proyectos
      Y llega la respuesta
      Entonces trabaja en "Taller Norte" como miembro
      Y ve solo los proyectos "CEI"

  @pendiente
  Regla: Al abrir el menú la lista se pone al día

    Escenario: Aparece la organización que lo readmitió
      Dado que "pedro" fue expulsada de "Taller Sur"
      Y que "pedro" ya inició sesión en el navegador
      Y que tiene abierto el proyecto "CEI"
      Cuando en el servidor readmiten a "pedro" en "Taller Sur"
      Y abre el menú de la persona
      Entonces el menú ofrece estas organizaciones:
        | organización | papel   | abierta |
        | Taller Norte | miembro | sí      |
        | Taller Sur   | admin   |         |
      Y ve el proyecto "CEI" · "Ceiba Web"

    Escenario: Si lo expulsaron de la que está abierta, se abre otra y se le dice
      Dado que "pedro" ya inició sesión en el navegador
      Y que tiene abierto el proyecto "CEI"
      Cuando en el servidor expulsan a "pedro" de "Taller Norte"
      Y abre el menú de la persona
      Entonces trabaja en "Taller Sur" como admin
      Y ve solo los proyectos "APP"
      Y ve el aviso de que dejó de pertenecer a "Taller Norte"
      Cuando abre Mi cuenta
      Entonces ya no ve el aviso de que dejó de pertenecer a una organización

    Escenario: Si no le queda ninguna, ve la pantalla de quien fue expulsado
      Dado que "marta" pertenece a "Taller Norte"
      Y que "marta" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Cuando en el servidor expulsan a "marta" de "Taller Norte"
      Y abre el menú de la persona
      Entonces ve el aviso de que ya no pertenece a "Taller Norte"

    Escenario: Si no se puede preguntar, queda lo que había
      Dado que "pedro" ya inició sesión en el navegador
      Y que tiene abierto el proyecto "CEI"
      Cuando el servidor no puede decir a qué organizaciones pertenece
      Y abre el menú de la persona
      Entonces ve el proyecto "CEI" · "Ceiba Web"
      Y el menú ofrece estas organizaciones:
        | organización | papel   | abierta |
        | Taller Norte | miembro | sí      |
        | Taller Sur   | admin   |         |

    Escenario: Si la sesión venció, se vuelve al inicio de sesión
      Dado que "pedro" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Cuando su sesión vence mientras usa la interfaz
      Y abre el menú de la persona
      Entonces ve el aviso de sesión terminada

    Escenario: Si el navegador ya tiene la sesión de otra persona, se muestra la suya
      Dado que "marta" pertenece a "Taller Norte"
      Y que "pedro" ya inició sesión en el navegador
      Y que tiene abierto Mis proyectos
      Cuando "marta" inicia sesión en otra pestaña
      Y abre el menú de la persona
      Entonces la cabecera muestra a "marta"
      Y trabaja en "Taller Norte" como miembro
