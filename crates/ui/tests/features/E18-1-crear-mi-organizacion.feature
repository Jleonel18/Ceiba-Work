# language: es
@E18-1
Característica: Crear mi propia organización desde la interfaz web
  Como usuario
  quiero crear mi propia organización
  y quedar como su owner.

  La ventana se abre desde el menú de la persona y desde la pantalla de quien
  fue expulsado de su única organización; al crearla se abre, y un aviso
  lleva a donde está su código del equipo (D107).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "pedro" pertenece a "Taller Norte"
    Y que en "Taller Norte" existen estos proyectos:
      | clave | nombre    | papel de pedro |
      | CEI   | Ceiba Web | Admin          |

  Escenario: La crea y se abre
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto el proyecto "CEI"
    Cuando pulsa «Crear una organización»
    Y escribe el nombre de su organización "  Taller Sur "
    Y confirma que crea la organización
    Entonces la ventana para crear una organización está cerrada
    Y trabaja en "Taller Sur" como owner
    Y ve Mis proyectos sin ningún proyecto
    Y ve el aviso de que "Taller Sur" es suya
    Y el menú ofrece estas organizaciones:
      | organización | papel   | abierta |
      | Taller Norte | miembro |         |
      | Taller Sur   | owner   | sí      |

  Escenario: El aviso se va al ir a otra página
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Cuando pulsa «Crear una organización»
    Y escribe el nombre de su organización "Taller Sur"
    Y confirma que crea la organización
    Y abre la pestaña Organización
    Entonces ya no ve el aviso de que la organización es suya

  Escenario: Cancelar no cambia nada
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Cuando pulsa «Crear una organización»
    Y escribe el nombre de su organización "Taller Sur"
    Y cierra la ventana para crear una organización
    Entonces la ventana para crear una organización está cerrada
    Y no se envía ninguna petición para crear una organización
    Cuando pulsa «Crear una organización»
    Entonces el nombre de la ventana para crear una organización es ""

  Escenario: No se envía un nombre vacío
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Cuando pulsa «Crear una organización»
    Y escribe el nombre de su organización "   "
    Y confirma que crea la organización
    Entonces no se envía ninguna petición para crear una organización
    Y la ventana para crear una organización avisa de que falta el nombre

  Esquema del escenario: Avisos al no poder crearla
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor responde al crear una organización con el error "<error>"
    Cuando pulsa «Crear una organización»
    Y escribe el nombre de su organización "Taller Sur"
    Y confirma que crea la organización
    Entonces la ventana para crear una organización avisa <aviso>
    Y el nombre de la ventana para crear una organización es "Taller Sur"
    Y trabaja en "Taller Norte" como miembro

    Ejemplos:
      | error                      | aviso                                |
      | organization_name_too_long | de que el nombre es demasiado largo  |
      | organization_limit_reached | de que ya tiene el máximo            |
      | changed_meanwhile          | de que algo falló                    |

  # Repetir sin mirar crearía dos con el mismo nombre.
  Escenario: Si se pierde la respuesta, avisa de que quizá ya se creó
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que la respuesta al crear una organización se pierde
    Cuando pulsa «Crear una organización»
    Y escribe el nombre de su organización "Taller Sur"
    Y confirma que crea la organización
    Entonces la ventana para crear una organización avisa de que quizá ya se creó

  Escenario: Mientras se envía no se cierra ni se envía dos veces
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor tarda en responder
    Cuando pulsa «Crear una organización»
    Y escribe el nombre de su organización "Taller Sur"
    Y confirma que crea la organización
    Y confirma que crea la organización
    Y cierra la ventana para crear una organización
    Y llega la respuesta
    Entonces se envió una petición para crear una organización
    Y trabaja en "Taller Sur" como owner

  Escenario: Si la sesión venció, se vuelve al inicio de sesión
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Cuando pulsa «Crear una organización»
    Y su sesión vence mientras usa la interfaz
    Y escribe el nombre de su organización "Taller Sur"
    Y confirma que crea la organización
    Entonces ve el aviso de sesión terminada
    Y la ventana para crear una organización está cerrada

  # Quien fue expulsado de su única organización

  Escenario: Quien fue expulsado crea la suya y vuelve a trabajar
    Dado que "pedro" fue expulsada de "Taller Norte"
    Y que "pedro" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Entonces ve el aviso de que ya no pertenece a "Taller Norte"
    Cuando pulsa «Crear una organización»
    Y escribe el nombre de su organización "Taller Sur"
    Y confirma que crea la organización
    Entonces trabaja en "Taller Sur" como owner
    Y ve el aviso de que "Taller Sur" es suya
    Y la ventana para crear una organización está cerrada

  Escenario: Si la sesión de quien fue expulsado venció, se vuelve al inicio de sesión
    Dado que "pedro" fue expulsada de "Taller Norte"
    Y que "pedro" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y pulsa «Crear una organización»
    Y su sesión vence mientras usa la interfaz
    Y escribe el nombre de su organización "Taller Sur"
    Y confirma que crea la organización
    Entonces ve el aviso de sesión terminada
    Y la ventana para crear una organización está cerrada

  # Donde el servidor no deja crear organizaciones

  Escenario: Si el servidor no deja, no se ofrece
    Dado que el servidor no deja crear organizaciones
    Y que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Entonces no se ofrece crear una organización
    Cuando pulsa «Crear una organización»
    Entonces la ventana para crear una organización está cerrada

  Escenario: Si el servidor deja de permitirlo, el menú deja de ofrecerlo
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Entonces se ofrece crear una organización
    Cuando el servidor deja de permitir crear organizaciones
    Y abre el menú de la persona
    Entonces no se ofrece crear una organización
