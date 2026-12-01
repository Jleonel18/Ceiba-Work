# language: es
@E1-8 @E1-2 @E13-3
Característica: Ver y regenerar el código del equipo desde la interfaz web
  Como owner o admin de la organización
  quiero ver el código del equipo para compartirlo y poder regenerarlo.

  El código está en el raíl de la pestaña «Organización»; regenerarlo pide
  confirmación (docs/mockups/organizacion.html, D36).

  Antecedentes:
    Dado la organización "Taller Norte" con el código del equipo "H4NP-7WQC-3MXE"
    Y que en "Taller Norte" están estas personas:
      | usuario  | papel   |
      | lucia.m  | owner   |
      | andres.v | admin   |
      | sofia.g  | miembro |

  Escenario: Un admin ve el código del equipo y lo copia
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces ve el código del equipo "H4NP-7WQC-3MXE"
    Cuando pulsa «Copiar» en el código del equipo
    Entonces el portapapeles tiene "H4NP-7WQC-3MXE"
    Y ve que el código se copió

  Escenario: Regenerar pide confirmación y muestra el código nuevo
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el próximo código del equipo es "Q2RT-8MKX-5HNP"
    Cuando abre la pestaña Organización
    Y pulsa «Regenerar» en el código del equipo
    Entonces ve el modal para regenerar el código del equipo
    Cuando confirma regenerar el código
    Entonces el modal se cierra
    Y ve el código del equipo "Q2RT-8MKX-5HNP"

  Escenario: Si no se pudo regenerar, el modal se cierra con un aviso y el código sigue
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor responde a regenerar el código con el error "internal"
    Cuando abre la pestaña Organización
    Y pulsa «Regenerar» en el código del equipo
    Y confirma regenerar el código
    Entonces el modal se cierra
    Y ve el aviso de que algo salió mal
    Y ve el código del equipo "H4NP-7WQC-3MXE"

  Escenario: Cancelar deja el código como estaba
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Regenerar» en el código del equipo
    Y pulsa «Cancelar»
    Entonces el modal se cierra
    Y ve el código del equipo "H4NP-7WQC-3MXE"
    Y no se envía ninguna petición para regenerar el código del equipo

  @E3-3
  Escenario: Un miembro no ve el código del equipo
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Entonces no ve el código del equipo
    Y no se envía ninguna petición para ver el código del equipo
