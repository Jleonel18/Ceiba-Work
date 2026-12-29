# language: es
@E10-2
Característica: La actividad del proyecto en la interfaz
  Como miembro del proyecto
  quiero una pestaña con lo que ha pasado en él, para ponerme al día.

  La pestaña «Actividad» (D96) enseña lo más nuevo primero y trae más al
  pedirlo. Lo que pasó en una tarea se cuenta igual que en su historial y
  lleva a su panel. Al volver a la pestaña se lee de nuevo.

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
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | Hecho     | hecho     |
    Y que el proyecto "PC" tiene una tarea "Preparar el servidor"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que en el proyecto "PC" ha pasado esto, de lo más viejo a lo más nuevo:
      | quién   | qué                       |
      | lucia.m | añadió a sofia.g          |
      | lucia.m | comentó PC-1              |
      | sofia.g | empezó el sprint Sprint 1 |

  Escenario: La pestaña enseña lo más nuevo primero
    Cuando abre la pestaña «Actividad» del proyecto "PC"
    Entonces ve esta actividad:
      | quién   | qué                       |
      | sofia.g | empezó el sprint Sprint 1 |
      | lucia.m | comentó PC-1              |
      | lucia.m | añadió a sofia.g          |
    Y la actividad no ofrece «Cargar más»

  Escenario: Se nombra también a quien ya no está en el proyecto
    Cuando abre la pestaña «Actividad» del proyecto "PC"
    Entonces la actividad llama "sofia.g" a quien empezó el sprint

  Escenario: Una entrada lleva a su tarea
    Dado que abre la pestaña «Actividad» del proyecto "PC"
    Cuando abre desde la actividad la tarea "PC-1"
    Entonces ve el panel de la tarea "PC-1" con el título "Preparar el servidor"

  Escenario: Cargar más trae lo anterior
    Dado que en el proyecto "PC" se comentó 60 veces la tarea "PC-1"
    Cuando abre la pestaña «Actividad» del proyecto "PC"
    Entonces ve 50 entradas de actividad
    Y la actividad ofrece «Cargar más»
    Cuando carga más actividad
    Entonces ve 63 entradas de actividad
    Y la actividad no ofrece «Cargar más»

  Escenario: Si no se puede cargar, se reintenta
    Dado que el servidor falla una vez al dar la actividad
    Cuando abre la pestaña «Actividad» del proyecto "PC"
    Entonces la actividad avisa de que no se pudo cargar
    Cuando reintenta cargar la actividad
    Entonces ve 3 entradas de actividad

  Escenario: Si falla la página siguiente, lo cargado se queda
    Dado que en el proyecto "PC" se comentó 60 veces la tarea "PC-1"
    Y que abre la pestaña «Actividad» del proyecto "PC"
    Y que el servidor falla una vez al dar la actividad
    Cuando carga más actividad
    Entonces la actividad avisa de que no se pudo cargar más
    Y ve 50 entradas de actividad
    Cuando carga más actividad
    Entonces ve 63 entradas de actividad

  Escenario: Al volver a la pestaña se lee de nuevo
    Dado que abre la pestaña «Actividad» del proyecto "PC"
    Y que vuelve al tablero del proyecto "PC"
    Y que en el proyecto "PC" se comentó 2 veces la tarea "PC-1"
    Cuando abre la pestaña «Actividad» del proyecto "PC"
    Entonces ve 5 entradas de actividad

  Escenario: Si al volver no se puede leer, lo que se veía se queda con el aviso
    Dado que abre la pestaña «Actividad» del proyecto "PC"
    Y que vuelve al tablero del proyecto "PC"
    Y que el servidor falla una vez al dar la actividad
    Cuando abre la pestaña «Actividad» del proyecto "PC"
    Entonces ve 3 entradas de actividad
    Y la actividad avisa de que no se pudo poner al día
    Cuando reintenta cargar la actividad
    Entonces la actividad no avisa de nada

  Escenario: Quien dejó de ser miembro ya no ve el proyecto
    Dado que un admin quitó a "pedro.r" del proyecto "PC"
    Cuando abre la pestaña «Actividad» del proyecto "PC"
    Entonces ve que el proyecto ya no existe para esa persona
