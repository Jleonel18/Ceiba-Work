# language: es
@E1-5 @E13-3
Característica: Ver los miembros de la organización desde la interfaz web
  Como miembro de la organización
  quiero ver quién pertenece a ella;
  el correo de cada persona solo lo ven ella, el owner y los admins.

  Se ven en la pestaña «Organización» (docs/mockups/organizacion.html,
  D36). Los expulsados solo los ven quienes pueden readmitirlos.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario  | papel   | correo                | expulsado |
      | lucia.m  | owner   | lucia@tallernorte.mx  | no        |
      | andres.v | admin   | andres@tallernorte.mx | no        |
      | pedro.r  | miembro | pedro@tallernorte.mx  | no        |
      | sofia.g  | miembro | sofia@tallernorte.mx  | no        |
      | diego.h  | miembro | diego@tallernorte.mx  | sí        |

  Escenario: Desde la barra se llega a la pestaña Organización
    Dado que "sofia.g" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Cuando pulsa la pestaña «Organización»
    Entonces ve los miembros de "Taller Norte"

  Escenario: Un miembro ve a las personas activas y solo su propio correo
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces ve estos miembros:
      | usuario  | papel   | correo               | estado |
      | lucia.m  | owner   |                      | activo |
      | andres.v | admin   |                      | activo |
      | pedro.r  | miembro |                      | activo |
      | sofia.g  | miembro | sofia@tallernorte.mx | activo |
    Y la fila de "sofia.g" está marcada como la suya
    Y no ve el código del equipo
    Y no ve el filtro por estado

  Escenario: El owner ve todos los correos
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces ve el correo de cada persona activa
    Y ve el filtro por estado con 4 activos y 1 expulsado

  Escenario: Los admins ven a los expulsados en su filtro
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige el filtro de estado «Expulsados»
    Entonces ve estos miembros:
      | usuario | papel   | correo               | estado    |
      | diego.h | miembro | diego@tallernorte.mx | expulsado |

  Escenario: Si no se pudieron cargar los miembros, se puede reintentar
    Dado que "sofia.g" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar los miembros
    Cuando abre la pestaña Organización
    Entonces ve el aviso de que no se pudieron cargar los miembros
    Cuando pulsa «Reintentar»
    Entonces ve los miembros de "Taller Norte"
