# language: es
@E18-4
Característica: Nombrar y quitar admins desde la interfaz web
  Como owner o admin de la organización
  quiero nombrar y quitar admins,
  para repartir la administración.

  Se hace desde el menú de la fila de cada persona y siempre pide
  confirmación. Un admin puede dejar de serlo desde su propia fila. La
  pantalla toma el papel propio de la lista de miembros cada vez que la
  carga (D101).

  Antecedentes:
    Dado la organización "Taller Norte" con el código del equipo "ABCD-EFGH-JKLM"
    Y que en "Taller Norte" están estas personas:
      | usuario  | papel   | correo                | expulsado |
      | lucia.m  | owner   | lucia@tallernorte.mx  | no        |
      | andres.v | admin   | andres@tallernorte.mx | no        |
      | pedro.r  | miembro | pedro@tallernorte.mx  | no        |
      | diego.h  | miembro | diego@tallernorte.mx  | sí        |

  Escenario: El owner ve en cada fila lo que puede hacer con el papel
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces la fila de "pedro.r" ofrece «Nombrar admin»
    Y la fila de "andres.v" ofrece «Quitar como admin»
    Y la fila de "lucia.m" no ofrece cambiar el papel
    Y la fila de "diego.h" no ofrece cambiar el papel

  Escenario: Un admin solo puede dejar de serlo en su propia fila
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces la fila de "andres.v" ofrece «Dejar de ser admin»
    Y la fila de "andres.v" no tiene acciones
    Y la fila de "pedro.r" ofrece «Nombrar admin»
    Y la fila de "lucia.m" no ofrece cambiar el papel

  @E3-3
  Escenario: Un miembro no puede cambiar ningún papel
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces ninguna fila ofrece cambiar el papel

  Escenario: Nombrar admin pide confirmación
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Entonces ve el modal para «Nombrar admin» a "pedro.r"
    Cuando confirma el cambio de papel
    Entonces el modal se cierra
    Y ve el aviso de que "pedro.r" ya es admin
    Y "pedro.r" es admin en el servidor
    Y la fila de "pedro.r" ofrece «Quitar como admin»
    Y los miembros se vuelven a cargar

  Escenario: Quitar como admin pide confirmación
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Quitar como admin» en la fila de "andres.v"
    Entonces ve el modal para «Quitar como admin» a "andres.v"
    Cuando confirma el cambio de papel
    Entonces el modal se cierra
    Y ve el aviso de que "andres.v" ya no es admin
    Y "andres.v" es miembro en el servidor
    Y la fila de "andres.v" ofrece «Nombrar admin»

  Escenario: Cancelar no cambia ningún papel
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y pulsa «Cancelar»
    Entonces el modal se cierra
    Y no se envía ninguna petición para cambiar el admin
    Y "pedro.r" es miembro en el servidor

  Escenario: Mientras se envía no se cierra ni se envía otra vez
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y confirma el cambio de papel
    Y confirma el cambio de papel
    Y pulsa «Cancelar»
    Entonces ve el modal para «Nombrar admin» a "pedro.r"
    Cuando llega la respuesta
    Entonces el modal se cierra
    Y se envía una sola petición para cambiar el admin

  Escenario: Al dejar de ser admin desaparece lo de administrar
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige el filtro de estado «Expulsados»
    Y elige el filtro de estado «Activos»
    Y elige «Dejar de ser admin» en la fila de "andres.v"
    Entonces ve el modal para «Dejar de ser admin» a "andres.v"
    Cuando confirma el cambio de papel
    Entonces el modal se cierra
    Y ve el aviso de que ya no es admin
    Y no ve el código del equipo
    Y solo ve su propio correo
    Y ninguna fila tiene acciones
    Y ninguna fila ofrece cambiar el papel
    Y su papel en la sesión es miembro

  Escenario: Dejar de ser admin viendo a los expulsados vuelve a los activos
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige el filtro de estado «Expulsados»
    Y le quitan el papel de admin a "andres.v" en el servidor
    Y pulsa «Readmitir» en la fila de "diego.h"
    Entonces ve el aviso de que su papel ya no se lo permite
    Y el filtro de estado es «Activos»
    Y no ve el código del equipo

  Escenario: Si le quitan el papel con la página abierta, al actuar se refresca
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y le quitan el papel de admin a "andres.v" en el servidor
    Y confirma el cambio de papel
    Entonces el modal se cierra
    Y ve el aviso de que su papel ya no se lo permite
    Y no ve el código del equipo
    Y ninguna fila ofrece cambiar el papel
    Y su papel en la sesión es miembro

  Escenario: Si la lista dice que ya no administra, se cierra el modal abierto
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y el servidor tarda en responder la lectura de los miembros
    Y elige el filtro de estado «Expulsados»
    Y pulsa «Readmitir» en la fila de "diego.h"
    Y elige el filtro de estado «Activos»
    Y elige «Código de un solo uso» en la fila de "pedro.r"
    Y le quitan el papel de admin a "andres.v" en el servidor
    Y llega la respuesta
    Entonces el modal se cierra
    Y no ve el código del equipo

  Escenario: Un código del equipo que llega tarde no se muestra
    Dado que "andres.v" ya inició sesión en el navegador
    Y que el código del equipo tarda en llegar
    Cuando abre la pestaña Organización
    Y le quitan el papel de admin a "andres.v" en el servidor
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y confirma el cambio de papel
    Y llega la respuesta
    Entonces no ve el código del equipo

  Escenario: A quien nombran admin le aparece el código del equipo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces no ve el código del equipo
    Cuando nombran admin a "pedro.r" en el servidor
    Y abre la pestaña Organización
    Entonces ve el código del equipo "ABCD-EFGH-JKLM"
    Y la fila de "pedro.r" ofrece «Dejar de ser admin»

  Escenario: Si ya tenía ese papel, se da por hecho sin aviso de error
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y nombran admin a "pedro.r" en el servidor
    Y confirma el cambio de papel
    Entonces el modal se cierra
    Y ve el aviso de que "pedro.r" ya es admin
    Y la fila de "pedro.r" ofrece «Quitar como admin»

  Escenario: Si se pierde la respuesta pero el cambio se hizo, no hay error
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que la respuesta al cambio de admin se pierde
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y confirma el cambio de papel
    Entonces el modal se cierra
    Y ve el aviso de que "pedro.r" ya es admin

  Escenario: Si se pierde la respuesta al dejar de ser admin, tampoco
    Dado que "andres.v" ya inició sesión en el navegador
    Y que la respuesta al cambio de admin se pierde
    Cuando abre la pestaña Organización
    Y elige «Dejar de ser admin» en la fila de "andres.v"
    Y confirma el cambio de papel
    Entonces ve el aviso de que ya no es admin
    Y no ve el código del equipo

  Escenario: Si no hubo respuesta y el cambio no se hizo, se avisa
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor no responde al cambio de admin
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y confirma el cambio de papel
    Entonces el modal se cierra
    Y ve el aviso de que no hubo respuesta al cambiar el papel
    Y los miembros se vuelven a cargar

  Escenario: Si tampoco se puede leer la lista, se avisa
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que la respuesta al cambio de admin se pierde
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y que el servidor falla una vez al dar los miembros
    Y confirma el cambio de papel
    Entonces ve el aviso de que no hubo respuesta al cambiar el papel
    Y ve el aviso de que no se pudieron cargar los miembros

  Esquema del escenario: Cada rechazo tiene su aviso y la lista se vuelve a cargar
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor responde al cambio de admin con el error "<error>"
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y confirma el cambio de papel
    Entonces el modal se cierra
    Y ve el aviso del rechazo "<error>" sobre "pedro.r"
    Y los miembros se vuelven a cargar

    Ejemplos:
      | error               |
      | owner_deactivated   |
      | account_deactivated |
      | member_expelled     |
      | target_is_owner     |
      | account_not_found   |

  Escenario: Si alguien lo cambió mientras tanto, se vuelve a cargar con un aviso
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor responde al cambio de admin con el error "changed_meanwhile"
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y confirma el cambio de papel
    Entonces el modal se cierra
    Y ve el aviso de que alguien lo cambió mientras tanto
    Y los miembros se vuelven a cargar

  Escenario: Si la sesión venció, lleva al inicio de sesión
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Nombrar admin» en la fila de "pedro.r"
    Y su sesión vence mientras usa la interfaz
    Y confirma el cambio de papel
    Entonces ve el aviso de sesión terminada
