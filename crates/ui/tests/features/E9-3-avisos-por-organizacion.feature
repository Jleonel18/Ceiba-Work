# language: es
@E9-3
Característica: Los avisos sin leer de las demás organizaciones
  Como usuario que pertenece a varias organizaciones
  quiero ver en mi menú cuántos avisos sin leer tengo en cada una, y un punto en mi avatar si los hay en otra
  para enterarme sin cambiar de organización.

  La campana sigue mostrando solo los de la abierta (D110).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y la organización "Taller Sur" con el código del equipo "K7QM-2XRD-9TFA"
    Y que "pedro" pertenece a "Taller Norte"
    Y que "pedro" pertenece a "Taller Sur"
    Y que en "Taller Norte" existen estos proyectos:
      | clave | nombre     | papel de pedro |
      | APP   | Aplicación | Miembro        |
    Y que el proyecto "APP" tiene estas tareas:
      | clave | tipo  | título                 | estado    | padre |
      | APP-1 | tarea | Publicar la aplicación | Por hacer |       |
    Y que la organización eligió el uso "team" con los plugins "notifications"
    Y que los avisos son de "Taller Norte"
    Y que "pedro" ya inició sesión en el navegador

  Escenario: El menú dice cuántos hay en cada una y el avatar lleva un punto
    Dado que "luis" mencionó a la persona en "APP-1"
    Y que la persona tiene 3 avisos sin leer en "Taller Sur"
    Cuando abre Mis proyectos
    Entonces el menú muestra 1 aviso sin leer en "Taller Norte"
    Y el menú muestra 3 avisos sin leer en "Taller Sur"
    Y el avatar lleva un punto

  Escenario: Los de la organización abierta no encienden el punto
    Dado que "luis" mencionó a la persona en "APP-1"
    Y que la persona tiene 0 avisos sin leer en "Taller Sur"
    Cuando abre Mis proyectos
    Entonces el menú muestra 1 aviso sin leer en "Taller Norte"
    Y el avatar no lleva un punto
    Cuando marca todos los avisos como leídos
    Entonces el menú muestra 0 avisos sin leer en "Taller Norte"

  Escenario: Funciona aunque la organización abierta no tenga campana
    Dado que la organización eligió el uso "team" con los plugins "github"
    Y que la persona tiene 2 avisos sin leer en "Taller Sur"
    Cuando abre Mis proyectos
    Entonces no hay campana
    Y el avatar lleva un punto
    Y el menú muestra 0 avisos sin leer en "Taller Norte"

  Escenario: Los nuevos llegan solos
    Dado que la persona tiene 0 avisos sin leer en "Taller Sur"
    Cuando abre Mis proyectos
    Y la persona pasa a tener 1 aviso sin leer en "Taller Sur"
    Y pasa un momento
    Entonces el avatar lleva un punto
    Cuando la persona pasa a tener 2 avisos sin leer en "Taller Sur"
    Y pasa un momento
    Entonces el menú muestra 2 avisos sin leer en "Taller Sur"

  Escenario: Abrir el menú lo pone al día
    Dado que la persona tiene 1 aviso sin leer en "Taller Sur"
    Cuando abre Mis proyectos
    Y la persona pasa a tener 4 avisos sin leer en "Taller Sur"
    Y abre el menú de la persona
    Entonces el menú muestra 4 avisos sin leer en "Taller Sur"

  Escenario: Al cambiar de organización el punto habla de las demás
    Dado que "luis" mencionó a la persona en "APP-1"
    Y que la persona tiene 3 avisos sin leer en "Taller Sur"
    Cuando abre Mis proyectos
    Y marca todos los avisos como leídos
    Y la persona pasa a tener 0 avisos sin leer en "Taller Norte"
    Y elige la organización "Taller Sur"
    Entonces el avatar no lleva un punto

  Escenario: Al cambiar, lo que ya leyó en la anterior no vuelve a contar mientras se pregunta
    Dado que "luis" mencionó a la persona en "APP-1"
    Y que la persona tiene 1 aviso sin leer en "Taller Norte"
    Y que la persona tiene 0 avisos sin leer en "Taller Sur"
    Cuando abre Mis proyectos
    Y marca todos los avisos como leídos
    Y el servidor no puede decir los avisos de cada organización
    Y elige la organización "Taller Sur"
    Entonces el avatar no lleva un punto

  Escenario: Si no se pudo preguntar, queda lo que se veía y se vuelve a intentar
    Dado que la persona tiene 1 aviso sin leer en "Taller Sur"
    Cuando abre Mis proyectos
    Y la persona pasa a tener 5 avisos sin leer en "Taller Sur"
    Y el servidor no puede decir los avisos de cada organización
    Y pasa un momento
    Entonces el menú muestra 1 aviso sin leer en "Taller Sur"
    Cuando pasa un momento
    Entonces el menú muestra 5 avisos sin leer en "Taller Sur"

  Escenario: Con una sola organización no se pregunta
    Cuando en el servidor expulsan a "pedro" de "Taller Sur"
    Y abre Mis proyectos
    Y abre el menú de la persona
    Y pasa un momento
    Entonces los avisos de cada organización se pidieron 0 veces

  Escenario: Al volver a tener otra organización se pregunta por ella
    Dado que la persona tiene 2 avisos sin leer en "Taller Sur"
    Cuando en el servidor expulsan a "pedro" de "Taller Sur"
    Y abre Mis proyectos
    Entonces el avatar no lleva un punto
    Cuando en el servidor readmiten a "pedro" en "Taller Sur"
    Y abre el menú de la persona
    Entonces el avatar lleva un punto

  Escenario: Los de una organización que lo expulsó dejan de contar
    Dado que la persona tiene 2 avisos sin leer en "Taller Sur"
    Cuando abre Mis proyectos
    Y en el servidor expulsan a "pedro" de "Taller Sur"
    Y abre el menú de la persona
    Entonces el avatar no lleva un punto

  Escenario: Si ninguna usa el plugin, no se vuelve a preguntar sola
    Cuando abre Mis proyectos
    Y pasa un momento
    Entonces los avisos de cada organización se pidieron 1 vez
    Y el avatar no lleva un punto

  Escenario: Si la sesión venció, se vuelve al inicio de sesión
    Dado que la persona tiene 1 aviso sin leer en "Taller Sur"
    Cuando abre Mis proyectos
    Y el servidor cierra la sesión al preguntar los avisos de cada organización
    Y pasa un momento
    Entonces ve la pantalla de inicio de sesión

  Escenario: En el escritorio no se pregunta
    Dado un escritorio en modo local abierto como "ana"
    Cuando abre Mis proyectos
    Entonces los avisos de cada organización se pidieron 0 veces
