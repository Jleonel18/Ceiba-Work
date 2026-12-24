# language: es
@E7-1
Característica: Las versiones en la interfaz
  Como miembro del proyecto
  quiero una pestaña con las versiones del proyecto, y elegir la versión de
  cada tarea en su panel.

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
    Y que "pedro.r" ya inició sesión en el navegador
    Y que el proyecto "PC" tiene las versiones "1.0" y "1.1"

  Escenario: La pestaña enseña primero lo que falta por publicar
    Dado que el proyecto "PC" tiene la versión publicada "0.9"
    Cuando abre la pestaña «Versiones» del proyecto "PC"
    Entonces ve las versiones "1.0, 1.1, 0.9" en ese orden

  Escenario: Crear una versión
    Dado que abre la pestaña «Versiones» del proyecto "PC"
    Cuando crea la versión "2.0" con la descripción "Acceso" y la fecha "2027-01-15"
    Entonces ve la versión "2.0" con la descripción "Acceso" y la fecha "2027-01-15"
    Y el diálogo de la versión está cerrado

  Escenario: Un nombre repetido se dice junto al nombre
    Dado que abre la pestaña «Versiones» del proyecto "PC"
    Cuando crea la versión "1.0"
    Entonces el diálogo de la versión sigue abierto y dice que ya hay otra con ese nombre

  Escenario: Editar una versión
    Dado que abre la pestaña «Versiones» del proyecto "PC"
    Cuando edita la versión "1.0" y la llama "1.0.1"
    Entonces ve las versiones "1.0.1, 1.1" en ese orden

  Escenario: Si alguien la cambió, el diálogo conserva lo escrito
    Dado que abre la pestaña «Versiones» del proyecto "PC"
    Y que abre el diálogo de la versión "1.0" y escribe el nombre "1.0.1"
    Y que otra persona pone a la versión "1.0" la descripción "Acceso"
    Cuando guarda la versión
    Entonces el diálogo de la versión dice que alguien la cambió, con el nombre "1.0.1" y la descripción "Acceso"
    Cuando guarda la versión
    Entonces ve las versiones "1.0.1, 1.1" en ese orden

  Escenario: Publicar pregunta a dónde va lo abierto
    Dado que abre la pestaña «Versiones» del proyecto "PC"
    Cuando pulsa «Publicar» en la versión "1.0"
    Entonces la confirmación de publicar "1.0" ofrece llevar lo abierto a "1.1"
    Cuando elige llevar lo abierto a "1.1" y confirma la publicación
    Entonces la versión "1.0" aparece publicada
    Y se envió una sola publicación que lleva lo abierto a "1.1"

  Escenario: Cancelar no publica
    Dado que abre la pestaña «Versiones» del proyecto "PC"
    Y que pulsa «Publicar» en la versión "1.0"
    Cuando cancela la publicación
    Entonces no se envía ninguna publicación

  Escenario: Si alguien la publicó antes, se avisa y se vuelve a leer
    Dado que abre la pestaña «Versiones» del proyecto "PC"
    Y que pulsa «Publicar» en la versión "1.0"
    Y que otra persona publica la versión "1.0"
    Cuando confirma la publicación
    Entonces ve el aviso de que la versión ya está publicada
    Y la versión "1.0" aparece publicada

  Escenario: Una versión publicada no se edita ni se publica
    Dado que el proyecto "PC" tiene la versión publicada "0.9"
    Y que abre la pestaña «Versiones» del proyecto "PC"
    Cuando pulsa «Publicar» en la versión "0.9"
    Entonces no hay ninguna confirmación de publicar

  Escenario: Quien solo lee ve las versiones sin poder gestionarlas
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre la pestaña «Versiones» del proyecto "PC"
    Entonces ve las versiones "1.0, 1.1" en ese orden
    Y no puede gestionar las versiones

  Escenario: Elegir la versión de una tarea en su panel
    Dado que el proyecto "PC" tiene una tarea "Publicar la aplicación"
    Y que abre la edición de la tarea "Publicar la aplicación" del proyecto "PC"
    Cuando elige la versión "1.1" y guarda la tarea
    Entonces la tarea "Publicar la aplicación" está en la versión "1.1"

  Escenario: El panel solo ofrece versiones sin publicar
    Dado que el proyecto "PC" tiene la versión publicada "0.9"
    Y que el proyecto "PC" tiene una tarea "Publicar la aplicación"
    Cuando abre la edición de la tarea "Publicar la aplicación" del proyecto "PC"
    Entonces el panel ofrece las versiones "1.0, 1.1"
