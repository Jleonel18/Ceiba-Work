# language: es
@E6-4
Característica: Las épicas del backlog, con su avance
  Como miembro del proyecto
  quiero ver las épicas con su avance junto al backlog y quedarme con las tareas de una
  para ordenar lo que falta de ella sin perderme entre las demás.

  El panel «Épicas» de la pestaña «Backlog» lee lo mismo que las secciones
  (D57, D95): no pide nada más al servidor ni guarda nada. Lista las épicas
  por rango y después por número, con cuántas de sus tareas están hechas; las
  que ya están hechas del todo no salen. Elegir una deja en las secciones solo
  sus tareas, y «Sin épica», las que no tienen. Ordenar funciona igual: la
  fila se coloca junto a la vecina que se ve.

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
      | PC-3  | historia | Recuperar la cuenta    | Por hacer | PC-1  |
      | PC-4  | subtarea | Correo con el enlace   | Hecho     | PC-3  |
      | PC-5  | tarea    | Publicar la aplicación | Por hacer |       |
      | PC-6  | error    | El enlace caduca       | Por hacer | PC-1  |
      | PC-7  | épica    | Pagos                  | Por hacer |       |
      | PC-8  | épica    | Diseño                 | Hecho     |       |
      | PC-9  | tarea    | Elegir los colores     | Hecho     | PC-8  |
      | PC-10 | tarea    | Revisar los textos     | Por hacer |       |
    Y que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Y que en el proyecto "PC" la tarea "PC-2" está en el sprint "Sprint 1"

  # --- Lo que se ve ---

  Escenario: El panel dice cuánto lleva cada épica
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Entonces el panel de épicas tiene:
      | épica | hechas | de |
      | PC-1  | 1      | 3  |
      | PC-7  | 0      | 0  |
    Y se ven las tareas de todas las épicas
    Y el tablero se ha pedido 1 vez
    Y las tareas se han pedido una sola vez

  Escenario: Las épicas van por rango y después por número
    Dado que en el servidor las tareas del proyecto "PC" tienen estos rangos:
      | clave | rango       |
      | PC-1  | 0000000009i |
      | PC-7  | 0000000002i |
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Entonces las épicas del panel son "PC-7" y "PC-1"

  Escenario: Una épica hecha con algo pendiente sigue en el panel
    Dado que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título            | estado    | padre |
      | PC-11 | tarea | Probar el tamaño  | Por hacer | PC-8  |
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Entonces las épicas del panel son "PC-1", "PC-7" y "PC-8"

  Escenario: Las tareas de un sprint cerrado cuentan en el avance
    Dado que en el proyecto "PC" la tarea "PC-2" está en un sprint cerrado
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Entonces el panel de épicas tiene:
      | épica | hechas | de |
      | PC-1  | 1      | 3  |
      | PC-7  | 0      | 0  |

  # --- Quedarse con una ---

  Escenario: Elegir una épica deja solo sus tareas en cada sección
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y elige la épica "PC-1" en el backlog
    Entonces el backlog tiene estas secciones:
      | sección  | tareas     |
      | Sprint 1 | PC-2       |
      | Backlog  | PC-3, PC-6 |
    Cuando elige la épica "PC-7" en el backlog
    Entonces el backlog tiene estas secciones:
      | sección  | tareas |
      | Sprint 1 |        |
      | Backlog  |        |
    Cuando elige ver las tareas de todas las épicas
    Entonces la sección "Backlog" tiene las tareas "PC-3", "PC-5", "PC-6", "PC-9" y "PC-10"

  Escenario: «Sin épica» deja las tareas que no tienen
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y elige las tareas sin épica en el backlog
    Entonces el backlog tiene estas secciones:
      | sección  | tareas      |
      | Sprint 1 |             |
      | Backlog  | PC-5, PC-10 |

  Escenario: La épica elegida sigue elegida al volver de otra pestaña
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y elige la épica "PC-1" en el backlog
    Y pulsa la pestaña «Tablero»
    Y pulsa la pestaña «Backlog»
    Entonces la sección "Backlog" tiene las tareas "PC-3" y "PC-6"

  Escenario: Si se elimina la épica elegida, vuelven todas las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y elige la épica "PC-7" en el backlog
    Y abre la tarea "PC-7"
    Y elimina la tarea abierta
    Entonces se ven las tareas de todas las épicas
    Y las épicas del panel son "PC-1"

  # --- Ordenar con una épica elegida ---

  Escenario: Una fila se ordena junto a la vecina que se ve
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y elige la épica "PC-1" en el backlog
    Y pulsa «Bajar» en la fila "PC-3"
    Entonces se pide ordenar la tarea "PC-3" después de "PC-6"
    Y la sección "Backlog" tiene las tareas "PC-6" y "PC-3"
    Cuando elige ver las tareas de todas las épicas
    Entonces la sección "Backlog" tiene las tareas "PC-5", "PC-6", "PC-3", "PC-9" y "PC-10"

  # --- Tareas nuevas ---

  Escenario: Una tarea nueva que no es de la épica elegida se ve
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y elige la épica "PC-1" en el backlog
    Y pulsa la pestaña «Tablero»
    Y pulsa «Nueva tarea»
    Y escribe el título "Traducir la ayuda"
    Y pulsa «Crear» en el modal de la tarea
    Y pulsa la pestaña «Backlog»
    Entonces se ven las tareas de todas las épicas

  Escenario: Una tarea nueva de la épica elegida no quita la elección
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el backlog del proyecto "PC"
    Y elige la épica "PC-1" en el backlog
    Y pulsa la pestaña «Tablero»
    Y pulsa «Nueva tarea»
    Y escribe el título "Cerrar la sesión"
    Y elige el padre "PC-1"
    Y pulsa «Crear» en el modal de la tarea
    Y pulsa la pestaña «Backlog»
    Entonces la sección "Backlog" tiene las tareas "PC-3", "PC-6" y "PC-11"
