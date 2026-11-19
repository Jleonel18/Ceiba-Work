# language: es
@E1-7 @E13-3
Característica: Expulsar y readmitir desde la interfaz web
  Como owner o admin de la organización
  quiero expulsar a un miembro y poder readmitirlo,
  sin borrar su historial.

  Expulsar se hace desde el menú de la fila y pide confirmación; readmitir
  se hace desde el filtro «Expulsados» y no la pide
  (docs/mockups/organizacion.html, D36).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario  | papel   | correo                | expulsado |
      | lucia.m  | owner   | lucia@tallernorte.mx  | no        |
      | andres.v | admin   | andres@tallernorte.mx | no        |
      | pedro.r  | miembro | pedro@tallernorte.mx  | no        |
      | diego.h  | miembro | diego@tallernorte.mx  | sí        |
    Y que "lucia.m" ya inició sesión en el navegador

  Escenario: Expulsar pide confirmación y lleva a la persona a «Expulsados»
    Cuando abre la pestaña Organización
    Y elige «Expulsar» en la fila de "pedro.r"
    Entonces ve el modal para expulsar a "pedro.r"
    Cuando confirma la expulsión
    Entonces el modal se cierra
    Y "pedro.r" no aparece entre los activos
    Y "pedro.r" está expulsado de "Taller Norte" en el servidor
    Cuando elige el filtro de estado «Expulsados»
    Entonces ve a "pedro.r" entre los expulsados

  Escenario: Cancelar no expulsa a nadie
    Cuando abre la pestaña Organización
    Y elige «Expulsar» en la fila de "pedro.r"
    Y pulsa «Cancelar»
    Entonces el modal se cierra
    Y no se envía ninguna petición para expulsar
    Y "pedro.r" sigue entre los activos

  Escenario: Readmitir devuelve a la persona a los activos con un aviso
    Cuando abre la pestaña Organización
    Y elige el filtro de estado «Expulsados»
    Y pulsa «Readmitir» en la fila de "diego.h"
    Entonces ve el aviso de que "diego.h" vuelve a ser miembro
    Y "diego.h" no está expulsado de "Taller Norte" en el servidor
    Cuando elige el filtro de estado «Activos»
    Entonces ve a "diego.h" entre los activos

  Escenario: Si la lista cambió mientras tanto, se vuelve a cargar con un aviso
    Dado que el servidor responde a expulsar con el error "changed_meanwhile"
    Cuando abre la pestaña Organización
    Y elige «Expulsar» en la fila de "pedro.r"
    Y confirma la expulsión
    Entonces el modal se cierra
    Y ve el aviso de que alguien lo cambió mientras tanto
    Y los miembros se vuelven a cargar
    Cuando elige «Expulsar» en la fila de "pedro.r"
    Y confirma la expulsión
    Entonces "pedro.r" está expulsado de "Taller Norte" en el servidor
