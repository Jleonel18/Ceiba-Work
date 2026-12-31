# language: es
@E18-2
Característica: Unirse a otra organización desde la interfaz web
  Como usuario
  quiero unirme a otra organización con su código del equipo
  para trabajar también en ella.

  La ventana se abre desde el menú de la persona y desde la pantalla de quien
  fue expulsado de su única organización; al unirse se abre la organización
  nueva (D105).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y la organización "Taller Sur" con el código del equipo "K7QM-2XRD-9TFA"
    Y que "pedro" pertenece a "Taller Norte"
    Y que en "Taller Norte" existen estos proyectos:
      | clave | nombre    | papel de pedro |
      | CEI   | Ceiba Web | Admin          |

  Escenario: Se une y se abre la organización nueva
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto el proyecto "CEI"
    Cuando pulsa «Unirse a otra organización»
    Entonces la ventana para unirse avisa de que pertenecerá a dos organizaciones
    Cuando escribe el código de la organización "k7qm2xrd9tfa"
    Y confirma que se une a la organización
    Entonces la ventana para unirse está cerrada
    Y trabaja en "Taller Sur" como miembro
    Y ve Mis proyectos sin ningún proyecto

  Escenario: Cancelar no cambia nada
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Cuando pulsa «Unirse a otra organización»
    Y escribe el código de la organización "K7QM-2XRD-9TFA"
    Y cierra la ventana para unirse
    Entonces la ventana para unirse está cerrada
    Y no se envía ninguna petición para unirse a una organización
    Cuando pulsa «Unirse a otra organización»
    Entonces el código de la ventana para unirse es ""

  Escenario: No se envía un código vacío
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Cuando pulsa «Unirse a otra organización»
    Y confirma que se une a la organización
    Entonces no se envía ninguna petición para unirse a una organización
    Y la ventana para unirse pide el código

  Esquema del escenario: Avisos al no poder unirse
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor responde al unirse a una organización con el error "<error>"
    Cuando pulsa «Unirse a otra organización»
    Y escribe el código de la organización "K7QM-2XRD-9TFA"
    Y confirma que se une a la organización
    Entonces la ventana para unirse avisa <aviso>
    Y el código de la ventana para unirse es "K7QM-2XRD-9TFA"
    Y trabaja en "Taller Norte" como miembro

    Ejemplos:
      | error                       | aviso                              |
      | invalid_team_code           | de que el código no es correcto    |
      | already_organization_member | de que ya es miembro               |
      | expelled_from_organization  | de que fue expulsado de ella       |
      | changed_meanwhile           | de que algo falló                  |

  Escenario: Mientras se envía no se cierra ni se envía dos veces
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor tarda en responder
    Cuando pulsa «Unirse a otra organización»
    Y escribe el código de la organización "K7QM-2XRD-9TFA"
    Y confirma que se une a la organización
    Y confirma que se une a la organización
    Y cierra la ventana para unirse
    Y llega la respuesta
    Entonces se envió una petición para unirse a una organización
    Y trabaja en "Taller Sur" como miembro

  Escenario: Si la sesión venció, se vuelve al inicio de sesión
    Dado que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Cuando pulsa «Unirse a otra organización»
    Y su sesión vence mientras usa la interfaz
    Y escribe el código de la organización "K7QM-2XRD-9TFA"
    Y confirma que se une a la organización
    Entonces ve el aviso de sesión terminada
    Y la ventana para unirse está cerrada

  # Quien fue expulsado de su única organización

  Escenario: Quien fue expulsado se une a otra y vuelve a trabajar
    Dado que "pedro" fue expulsada de "Taller Norte"
    Y que "pedro" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Entonces ve el aviso de que ya no pertenece a "Taller Norte"
    Cuando pulsa «Unirse a otra organización»
    Entonces la ventana para unirse no avisa de que pertenecerá a dos organizaciones
    Cuando escribe el código de la organización "K7QM-2XRD-9TFA"
    Y confirma que se une a la organización
    Entonces trabaja en "Taller Sur" como miembro
    Y la ventana para unirse está cerrada

  Escenario: Si se pierde la respuesta, volver a intentarlo abre la organización
    Dado que "pedro" fue expulsada de "Taller Norte"
    Y que "pedro" ya inició sesión en el navegador
    Y que la respuesta al unirse a una organización se pierde
    Cuando abre Mis proyectos
    Y pulsa «Unirse a otra organización»
    Y escribe el código de la organización "K7QM-2XRD-9TFA"
    Y confirma que se une a la organización
    Entonces la ventana para unirse avisa de que algo falló
    Cuando confirma que se une a la organización
    Entonces trabaja en "Taller Sur" como miembro

  Escenario: Si la sesión de quien fue expulsado venció, se vuelve al inicio de sesión
    Dado que "pedro" fue expulsada de "Taller Norte"
    Y que "pedro" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y pulsa «Unirse a otra organización»
    Y su sesión vence mientras usa la interfaz
    Y escribe el código de la organización "K7QM-2XRD-9TFA"
    Y confirma que se une a la organización
    Entonces ve el aviso de sesión terminada
    Y la ventana para unirse está cerrada
