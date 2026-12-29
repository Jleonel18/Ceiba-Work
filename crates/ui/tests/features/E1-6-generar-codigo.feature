# language: es
@E1-6 @E13-3
Característica: Generar un código de un solo uso para un miembro
  Como owner o admin de la organización
  quiero generar un código de un solo uso para un miembro que olvidó su contraseña
  para que elija una nueva sin que yo llegue a conocerla.

  Se hace desde el menú de la fila del miembro en la pestaña «Organización»,
  en un modal de dos pasos: primero se explica y después se muestra el
  código una sola vez (docs/mockups/organizacion.html, D36).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario  | papel   |
      | lucia.m  | owner   |
      | andres.v | admin   |
      | pedro.r  | miembro |
      | sofia.g  | miembro |

  Escenario: El owner genera un código y lo ve una sola vez
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el próximo código de un solo uso es "9f3c1a7e0b44d2c8"
    Cuando abre la pestaña Organización
    Y elige «Código de un solo uso» en la fila de "pedro.r"
    Entonces ve el modal para generar un código para "pedro.r"
    Cuando pulsa «Generar código»
    Entonces ve el código de un solo uso "9f3c1a7e0b44d2c8" con su vencimiento
    Cuando pulsa «Listo»
    Entonces el modal se cierra
    Y ya no ve el código de un solo uso

  Escenario: El código se puede copiar al portapapeles
    Dado que "andres.v" ya inició sesión en el navegador
    Y que el próximo código de un solo uso es "9f3c1a7e0b44d2c8"
    Cuando abre la pestaña Organización
    Y elige «Código de un solo uso» en la fila de "pedro.r"
    Y pulsa «Generar código»
    Y pulsa «Copiar código»
    Entonces el portapapeles tiene "9f3c1a7e0b44d2c8"

  Escenario: Si el miembro pertenece a otra organización, se explica dentro del modal
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor responde a generar el código con el error "belongs_to_another_organization"
    Cuando abre la pestaña Organización
    Y elige «Código de un solo uso» en la fila de "pedro.r"
    Y pulsa «Generar código»
    Entonces ve dentro del modal el aviso de que "pedro.r" pertenece a otra organización
    Y no ve ningún código de un solo uso

  Escenario: Cancelar no genera ningún código
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y elige «Código de un solo uso» en la fila de "pedro.r"
    Y pulsa «Cancelar»
    Entonces el modal se cierra
    Y no se envía ninguna petición para generar un código

  # La propia fila de un admin solo ofrece «Dejar de ser admin» (E18-4).
  Escenario: Ni la fila del owner ni la propia tienen acciones
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces la fila de "lucia.m" no tiene acciones
    Y la fila de "andres.v" no tiene acciones
    Y la fila de "pedro.r" tiene acciones

  @E3-3
  Escenario: Un miembro no ve acciones en ninguna fila
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces ninguna fila tiene acciones
