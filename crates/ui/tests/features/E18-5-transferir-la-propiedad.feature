# language: es
@E18-5
Característica: Transferir la propiedad desde la interfaz web
  Como owner de la organización
  quiero ofrecer la propiedad a otro miembro, que la acepta o la rechaza,
  para dejar la organización en otras manos.

  Se ofrece desde el menú de la fila de cada persona. Mientras está
  pendiente, el owner la ve y puede cancelarla en «Organización»; quien la
  recibe la responde ahí o en «Mis proyectos». Ofrecer y aceptar piden
  confirmación, sin contraseña (D102).

  Antecedentes:
    Dado la organización "Taller Norte" con el código del equipo "ABCD-EFGH-JKLM"
    Y que en "Taller Norte" están estas personas:
      | usuario  | papel   | correo                | expulsado |
      | lucia.m  | owner   | lucia@tallernorte.mx  | no        |
      | andres.v | admin   | andres@tallernorte.mx | no        |
      | pedro.r  | miembro | pedro@tallernorte.mx  | no        |
      | diego.h  | miembro | diego@tallernorte.mx  | sí        |

  Escenario: El owner puede ofrecérsela a cualquier otra persona de la organización
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces la fila de "pedro.r" ofrece «Transferir la propiedad»
    Y la fila de "andres.v" ofrece «Transferir la propiedad»
    Y la fila de "lucia.m" no ofrece «Transferir la propiedad»
    Y la fila de "diego.h" no ofrece «Transferir la propiedad»

  Escenario: Un admin no la puede ofrecer
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces la fila de "pedro.r" no ofrece «Transferir la propiedad»

  Escenario: Ofrecerla pide confirmación y queda pendiente
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Transferir la propiedad» en la fila de "pedro.r"
    Entonces ve el modal para ofrecer la propiedad a "pedro.r"
    Cuando confirma el modal de la propiedad
    Entonces el modal de la propiedad se cierra
    Y ve que ofreció la propiedad a "pedro.r"
    Y la fila de "andres.v" no ofrece «Transferir la propiedad»
    Y "lucia.m" sigue siendo owner en el servidor

  Escenario: Cerrar el modal no ofrece nada
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Transferir la propiedad» en la fila de "pedro.r"
    Y pulsa «Cancelar»
    Entonces el modal de la propiedad se cierra
    Y no hay ninguna transferencia en el servidor

  Escenario: Mientras se envía no se cierra ni se envía otra vez
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre la pestaña Organización
    Y elige «Transferir la propiedad» en la fila de "pedro.r"
    Y confirma el modal de la propiedad
    Y confirma el modal de la propiedad
    Y pulsa «Cancelar»
    Entonces ve el modal para ofrecer la propiedad a "pedro.r"
    Cuando llega la respuesta
    Entonces el modal de la propiedad se cierra
    Y se envía una sola petición para ofrecer la propiedad

  Escenario: El owner la cancela
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces ve que ofreció la propiedad a "pedro.r"
    Cuando cancela la transferencia
    Entonces no ve ninguna transferencia
    Y ve el aviso de que la transferencia se canceló
    Y no hay ninguna transferencia en el servidor

  Esquema del escenario: Quien la recibe la ve en las dos pantallas
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando <abre>
    Entonces ve que "lucia.m" le ofrece la propiedad

    Ejemplos:
      | abre                          |
      | abre Mis proyectos            |
      | abre la pestaña Organización  |

  Escenario: El owner no la ve en Mis proyectos
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Entonces no ve ninguna transferencia que responder

  Escenario: Los demás no ven nada
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces no ve ninguna transferencia

  Escenario: Aceptarla en Organización pide confirmación y lo convierte en owner
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Aceptar» en la transferencia
    Entonces ve el modal para aceptar la propiedad
    Cuando confirma el modal de la propiedad
    Entonces el modal de la propiedad se cierra
    Y ve el aviso de que ahora es owner
    Y no ve ninguna transferencia
    Y ve el código del equipo "ABCD-EFGH-JKLM"
    Y la fila de "lucia.m" ofrece «Quitar como admin»
    Y la fila de "lucia.m" ofrece «Transferir la propiedad»
    Y su papel en la sesión es owner

  Escenario: Aceptarla en Mis proyectos
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y pulsa «Aceptar» en la transferencia
    Y confirma el modal de la propiedad
    Entonces ve el aviso de que ahora es owner
    Y su papel en la sesión es owner

  Escenario: Rechazarla
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y pulsa «Rechazar» en la transferencia
    Entonces no ve ninguna transferencia
    Y ve el aviso de que rechazó la transferencia
    Y no hay ninguna transferencia en el servidor

  Escenario: Si la aceptan con la página del owner abierta, al actuar se refresca
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y "pedro.r" acepta la propiedad en el servidor
    Y cancela la transferencia
    Entonces no ve ninguna transferencia
    Y ve el aviso de la propiedad de que su papel ya no se lo permite
    Y la fila de "lucia.m" ofrece «Dejar de ser admin»
    Y la fila de "andres.v" no ofrece «Transferir la propiedad»

  Escenario: Si la cancelan antes de aceptarla, se dice
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y pulsa «Aceptar» en la transferencia
    Y la transferencia se cancela en el servidor
    Y confirma el modal de la propiedad
    Entonces el modal de la propiedad se cierra
    Y ve el aviso de que la transferencia ya no está pendiente
    Y no ve ninguna transferencia

  Escenario: Si expulsan a quien la recibe, deja de verse
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Expulsar» en la fila de "pedro.r"
    Y confirma la expulsión
    Entonces no ve ninguna transferencia

  Esquema del escenario: Cada rechazo al ofrecerla tiene su aviso
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor responde a la oferta de la propiedad con el error "<error>"
    Cuando abre la pestaña Organización
    Y elige «Transferir la propiedad» en la fila de "pedro.r"
    Y confirma el modal de la propiedad
    Entonces el modal de la propiedad se cierra
    Y ve el aviso "<error>" de la propiedad sobre "pedro.r"
    Y los miembros se vuelven a cargar

    Ejemplos:
      | error                      |
      | ownership_transfer_pending |
      | account_deactivated        |
      | member_expelled            |
      | account_not_found          |
      | changed_meanwhile          |
      | not_allowed                |

  Escenario: Si se pierde la respuesta pero quedó ofrecida, no hay error
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que la respuesta a la oferta de la propiedad se pierde
    Cuando abre la pestaña Organización
    Y elige «Transferir la propiedad» en la fila de "pedro.r"
    Y confirma el modal de la propiedad
    Entonces ve que ofreció la propiedad a "pedro.r"
    Y no ve ningún aviso de la propiedad

  Escenario: Si no hubo respuesta y no quedó ofrecida, se avisa
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor no responde a la oferta de la propiedad
    Cuando abre la pestaña Organización
    Y elige «Transferir la propiedad» en la fila de "pedro.r"
    Y confirma el modal de la propiedad
    Entonces no ve ninguna transferencia
    Y ve el aviso de que no hubo respuesta sobre la propiedad

  Escenario: Si se pierde la respuesta al aceptarla, no se afirma lo que no se sabe
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "pedro.r" ya inició sesión en el navegador
    Y que la respuesta al aceptar la propiedad se pierde
    Cuando abre la pestaña Organización
    Y pulsa «Aceptar» en la transferencia
    Y confirma el modal de la propiedad
    Entonces no ve ninguna transferencia
    Y ve el aviso de que la transferencia ya no está pendiente
    Y su papel en la sesión es owner

  Escenario: Si se cambia de pantalla mientras se rechaza, la oferta deja de verse
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y el servidor tarda en responder
    Y pulsa «Rechazar» en la transferencia
    Y abre la pestaña Organización
    Entonces ve que "lucia.m" le ofrece la propiedad
    Cuando llega la respuesta
    Entonces no ve ninguna transferencia
    Y ve el aviso de que rechazó la transferencia

  Escenario: Si se cambia de pantalla mientras se acepta, el papel cambia igual
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y pulsa «Aceptar» en la transferencia
    Y el servidor tarda en responder
    Y confirma el modal de la propiedad
    Y abre la pestaña Organización
    Y llega la respuesta
    Entonces no ve ninguna transferencia
    Y ve el aviso de que ahora es owner
    Y su papel en la sesión es owner
    Y ve el código del equipo "ABCD-EFGH-JKLM"

  Escenario: Si la respuesta llega en una pantalla que no muestra la propiedad, se dice en la siguiente
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y pulsa «Aceptar» en la transferencia
    Y el servidor tarda en responder
    Y confirma el modal de la propiedad
    Y abre Mi cuenta
    Y llega la respuesta
    Entonces su papel en la sesión es owner
    Cuando abre la pestaña Organización
    Entonces ve el aviso de que ahora es owner
    Y no ve ninguna transferencia
    Cuando abre Mis proyectos
    Entonces no ve ningún aviso de la propiedad

  Escenario: Cancelar desde una página desactualizada no cancela otra oferta
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y "lucia.m" la cancela y se la ofrece a "andres.v" en el servidor
    Y cancela la transferencia
    Entonces ve el aviso de que la transferencia ya no está pendiente
    Y ve que ofreció la propiedad a "andres.v"
    Y "andres.v" tiene pendiente la oferta en el servidor

  Escenario: Aceptar desde una página desactualizada no acepta otra oferta
    Dado que "lucia.m" ofreció la propiedad a "pedro.r" en el servidor
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y pulsa «Aceptar» en la transferencia
    Y "andres.v" la cancela y se la ofrece a "pedro.r" en el servidor
    Y confirma el modal de la propiedad
    Entonces el modal de la propiedad se cierra
    Y ve el aviso de que la transferencia ya no está pendiente
    Y ve que "andres.v" le ofrece la propiedad
    Y "pedro.r" tiene pendiente la oferta en el servidor

  Escenario: Si se ofreció pero no se puede cargar, se dice y se puede reintentar
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Transferir la propiedad» en la fila de "pedro.r"
    Y falla la siguiente consulta de la transferencia
    Y confirma el modal de la propiedad
    Entonces ve que ofreció la propiedad a "pedro.r", sin poder cargarla
    Y la fila de "andres.v" no ofrece «Transferir la propiedad»
    Cuando falla la siguiente consulta de la transferencia
    Y pulsa «Reintentar» en la oferta
    Entonces ve que ofreció la propiedad a "pedro.r", sin poder cargarla
    Cuando pulsa «Reintentar» en la oferta
    Entonces ve que ofreció la propiedad a "pedro.r"
    Cuando cancela la transferencia
    Entonces no hay ninguna transferencia en el servidor

  Escenario: Si ya había una y no se puede cargar, también se puede reintentar
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Transferir la propiedad» en la fila de "pedro.r"
    Y "lucia.m" la cancela y se la ofrece a "andres.v" en el servidor
    Y falla la siguiente consulta de la transferencia
    Y confirma el modal de la propiedad
    Entonces ve que ya hay una transferencia, sin poder cargarla
    Cuando pulsa «Reintentar» en la oferta
    Entonces ve que ofreció la propiedad a "andres.v"

  Escenario: Si la sesión venció, lleva al inicio de sesión
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Transferir la propiedad» en la fila de "pedro.r"
    Y su sesión vence mientras usa la interfaz
    Y confirma el modal de la propiedad
    Entonces ve el aviso de sesión terminada

  Escenario: En modo local no se pregunta por ninguna
    Dado un escritorio en modo local abierto como "ana"
    Cuando abre Mis proyectos
    Entonces no se pide ninguna transferencia
