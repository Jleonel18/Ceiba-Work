# language: es
@E13-3
Característica: Cambiar y borrar proyectos por la API
  Como admin de un proyecto
  quiero cambiar su nombre, su clave y su descripción, y borrarlo.

  Cambiar pide la revisión que se leyó, para no pisar el cambio de otra
  persona. La clave que tenía sigue abriendo el proyecto (D10, D68).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-22T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"

  @E2-4
  Escenario: El admin cambia los datos y la clave antigua sigue abriendo el proyecto
    Cuando "luis" cambia el proyecto "APP" al nombre "Tienda", la clave "shop" y la descripción "Venta en línea"
    Entonces el servidor responde 200
    Y la respuesta trae el proyecto "Tienda" con la clave "SHOP", la plantilla "scrum" y el papel "admin"
    Y la respuesta trae la descripción "Venta en línea" y la revisión 2
    Cuando "luis" abre el proyecto por la clave "APP"
    Entonces el servidor responde 200
    Y la respuesta trae el proyecto "Tienda" con la clave "SHOP", la plantilla "scrum" y el papel "admin"
    Cuando "luis" abre el proyecto por la clave "shop"
    Entonces el servidor responde 200

  @E2-4
  Escenario: Abrir por una clave que nadie tiene
    Cuando "luis" abre el proyecto por la clave "NADA"
    Entonces el servidor responde 404 con el error "project_not_found"

  @E2-4
  Escenario: Quien no es miembro tampoco lo abre por su clave
    Cuando "sara" abre el proyecto por la clave "APP"
    Entonces el servidor responde 404 con el error "project_not_found"

  @E2-4
  Esquema del escenario: Un dato que no cumple las reglas se rechaza con su código
    Cuando "luis" cambia el proyecto "APP" al nombre "<nombre>", la clave "<clave>" y la descripción "Venta"
    Entonces el servidor responde 422 con el error "<error>"

    Ejemplos:
      | nombre | clave | error                         |
      |        | APP   | project_name_missing          |
      | Tienda | A     | project_key_too_short         |
      | Tienda | AP-P  | project_key_invalid_character |

  @E2-4
  Escenario: Una descripción demasiado larga
    Cuando "luis" cambia el proyecto "APP" con una descripción de 2001 caracteres
    Entonces el servidor responde 422 con el error "project_description_too_long"

  @E2-4
  Escenario: La clave que otro proyecto tuvo no se puede usar
    Dado que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que "luis" ya cambió el proyecto "WEB" al nombre "Web", la clave "SITE" y la descripción ""
    Cuando "luis" cambia el proyecto "APP" al nombre "Tienda", la clave "WEB" y la descripción ""
    Entonces el servidor responde 409 con el error "project_key_taken"

  @E2-4
  Escenario: Un cambio sobre una revisión antigua no pisa el de otra persona
    Dado que "luis" ya cambió el proyecto "APP" al nombre "Tienda", la clave "APP" y la descripción ""
    Cuando "luis" cambia el proyecto "APP" con la revisión 1
    Entonces el servidor responde 409 con el error "changed_meanwhile"

  @E2-3
  Escenario: El admin borra el proyecto y deja de existir para todos
    Cuando "luis" borra el proyecto "APP"
    Entonces el servidor responde 204
    Y "luis" abre el proyecto "APP" y el servidor responde 404 con el error "project_not_found"
    Cuando "luis" abre el proyecto por la clave "APP"
    Entonces el servidor responde 404 con el error "project_not_found"
    Cuando "luis" crea el proyecto "Otra" con la clave "APP" y la plantilla "scrum"
    Entonces el servidor responde 201

  @E2-3 @E2-4 @E3-3
  Escenario: Quien no es admin no cambia ni borra el proyecto
    Dado que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Cuando "sara" cambia el proyecto "APP" al nombre "Tienda", la clave "SHOP" y la descripción ""
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "sara" borra el proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"
