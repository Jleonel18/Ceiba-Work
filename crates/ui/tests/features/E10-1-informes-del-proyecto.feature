# language: es
@E10-1
Característica: Los informes del proyecto en la interfaz
  Como miembro del proyecto
  quiero una pestaña con el burndown, la velocidad y la distribución de tareas.

  La pestaña «Informes» (D97) enseña el burndown del sprint abierto o del
  último que se cerró, y deja elegir otro. El burndown y la velocidad se ven
  en puntos o en tareas. Al volver a la pestaña se lee de nuevo.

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
    Y que "pedro.r" ya inició sesión en el navegador

  Regla: Con sprints

    Antecedentes:
      Dado que en el proyecto "PC" se han hecho estos sprints:
        | sprint   | tareas comprometidas | puntos comprometidos | tareas terminadas | puntos terminados |
        | Sprint 1 | 5                    | 20                   | 4                 | 15                |
        | Sprint 2 | 6                    | 24                   | 6                 | 20                |
      Y que en el proyecto "PC" el "Sprint 3" está abierto con 4 tareas y 11 puntos

    Escenario: Se abre en el sprint abierto y en puntos
      Cuando abre la pestaña «Informes» del proyecto "PC"
      Entonces ve el burndown del "Sprint 3"
      Y lo que queda es 11 en puntos
      Y puede elegir el burndown de "Sprint 3, Sprint 2, Sprint 1"
      Y la velocidad media es 17.5 en puntos

    Escenario: En tareas
      Dado que abre la pestaña «Informes» del proyecto "PC"
      Cuando elige ver los informes en tareas
      Entonces lo que queda es 4 en tareas
      Y la velocidad media es 5 en tareas

    Escenario: El burndown de otro sprint
      Dado que abre la pestaña «Informes» del proyecto "PC"
      Cuando elige el burndown del "Sprint 1"
      Entonces ve el burndown del "Sprint 1"

    Escenario: Al volver a la pestaña se lee de nuevo y se queda en lo elegido
      Dado que abre la pestaña «Informes» del proyecto "PC"
      Y que elige el burndown del "Sprint 1"
      Y que elige ver los informes en tareas
      Y que vuelve al tablero del proyecto "PC"
      Y que en el proyecto "PC" se han hecho estos sprints:
        | sprint   | tareas comprometidas | puntos comprometidos | tareas terminadas | puntos terminados |
        | Sprint 0 | 5                    | 20                   | 2                 | 1                 |
      Cuando abre la pestaña «Informes» del proyecto "PC"
      Entonces ve el burndown del "Sprint 1"
      Y la velocidad media es 4 en tareas

    Escenario: Si el sprint elegido no se puede leer, sigue el que se veía
      Dado que abre la pestaña «Informes» del proyecto "PC"
      Y que el servidor falla una vez al dar los informes
      Cuando elige el burndown del "Sprint 1"
      Entonces ve el burndown del "Sprint 3"
      Y los informes avisan de que no se pudieron poner al día
      Cuando reintenta cargar los informes
      Entonces ve el burndown del "Sprint 1"
      Y los informes no avisan de nada

    Escenario: Si el sprint elegido ya no existe, se vuelve al de siempre
      Dado que abre la pestaña «Informes» del proyecto "PC"
      Y que elige el burndown del "Sprint 1"
      Y que vuelve al tablero del proyecto "PC"
      Y que el servidor ya no conoce el "Sprint 1" del proyecto "PC"
      Cuando abre la pestaña «Informes» del proyecto "PC"
      Entonces ve el burndown del "Sprint 3"

  Regla: Sin puntos o sin sprints

    Escenario: Sin puntos en ningún sitio, se cuenta en tareas
      Dado que en el proyecto "PC" el "Sprint 1" está abierto con 4 tareas y 0 puntos
      Cuando abre la pestaña «Informes» del proyecto "PC"
      Entonces lo que queda es 4 en tareas

    Escenario: Sin sprints se ve la distribución
      Dado que en el proyecto "PC" "pedro.r" tiene 3 tareas sin terminar y 2 hechas
      Cuando abre la pestaña «Informes» del proyecto "PC"
      Entonces no ve ningún burndown
      Y no ve la velocidad
      Y ve que "pedro.r" tiene 3 tareas sin terminar y 2 hechas

    Escenario: Si no se pueden cargar, se reintenta
      Dado que el servidor falla una vez al dar los informes
      Cuando abre la pestaña «Informes» del proyecto "PC"
      Entonces los informes avisan de que no se pudieron cargar
      Cuando reintenta cargar los informes
      Entonces no ve ningún burndown

    Escenario: Quien dejó de ser miembro ya no ve el proyecto
      Dado que un admin quitó a "pedro.r" del proyecto "PC"
      Cuando abre la pestaña «Informes» del proyecto "PC"
      Entonces ve que el proyecto ya no existe para esa persona
