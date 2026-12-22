# language: es
@E2-4
Característica: Cambiar el nombre, la clave y la descripción de un proyecto
  Como admin del proyecto
  quiero cambiar el nombre, la clave y la descripción del proyecto, y que
  las claves antiguas sigan funcionando como alias.

  La clave que deja un proyecto sigue siendo suya para siempre (D10): el
  proyecto se abre también con ella, ningún otro de la organización puede
  usarla y él mismo puede recuperarla.

  Antecedentes:
    Dado la organización "Acme"
    Y que "marta" puede crear proyectos en "Acme"
    Y que "luis" pertenece a "Acme"
    Y que "sara" pertenece a "Acme"
    Y que "marta" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"

  Escenario: El admin cambia los tres datos
    Cuando "marta" cambia el proyecto "APP" a "Tienda" con la clave "TIENDA" y la descripción "Venta en línea"
    Entonces la operación se acepta
    Y el proyecto "TIENDA" se llama "Tienda" y su descripción es "Venta en línea"
    Y se emite un solo evento "ProjectEdited"

  Escenario: La clave antigua sigue abriendo el proyecto
    Dado que "marta" cambió el proyecto "APP" a "Tienda" con la clave "TIENDA" y la descripción ""
    Cuando "marta" abre en "Acme" el proyecto "app"
    Entonces abre el proyecto "TIENDA" con el nombre "Tienda"

  Escenario: Las claves de varios cambios siguen abriendo el proyecto
    Dado que "marta" cambió el proyecto "APP" a "Tienda" con la clave "TIENDA" y la descripción ""
    Y que "marta" cambió el proyecto "TIENDA" a "Tienda" con la clave "SHOP" y la descripción ""
    Cuando "marta" abre en "Acme" el proyecto "APP"
    Entonces abre el proyecto "SHOP" con el nombre "Tienda"

  Escenario: Un proyecto nuevo no puede tomar una clave antigua de otro
    Dado que "marta" cambió el proyecto "APP" a "Tienda" con la clave "TIENDA" y la descripción ""
    Cuando "marta" crea en "Acme" el proyecto "Otra" con la clave "APP" y la plantilla Scrum
    Entonces la creación se rechaza porque la clave ya existe en la organización

  Esquema del escenario: No se puede tomar la clave de otro proyecto, ni una que tuvo
    Dado que "marta" cambió el proyecto "APP" a "Tienda" con la clave "TIENDA" y la descripción ""
    Y que "marta" creó en "Acme" el proyecto "Web" con la clave "WEB"
    Cuando "marta" cambia el proyecto "WEB" a "Web" con la clave "<clave>" y la descripción ""
    Entonces la operación se rechaza porque la clave ya existe en la organización
    Y el proyecto "WEB" se llama "Web" y no tiene descripción

    Ejemplos:
      | clave  |
      | TIENDA |
      | APP    |

  Escenario: El proyecto recupera una clave que tuvo
    Dado que "marta" cambió el proyecto "APP" a "Tienda" con la clave "TIENDA" y la descripción ""
    Cuando "marta" cambia el proyecto "TIENDA" a "Tienda" con la clave "APP" y la descripción ""
    Entonces la operación se acepta
    Y el proyecto "TIENDA" tiene la clave "APP"

  Escenario: Una descripción con solo espacios la quita
    Dado que "marta" cambió el proyecto "APP" a "Tienda" con la clave "APP" y la descripción "Venta en línea"
    Cuando "marta" cambia el proyecto "APP" a "Tienda" con la clave "APP" y la descripción "   "
    Entonces la operación se acepta
    Y el proyecto "APP" se llama "Tienda" y no tiene descripción

  Escenario: Guardar lo mismo no cambia nada
    Cuando "marta" cambia el proyecto "APP" a "Aplicación móvil" con la clave "app" y la descripción ""
    Entonces la operación se acepta
    Y no se emite el evento "ProjectEdited"

  Esquema del escenario: Los datos siguen las reglas de crear un proyecto
    Cuando "marta" cambia el proyecto "APP" a "<nombre>" con la clave "<clave>" y la descripción ""
    Entonces la operación se rechaza porque <motivo>
    Y no se emite el evento "ProjectEdited"

    Ejemplos:
      | nombre | clave | motivo                     |
      |        | APP   | el nombre no es válido     |
      | Tienda | A     | la clave no es válida      |
      | Tienda | 1APP  | la clave no es válida      |

  Escenario: Una descripción de más de 2000 caracteres se rechaza
    Cuando "marta" cambia el proyecto "APP" con una descripción de 2001 caracteres
    Entonces la operación se rechaza porque la descripción no es válida

  Escenario: Una descripción de 2000 caracteres se acepta
    Cuando "marta" cambia el proyecto "APP" con una descripción de 2000 caracteres
    Entonces la operación se acepta

  Esquema del escenario: Solo un admin del proyecto lo cambia
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Cuando "luis" cambia el proyecto "APP" a "Tienda" con la clave "TIENDA" y la descripción ""
    Entonces la operación se rechaza porque no tiene permiso
    Y el proyecto "APP" se llama "Aplicación móvil" y no tiene descripción

    Ejemplos:
      | papel        |
      | miembro      |
      | solo lectura |

  Escenario: Quien no es miembro no sabe si el proyecto existe
    Cuando "sara" cambia el proyecto "APP" a "Tienda" con la clave "TIENDA" y la descripción ""
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: De dos cambios a la vez solo se guarda uno
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "marta" y "luis" cambian a la vez el proyecto "APP"
    Entonces solo una de las dos operaciones se acepta
    Y la otra operación se rechaza porque el proyecto cambió mientras tanto
    Y se emite un solo evento "ProjectEdited"

  Escenario: Un formulario abierto antes de otro cambio no lo pisa
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "marta" cambió el proyecto "APP" a "Tienda" con la clave "TIENDA" y la descripción ""
    Cuando "luis" cambia el proyecto "TIENDA" con la revisión 1
    Entonces la operación se rechaza porque el proyecto cambió mientras tanto
