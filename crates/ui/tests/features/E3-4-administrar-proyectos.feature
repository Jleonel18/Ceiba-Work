# language: es
@E3-4
Característica: Administrar cualquier proyecto desde la interfaz web
  Como owner o admin de la organización
  quiero ver todos los proyectos y entrar como admin en el que haga falta,
  para rescatar los que se queden sin admin.

  La sección «Proyectos» está en «Organización» y solo la ven el owner y los
  admins. Entrar pide confirmación, porque los miembros del proyecto lo
  verán (D104).

  Antecedentes:
    Dado la organización "Taller Norte" con el código del equipo "ABCD-EFGH-JKLM"
    Y que en "Taller Norte" están estas personas:
      | usuario  | papel   | correo                | expulsado |
      | lucia.m  | owner   | lucia@tallernorte.mx  | no        |
      | andres.v | admin   | andres@tallernorte.mx | no        |
      | pedro.r  | miembro | pedro@tallernorte.mx  | no        |
      | diego.h  | miembro | diego@tallernorte.mx  | sí        |
    Y que en "Taller Norte" existe el proyecto "APP" · "Aplicación móvil" con estos miembros:
      | usuario | papel              |
      | pedro.r | Admin del proyecto |
      | lucia.m | Solo lectura       |
    Y que en "Taller Norte" existe el proyecto "WEB" · "Sitio web" con estos miembros:
      | usuario | papel              |
      | lucia.m | Admin del proyecto |
    Y que en "Taller Norte" existe el proyecto "OLD" · "Archivo" con estos miembros:
      | usuario | papel   |
      | pedro.r | Miembro |

  Escenario: El owner ve todos los proyectos, primero el que no tiene admin
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces ve estos proyectos de la organización:
      | clave | miembros | admins  | acción      |
      | OLD   | 1        |         | Administrar |
      | APP   | 2        | pedro.r | Administrar |
      | WEB   | 1        | lucia.m | Abrir       |

  Escenario: Un miembro no ve la sección ni se piden los proyectos
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces no ve los proyectos de la organización
    Y no se piden los proyectos de la organización

  Escenario: Administrar pide confirmación y luego se puede abrir
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Administrar» en el proyecto "OLD"
    Entonces ve el modal para administrar el proyecto "OLD"
    Cuando confirma administrar el proyecto
    Entonces el modal se cierra
    Y ve el aviso de que ya es admin del proyecto "OLD"
    Y "andres.v" es admin del proyecto "OLD" en el servidor
    Y el proyecto "OLD" ofrece «Abrir»
    Cuando abre Mis proyectos
    Entonces el proyecto "OLD" aparece con el papel «Admin del proyecto»

  Escenario: Cancelar no cambia nada
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Administrar» en el proyecto "OLD"
    Y pulsa «Cancelar»
    Entonces el modal se cierra
    Y no se envía ninguna petición para administrar un proyecto

  Escenario: Mientras se envía no se cierra ni se envía otra vez
    Dado que "andres.v" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre la pestaña Organización
    Y pulsa «Administrar» en el proyecto "OLD"
    Y confirma administrar el proyecto
    Y confirma administrar el proyecto
    Y pulsa «Cancelar»
    Entonces ve el modal para administrar el proyecto "OLD"
    Cuando llega la respuesta
    Entonces el modal se cierra
    Y se envía una sola petición para administrar un proyecto

  Escenario: Si la respuesta se pierde, la lista dice si se hizo
    Dado que "andres.v" ya inició sesión en el navegador
    Y que la respuesta al administrar un proyecto se pierde
    Cuando abre la pestaña Organización
    Y pulsa «Administrar» en el proyecto "OLD"
    Y confirma administrar el proyecto
    Entonces el modal se cierra
    Y ve el aviso de que ya es admin del proyecto "OLD"

  Escenario: Si no llegó al servidor, se dice y se puede volver a intentar
    Dado que "andres.v" ya inició sesión en el navegador
    Y que el servidor no responde al administrar un proyecto
    Cuando abre la pestaña Organización
    Y pulsa «Administrar» en el proyecto "OLD"
    Y confirma administrar el proyecto
    Entonces el modal se cierra
    Y ve el aviso de los proyectos de que no hubo respuesta
    Y el proyecto "OLD" ofrece «Administrar»

  Escenario: Si ya lo era desde otra ventana, está hecho igual
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Administrar» en el proyecto "OLD"
    Y en el servidor "andres.v" pasa a ser admin del proyecto "OLD"
    Y confirma administrar el proyecto
    Entonces ve el aviso de que ya es admin del proyecto "OLD"
    Y el proyecto "OLD" ofrece «Abrir»

  Esquema del escenario: Un rechazo se explica y la lista se vuelve a cargar
    Dado que "andres.v" ya inició sesión en el navegador
    Y que el servidor responde al administrar un proyecto con el error "<error>"
    Cuando abre la pestaña Organización
    Y pulsa «Administrar» en el proyecto "OLD"
    Y confirma administrar el proyecto
    Entonces el modal se cierra
    Y ve el aviso "<error>" de los proyectos
    Y los proyectos de la organización se vuelven a cargar

    Ejemplos:
      | error             |
      | project_not_found |
      | changed_meanwhile |

  Escenario: A quien le quitaron el papel se le dice y la sección desaparece
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Administrar» en el proyecto "OLD"
    Y le quitan el papel de admin a "andres.v" en el servidor
    Y confirma administrar el proyecto
    Entonces el modal se cierra
    Y ve el aviso de que su papel ya no se lo permite
    Y no ve los proyectos de la organización
    Y "andres.v" no está en el proyecto "OLD" en el servidor

  Escenario: Si los proyectos no se pueden cargar, se reintenta sin perder lo demás
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que falla la siguiente consulta de los proyectos de la organización
    Cuando abre la pestaña Organización
    Entonces ve que no se pudieron cargar los proyectos de la organización
    Y la fila de "pedro.r" ofrece «Nombrar admin»
    Cuando pulsa «Reintentar» en los proyectos de la organización
    Entonces el proyecto "WEB" ofrece «Abrir»

  Escenario: Al expulsar a alguien se ve qué proyectos quedaron sin admin
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y expulsa a "pedro.r"
    Entonces ve estos proyectos de la organización:
      | clave | miembros | admins  | acción      |
      | APP   | 1        |         | Administrar |
      | OLD   | 0        |         | Administrar |
      | WEB   | 1        | lucia.m | Abrir       |

  Escenario: Si la sesión terminó, pide volver a entrar
    Dado que "andres.v" ya inició sesión en el navegador
    Y que el servidor responde al administrar un proyecto con el error "invalid_session"
    Cuando abre la pestaña Organización
    Y pulsa «Administrar» en el proyecto "OLD"
    Y confirma administrar el proyecto
    Entonces ve la pantalla de inicio de sesión
