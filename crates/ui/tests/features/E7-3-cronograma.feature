# language: es
@E7-3
Característica: Ver y planificar el proyecto en un cronograma
  Como miembro del proyecto
  quiero ver las épicas y sus tareas en el tiempo, con su avance, y moverlas
  para saber qué toca, cuándo, y replanificar sin abrir cada tarea.

  La pestaña «Cronograma» es del núcleo (D77) y lee lo mismo que el tablero.
  Cada fila es una tarea: las épicas primero, con sus hijas debajo, y después
  las que no tienen épica. Su barra va del inicio al vencimiento. Quien no
  tiene fechas toma las de su sprint y, si no, las que abarcan sus hijas; esas
  barras se dibujan distintas porque nadie las escribió. Mover o estirar una
  barra guarda las dos fechas de esa tarea con la misma petición que editarla.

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
      | clave | tipo     | título                 | estado    | padre |
      | PC-1  | épica    | Acceso                 | En curso  |       |
      | PC-2  | historia | Entrar con contraseña  | Hecho     | PC-1  |
      | PC-3  | historia | Recuperar la cuenta    | En curso  | PC-1  |
      | PC-4  | subtarea | Formulario             | Por hacer | PC-3  |
      | PC-5  | tarea    | Publicar la aplicación | Por hacer |       |
      | PC-6  | épica    | Pagos                  | Por hacer |       |
      | PC-7  | tarea    | Revisar los textos     | Por hacer |       |
    Y que las tareas del proyecto "PC" tienen estas fechas:
      | clave | inicio     | vencimiento |
      | PC-2  | 2026-12-01 | 2026-12-10  |
      | PC-3  | 2026-12-08 | 2026-12-22  |
      | PC-5  | 2026-12-28 | 2027-01-08  |
    Y que el proyecto "PC" tiene un sprint planificado llamado "Sprint 2" con inicio "2027-01-04" y fin "2027-01-15"
    Y que en el proyecto "PC" la tarea "PC-7" está en el sprint "Sprint 2"

  # --- Lo que se ve ---

  Escenario: Las épicas van primero, con sus hijas debajo
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces el cronograma tiene estas filas:
      | tarea | nivel | barra                   | de donde sale |
      | PC-1  | 0     | 2026-12-01 a 2026-12-22 | sus hijas     |
      | PC-2  | 1     | 2026-12-01 a 2026-12-10 | propia        |
      | PC-3  | 1     | 2026-12-08 a 2026-12-22 | propia        |
      | PC-6  | 0     |                         |               |
      | PC-5  | 0     | 2026-12-28 a 2027-01-08 | propia        |
      | PC-7  | 0     | 2027-01-04 a 2027-01-15 | su sprint     |
    Y el tablero se ha pedido 1 vez
    Y las tareas se han pedido una sola vez

  Escenario: Cada épica dice cuánto lleva
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces la fila "PC-1" del cronograma lleva 1 de 2 tareas hechas
    Y la fila "PC-6" del cronograma no tiene avance

  Escenario: Las filas se abren y se cierran
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y abre o cierra la fila "PC-3" del cronograma
    Entonces las filas del cronograma son "PC-1", "PC-2", "PC-3", "PC-4", "PC-6", "PC-5" y "PC-7"
    Cuando abre o cierra la fila "PC-1" del cronograma
    Entonces las filas del cronograma son "PC-1", "PC-6", "PC-5" y "PC-7"

  Escenario: Ocultar lo terminado deja el avance como estaba
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y oculta lo terminado en el cronograma
    Entonces las filas del cronograma son "PC-1", "PC-3", "PC-6", "PC-5" y "PC-7"
    Y la fila "PC-1" del cronograma lleva 1 de 2 tareas hechas

  Escenario: Una épica con fechas propias usa las suyas
    Dado que las tareas del proyecto "PC" tienen estas fechas:
      | clave | inicio     | vencimiento |
      | PC-1  | 2026-11-30 | 2027-01-31  |
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces la barra de "PC-1" va de "2026-11-30" a "2027-01-31" y es propia

  Escenario: Con una sola fecha la barra es de un día
    Dado que las tareas del proyecto "PC" tienen estas fechas:
      | clave | inicio | vencimiento |
      | PC-6  |        | 2027-02-01  |
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces la barra de "PC-6" va de "2027-02-01" a "2027-02-01" y es propia

  Escenario: El calendario abarca hoy, los sprints y todas las barras
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces si hoy es "2026-12-23" el calendario abarca del "2026-12-01" al "2027-01-15"
    Y si hoy es "2027-06-01" el calendario abarca del "2026-12-01" al "2027-06-01"

  Escenario: Una fecha disparatada no estira el calendario sin fin
    Dado que las tareas del proyecto "PC" tienen estas fechas:
      | clave | inicio     | vencimiento |
      | PC-6  | 0026-12-01 | 9026-12-01  |
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces si hoy es "2026-12-23" el calendario abarca como mucho 6 años

  Escenario: Se elige cuánto detalle se ve
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces el cronograma se ve por meses
    Cuando elige ver el cronograma por semanas
    Entonces el cronograma se ve por semanas

  Escenario: Abrir una tarea desde el cronograma y cambiarla mueve su barra
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y abre la tarea "PC-5"
    Y pulsa «Editar» en la tarea
    Y escribe el inicio "2027-02-01"
    Y escribe el vencimiento "2027-02-05"
    Y pulsa «Guardar» en la tarea
    Entonces la barra de "PC-5" va de "2027-02-01" a "2027-02-05" y es propia

  # --- Mover y estirar ---

  Escenario: Mover una barra la deja allí en el acto y guarda las dos fechas
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Entonces la barra de "PC-5" va de "2027-01-04" a "2027-01-15" y es propia
    Y la barra de "PC-5" espera la respuesta del servidor
    Cuando llega la respuesta
    Entonces la tarea "PC-5" tiene en el servidor las fechas "2027-01-04" y "2027-01-15"
    Y ninguna barra espera la respuesta del servidor
    Y las tareas se han pedido una sola vez

  Escenario: Mover una barra no toca lo demás de la tarea
    Dado que en el proyecto "PC" la tarea "PC-5" está en el sprint "Sprint 2"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Entonces la petición de las fechas de "PC-5" conserva lo demás de la tarea

  Escenario: Mover la barra que daban las hijas o el sprint da fechas propias
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-7" a "2027-01-06" y "2027-01-08"
    Entonces la barra de "PC-7" va de "2027-01-06" a "2027-01-08" y es propia

  Escenario: Dar fechas a una tarea que no tiene
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-6" a "2027-01-18" y "2027-01-29"
    Entonces la tarea "PC-6" tiene en el servidor las fechas "2027-01-18" y "2027-01-29"

  Escenario: Soltar una barra donde estaba no envía nada
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-5" a "2026-12-28" y "2027-01-08"
    Entonces no se envía ninguna petición para cambiar fechas

  Escenario: Un inicio después del vencimiento no se envía
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-5" a "2027-01-15" y "2027-01-04"
    Entonces no se envía ninguna petición para cambiar fechas

  Escenario: Mientras unas fechas esperan respuesta no se cambian otras
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Entonces no puede mover barras del cronograma
    Cuando lleva la barra de "PC-3" a "2027-01-04" y "2027-01-15"
    Y llega la respuesta
    Entonces puede mover barras del cronograma
    Y la barra de "PC-3" va de "2026-12-08" a "2026-12-22" y es propia

  Escenario: Quien solo lee ve el cronograma y no lo cambia
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Entonces no puede mover barras del cronograma
    Cuando lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Entonces no se envía ninguna petición para cambiar fechas

  # --- Cuando no sale bien ---

  Escenario: Si alguien cambió la tarea, la barra vuelve y se dice
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y otra persona cambia en el servidor la prioridad de la tarea "PC-5" a "alta"
    Y lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Entonces la barra de "PC-5" va de "2026-12-28" a "2027-01-08" y es propia
    Y el cronograma avisa de que la tarea cambió mientras tanto
    Cuando lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Entonces la tarea "PC-5" tiene en el servidor las fechas "2027-01-04" y "2027-01-15"
    Y el cronograma no avisa de nada

  Escenario: Sin respuesta y sin guardarse, la barra vuelve y se dice
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que la siguiente edición de una tarea no llega al servidor
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Entonces el cronograma avisa de que no sabe si se guardó
    Y la barra de "PC-5" va de "2026-12-28" a "2027-01-08" y es propia

  Escenario: Sin respuesta pero guardadas, el aviso se quita al leerlo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde a la siguiente edición de una tarea
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Entonces la barra de "PC-5" va de "2027-01-04" a "2027-01-15" y es propia
    Y el cronograma no avisa de nada
    Y se envió una sola petición para editar la tarea

  Escenario: Si ya no puede escribir, se dice y deja de poder mover barras
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y en el servidor "pedro.r" pasa a solo lectura en el proyecto "PC"
    Y lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Entonces el cronograma avisa de que ya no puede cambiar fechas
    Y no puede mover barras del cronograma
    Y la barra de "PC-5" va de "2026-12-28" a "2027-01-08" y es propia

  Escenario: Si la tarea ya no existe, su fila desaparece y se dice
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el cronograma del proyecto "PC"
    Y otra persona elimina en el servidor la tarea "PC-5"
    Y lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Entonces el cronograma avisa de que la tarea ya no existe
    Y las filas del cronograma son "PC-1", "PC-2", "PC-3", "PC-6" y "PC-7"

  Escenario: Las fechas guardadas llegan aunque se haya ido a otra pestaña
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre el cronograma del proyecto "PC"
    Y lleva la barra de "PC-5" a "2027-01-04" y "2027-01-15"
    Y vuelve al tablero del proyecto "PC"
    Y llega la respuesta
    Y abre el cronograma del proyecto "PC"
    Entonces la barra de "PC-5" va de "2027-01-04" a "2027-01-15" y es propia
