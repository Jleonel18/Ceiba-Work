# language: es
@E13-3
Característica: Cambiar y borrar un proyecto desde la interfaz web
  Como admin del proyecto
  quiero cambiar su nombre, su clave y su descripción, y borrarlo.

  Se hace desde la cabecera del proyecto, en cualquier pestaña. Borrar pide
  escribir la clave, porque no se puede deshacer (D68).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | lucia.m | owner   |
      | pedro.r | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
      | pedro.r | miembro              |
    Y que en "Taller Norte" existe el proyecto "WEB" · "Sitio web" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |

  @E2-4
  Escenario: El admin cambia los datos y la cabecera los muestra
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Editar proyecto»
    Entonces el formulario del proyecto tiene el nombre "Portal de clientes" y la clave "PC"
    Cuando escribe en el formulario del proyecto el nombre "Tienda", la clave "shop" y la descripción "Venta en línea"
    Y guarda el proyecto
    Entonces el modal del proyecto se cierra
    Y la cabecera muestra "Tienda" con la clave "SHOP" y la descripción "Venta en línea"
    Y el tablero se vuelve a pedir

  @E2-4
  Escenario: Sin nombre ni clave no se envía nada
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Editar proyecto»
    Y escribe en el formulario del proyecto el nombre " ", la clave "" y la descripción ""
    Y guarda el proyecto
    Entonces el formulario del proyecto pide el nombre y la clave
    Y no se envía ningún cambio del proyecto

  @E2-4
  Escenario: La clave de otro proyecto se señala en su campo
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Editar proyecto»
    Y escribe en el formulario del proyecto el nombre "Portal", la clave "WEB" y la descripción ""
    Y guarda el proyecto
    Entonces el formulario del proyecto dice que la clave "WEB" ya está usada

  @E2-4
  Escenario: Una descripción demasiado larga se señala en su campo
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechazará el próximo cambio del proyecto con el error "project_description_too_long"
    Cuando abre el proyecto "PC"
    Y pulsa «Editar proyecto»
    Y guarda el proyecto
    Entonces el formulario del proyecto dice que la descripción es demasiado larga

  @E2-4
  Escenario: Si alguien lo cambió antes, se muestran los datos de ahora
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Editar proyecto»
    Y otro admin cambia el nombre del proyecto "PC" a "Clientes"
    Y escribe en el formulario del proyecto el nombre "Portal", la clave "PC" y la descripción ""
    Y guarda el proyecto
    Entonces el formulario del proyecto avisa de que alguien lo cambió mientras tanto
    Y el formulario del proyecto tiene el nombre "Clientes" y la clave "PC"
    Cuando escribe en el formulario del proyecto el nombre "Portal", la clave "PC" y la descripción ""
    Y guarda el proyecto
    Entonces la cabecera muestra "Portal" con la clave "PC" y sin descripción

  @E2-4
  Escenario: Un enlace con la clave abre el proyecto y corrige la dirección
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando sigue un enlace al backlog del proyecto con la clave "PC"
    Entonces la cabecera muestra "Portal de clientes" con la clave "PC" y sin descripción
    Y la dirección es la del backlog del proyecto "PC"

  @E2-3
  Escenario: Borrar pide escribir la clave
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Eliminar proyecto»
    Y escribe "WEB" para confirmar que borra el proyecto
    Y confirma borrar el proyecto
    Entonces el modal dice que esa no es la clave del proyecto
    Y no se envía ninguna petición para borrar el proyecto

  @E2-3
  Escenario: El admin borra el proyecto y vuelve a Mis proyectos
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Eliminar proyecto»
    Y escribe "pc" para confirmar que borra el proyecto
    Y confirma borrar el proyecto
    Entonces está en Mis proyectos y ya no ve el proyecto "PC"

  @E2-3
  Escenario: Si la respuesta de borrar se pierde, se puede confirmar otra vez
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que la respuesta de borrar el proyecto se perderá una vez
    Cuando abre el proyecto "PC"
    Y pulsa «Eliminar proyecto»
    Y escribe "PC" para confirmar que borra el proyecto
    Y confirma borrar el proyecto
    Entonces el modal de borrar avisa del fallo
    Cuando confirma borrar el proyecto
    Entonces está en Mis proyectos y ya no ve el proyecto "PC"

  @E2-3 @E2-4 @E3-3
  Escenario: Un miembro no cambia ni borra el proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Editar proyecto»
    Entonces no se abre ningún modal del proyecto
    Cuando pulsa «Eliminar proyecto»
    Entonces no se abre ningún modal del proyecto
