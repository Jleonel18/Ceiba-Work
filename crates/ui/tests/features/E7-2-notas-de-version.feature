# language: es
@E7-2
Característica: Las notas de versión se generan solas
  Como miembro del proyecto
  quiero que las notas de cada versión salgan de sus tareas, sin escribirlas,
  para contar qué se entrega y copiarlas donde haga falta.

  Las notas no se guardan (D85): se leen de las tareas cada vez que se abren.
  Mientras la versión está sin publicar solo cuentan las terminadas.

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
      | Hecho     | hecho     |
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo     | título                 | estado    | padre |
      | PC-1  | épica    | Acceso                 | Hecho     |       |
      | PC-2  | error    | La sesión se cierra    | Hecho     |       |
      | PC-3  | historia | Entrar con contraseña  | Hecho     | PC-1  |
      | PC-4  | subtarea | Formulario             | Hecho     | PC-3  |
      | PC-5  | tarea    | Publicar la aplicación | Por hacer |       |
      | PC-6  | historia | Recuperar la cuenta    | Hecho     |       |
      | PC-7  | tarea    | Revisar los textos     | Hecho     |       |
    Y que el proyecto "PC" tiene las versiones "1.0" y "1.1"
    Y que en el proyecto "PC" las tareas "PC-1, PC-2, PC-3, PC-5, PC-6" están en la versión "1.0"
    Y que "pedro.r" ya inició sesión en el navegador

  Escenario: Las notas agrupan por tipo lo terminado
    Cuando abre las notas de la versión "1.0" del proyecto "PC"
    Entonces las notas tienen estas tareas:
      | grupo    | clave | título                |
      | épica    | PC-1  | Acceso                |
      | historia | PC-3  | Entrar con contraseña |
      | historia | PC-6  | Recuperar la cuenta   |
      | error    | PC-2  | La sesión se cierra   |

  Escenario: Las de una versión sin publicar son un borrador y dicen cuánto falta
    Cuando abre las notas de la versión "1.0" del proyecto "PC"
    Entonces las notas son un borrador con 1 tarea sin terminar

  Escenario: Al terminar una tarea, sale en las notas al volver a abrirlas
    Dado que abre la pestaña «Versiones» del proyecto "PC"
    Y que abre las notas de la versión "1.0"
    Y que cierra las notas
    Y que otra persona deja la tarea "PC-5" del proyecto "PC" en "Hecho"
    Cuando abre las notas de la versión "1.0"
    Entonces las notas incluyen "PC-5"
    Y las notas son un borrador con 0 tareas sin terminar

  Escenario: Lo entregado sigue en las notas aunque después se reabra
    Dado que otra persona publica la versión "1.0"
    Y que otra persona deja la tarea "PC-2" del proyecto "PC" en "Por hacer"
    Cuando abre las notas de la versión "1.0" del proyecto "PC"
    Entonces las notas incluyen "PC-2"
    Y las notas no incluyen "PC-5"
    Y las notas no son un borrador

  Escenario: Lo abierto de una versión recién publicada no sale mientras se mueve
    Dado que abre la pestaña «Versiones» del proyecto "PC"
    Y que el servidor tarda en mover lo abierto de una versión publicada
    Y que pulsa «Publicar» en la versión "1.0"
    Cuando confirma la publicación
    Y abre las notas de la versión "1.0"
    Entonces las notas no incluyen "PC-5"

  Escenario: Una versión sin nada terminado no tiene qué copiar
    Cuando abre las notas de la versión "1.1" del proyecto "PC"
    Entonces las notas están vacías
    Cuando copia las notas
    Entonces el portapapeles está vacío

  Escenario: Copiar las notas en Markdown
    Dado que la versión "1.0" tiene la descripción "Primera entrega"
    Cuando abre las notas de la versión "1.0" del proyecto "PC"
    Y copia las notas
    Entonces ve que las notas se copiaron
    Y el portapapeles tiene estas notas:
      """
      # Portal de clientes 1.0

      Primera entrega

      ## Épicas

      - PC-1 · Acceso

      ## Historias

      - PC-3 · Entrar con contraseña
      - PC-6 · Recuperar la cuenta

      ## Errores

      - PC-2 · La sesión se cierra
      """

  Escenario: Si no se pudieron copiar, se dice
    Dado que el navegador no deja copiar
    Cuando abre las notas de la versión "1.0" del proyecto "PC"
    Y copia las notas
    Entonces ve que las notas no se pudieron copiar

  Escenario: Si no se pueden leer las tareas, se dice y se reintenta
    Dado que abre la pestaña «Versiones» del proyecto "PC"
    Y que el servidor no puede leer las tareas
    Cuando abre las notas de la versión "1.0"
    Entonces ve que las notas no se pudieron cargar
    Cuando el servidor vuelve a leer las tareas y reintenta las notas
    Entonces las notas incluyen "PC-3"

  Escenario: Quien solo lee también ve las notas
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre las notas de la versión "1.0" del proyecto "PC"
    Entonces las notas incluyen "PC-3"
