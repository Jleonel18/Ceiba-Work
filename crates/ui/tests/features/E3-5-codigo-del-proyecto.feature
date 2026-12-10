# language: es
@E3-5 @E13-3
Característica: Ver y regenerar el código del proyecto desde la interfaz web
  Como admin del proyecto
  quiero ver el código del proyecto para compartirlo y poder regenerarlo.

  El código está en el raíl de la página del proyecto; regenerarlo pide
  confirmación (docs/mockups/proyecto-miembros.html, D36).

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
    Y que el proyecto "PC" tiene el código "K7PM-XQ4R-9WTD"

  Escenario: El admin del proyecto ve el código y lo copia
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Entonces ve el código del proyecto "K7PM-XQ4R-9WTD"
    Cuando pulsa «Copiar» en el código del proyecto
    Entonces el portapapeles tiene "K7PM-XQ4R-9WTD"

  Escenario: Regenerar pide confirmación y muestra el código nuevo
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el próximo código del proyecto es "M3WX-7QPT-2KRD"
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y pulsa «Regenerar» en el código del proyecto
    Entonces ve el modal para regenerar el código del proyecto
    Cuando confirma regenerar el código
    Entonces ve el código del proyecto "M3WX-7QPT-2KRD"

  @E3-3
  Escenario: Un miembro no ve el código del proyecto
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Entonces no ve el código del proyecto
    Y no se envía ninguna petición para ver el código del proyecto
