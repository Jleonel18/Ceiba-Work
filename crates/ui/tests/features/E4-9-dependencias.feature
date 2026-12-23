# language: es
@E4-9
Característica: Ver y decir qué tareas bloquean a otras
  Como miembro del proyecto
  quiero decir qué hay que terminar antes que cada tarea y verlo en el tablero
  y en el cronograma
  para no empezar lo que todavía no se puede hacer.

  «Bloqueada por» es un campo más del formulario de una tarea (D78). Es un
  aviso: una tarea bloqueada se puede mover igual. Deja de estarlo cuando las
  que la bloquean están hechas. El cronograma une las dos barras con una
  flecha y avisa cuando una empieza antes de que acabe la que la bloquea.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | lucia.m | owner   |
      | pedro.r | miembro |
      | sofia.g | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
      | pedro.r | miembro              |
      | sofia.g | solo lectura         |
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | En curso  | en curso  |
      | Hecho     | hecho     |
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título               | estado    | padre |
      | PC-1  | épica | Pagos                | En curso  |       |
      | PC-2  | tarea | Diseñar el pago      | En curso  | PC-1  |
      | PC-3  | tarea | Programar el pago    | Por hacer | PC-1  |
      | PC-4  | tarea | Contratar la pasarela | Hecho    |       |
      | PC-5  | tarea | Publicar el pago     | Por hacer |       |
    Y que las tareas del proyecto "PC" tienen estas fechas:
      | clave | inicio     | vencimiento |
      | PC-2  | 2026-12-01 | 2026-12-10  |
      | PC-3  | 2026-12-11 | 2026-12-18  |
      | PC-4  | 2026-12-01 | 2026-12-20  |
      | PC-5  | 2026-12-15 | 2026-12-16  |
    Y que en el proyecto "PC" a la tarea "PC-3" la bloquean "PC-2" y "PC-4"
    Y que en el proyecto "PC" a la tarea "PC-5" la bloquean "PC-3"

  # --- El tablero y el panel ---

  Escenario: Una tarea está bloqueada mientras falte alguna de las que espera
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces la tarea "PC-3" espera a "PC-2"
    Y la tarea "PC-5" espera a "PC-3"
    Y la tarea "PC-2" no espera a ninguna
    Y la tarea "PC-2" bloquea a "PC-3"

  Escenario: Al terminar la que bloquea, la otra queda libre
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando otra persona mueve en el servidor la tarea "PC-2" a la columna "Hecho"
    Y abre el proyecto "PC"
    Entonces la tarea "PC-3" no espera a ninguna
    Y la tarea "PC-2" no bloquea a ninguna

  Escenario: Se dice qué la bloquea al editarla
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-5"
    Y pulsa «Editar» en la tarea
    Entonces el formulario dice que la bloquean "PC-3"
    Cuando añade "PC-2" a las que la bloquean
    Y quita "PC-3" de las que la bloquean
    Y pulsa «Guardar» en la tarea
    Entonces se pide que a la tarea "PC-5" la bloqueen "PC-2"
    Y la tarea "PC-5" espera a "PC-2"

  Escenario: Editar otra cosa no toca lo que la bloquea
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-5"
    Y pulsa «Editar» en la tarea
    Y cambia el título a "Publicar"
    Y pulsa «Guardar» en la tarea
    Entonces la petición no dice qué bloquea a la tarea
    Y la tarea "PC-5" espera a "PC-3"

  Escenario: Solo se ofrecen las que pueden bloquearla
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y pulsa «Editar» en la tarea
    Entonces el formulario ofrece como bloqueadoras "PC-1"

  Esquema del escenario: El servidor no lo admite
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza la siguiente edición de una tarea con "<código>"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-5"
    Y pulsa «Editar» en la tarea
    Y añade "PC-2" a las que la bloquean
    Y pulsa «Guardar» en la tarea
    Entonces ve bajo lo que la bloquea que <motivo>
    Y las tareas se han pedido <veces> veces

    Ejemplos:
      | código            | motivo               | veces |
      | blocker_not_found | una ya no existe     | 2     |
      | blocked_in_circle | se esperarían ambas  | 2     |
      | too_many_blockers | son demasiadas       | 1     |

  Escenario: Una que se eliminó mientras tanto se quita sola al volver a guardar
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-5"
    Y pulsa «Editar» en la tarea
    Y añade "PC-2" a las que la bloquean
    Y otra persona elimina en el servidor la tarea "PC-2"
    Y pulsa «Guardar» en la tarea
    Entonces ve bajo lo que la bloquea que una ya no existe
    Cuando pulsa «Guardar» en la tarea
    Entonces la petición no dice qué bloquea a la tarea
    Y la tarea "PC-5" espera a "PC-3"

  # --- El cronograma ---

  Escenario: El cronograma une cada tarea con las que la bloquean
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces el cronograma tiene estas flechas:
      | de   | a    | choca |
      | PC-2 | PC-3 | no    |
      | PC-4 | PC-3 | no    |
      | PC-3 | PC-5 | sí    |
    Y la fila "PC-5" del cronograma avisa de que empieza antes de que acabe "PC-3"
    Y la fila "PC-3" del cronograma no avisa de ningún choque

  Escenario: Al mover la barra el choque se resuelve
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-5" a "2026-12-19" y "2026-12-20"
    Entonces la fila "PC-5" del cronograma no avisa de ningún choque
    Y la petición no dice qué bloquea a la tarea

  Escenario: Las flechas son de las filas que se ven
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y abre o cierra la fila "PC-1" del cronograma
    Entonces el cronograma no tiene flechas
