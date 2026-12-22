# language: es
@E13-1
Característica: La interfaz en modo local
  Como usuario sin servidor
  quiero trabajar en el escritorio sin cuenta ni contraseña
  para usar Ceiba Work solo en mi equipo.

  Lo que se oculta depende solo del modo que dice el servidor (D63).
  Conectada a un servidor, la interfaz hace todo lo del modo web.

  Escenario: En modo local sin abrir, cualquier dirección lleva al primer arranque
    Dado un escritorio en modo local sin abrir
    Cuando abre Mis proyectos
    Entonces ve la pregunta de cómo usará Ceiba

  Escenario: Abrir el espacio lleva a Mis proyectos sin iniciar sesión
    Dado un escritorio en modo local sin abrir
    Cuando abre Mis proyectos
    Y responde que usará Ceiba solo para sí, sin plugins
    Y escribe la organización "Mi taller" y el usuario "ana" en el primer arranque
    Y pulsa «Empezar»
    Entonces ve Mis proyectos
    Y no se pidió iniciar sesión

  Escenario: Un nombre de usuario no válido se marca en su campo
    Dado un escritorio en modo local sin abrir
    Cuando abre Mis proyectos
    Y responde que usará Ceiba solo para sí, sin plugins
    Y escribe la organización "Mi taller" y el usuario "a" en el primer arranque
    Y pulsa «Empezar»
    Entonces el campo «Nombre de usuario» muestra el error "username_too_short"

  Escenario: Si el espacio ya estaba abierto, se entra igual
    Dado un escritorio en modo local sin abrir
    Y que otra ventana abre el espacio como "ana" mientras tanto
    Cuando abre Mis proyectos
    Y responde que usará Ceiba solo para sí, sin plugins
    Y escribe la organización "Mi taller" y el usuario "ana" en el primer arranque
    Y pulsa «Empezar»
    Entonces ve Mis proyectos

  Escenario: Con el espacio abierto, las pantallas de entrada llevan a Mis proyectos
    Dado un escritorio en modo local abierto como "ana"
    Cuando abre la pantalla de inicio de sesión
    Entonces ve Mis proyectos

  Escenario: En modo local no hay Organización, Mi cuenta ni Cerrar sesión
    Dado un escritorio en modo local abierto como "ana"
    Cuando abre Mis proyectos
    Entonces la interfaz está en modo local
    Cuando abre Mi cuenta
    Entonces ve Mis proyectos
    Cuando abre la pestaña Organización
    Entonces ve Mis proyectos

  Escenario: Cerrar sesión no hace nada en modo local
    Dado un escritorio en modo local abierto como "ana"
    Cuando abre Mis proyectos
    Y elige «Cerrar sesión»
    Entonces ve Mis proyectos
    Y no se pidió cerrar la sesión

  Escenario: En el proyecto no hay pestaña Miembros
    Dado un escritorio en modo local abierto como "ana"
    Y que en "Mi taller" existe el proyecto "WEB" · "Web" con estos miembros:
      | usuario | papel en el proyecto |
      | ana     | admin                |
    Cuando abre los miembros del proyecto "WEB"
    Entonces ve el tablero del proyecto "WEB"

  Escenario: Desde el tablero, la pestaña Miembros lleva al tablero
    Dado un escritorio en modo local abierto como "ana"
    Y que en "Mi taller" existe el proyecto "WEB" · "Web" con estos miembros:
      | usuario | papel en el proyecto |
      | ana     | admin                |
    Cuando abre el proyecto "WEB"
    Y pulsa la pestaña «Miembros»
    Entonces ve el tablero del proyecto "WEB"
    Y no se pidieron los miembros del proyecto

  Escenario: Una sesión desconocida en modo local no lleva al inicio de sesión
    Dado un escritorio en modo local abierto como "ana"
    Y que el servidor responde una vez a los proyectos con el error "invalid_session"
    Cuando abre Mis proyectos
    Entonces ve Mis proyectos

  Escenario: Si no se puede leer la cuenta local, vuelve el primer arranque y reintentar entra
    Dado un escritorio en modo local abierto como "ana"
    Y que el servidor falla una vez al decir cuál es la cuenta
    Cuando abre Mis proyectos
    Entonces ve la pantalla del primer arranque con el aviso de que algo salió mal
    Cuando escribe la organización "Mi taller" y el usuario "ana" en el primer arranque
    Y pulsa «Empezar»
    Entonces ve Mis proyectos

  Escenario: Si el escritorio no dice su modo al arrancar, lo pregunta otra vez
    Dado un escritorio en modo local abierto como "ana"
    Y que el servidor falla una vez al decir si tiene organización
    Cuando abre Mis proyectos
    Entonces ve Mis proyectos
    Y la interfaz está en modo local

  Escenario: Si el escritorio no responde al arrancar, «Entrar» vuelve a preguntar y entra
    Dado un escritorio en modo local abierto como "ana"
    Y que el servidor falla una vez al decir si tiene organización
    Y que el servidor falla una vez al decir cuál es la cuenta
    Cuando abre Mis proyectos
    Y pulsa «Entrar»
    Entonces ve Mis proyectos
    Y la interfaz está en modo local

  Escenario: El panel de una tarea ofrece a la persona local como asignada sin preguntar a la API
    Dado un escritorio en modo local abierto como "ana"
    Y que en "Mi taller" existe el proyecto "WEB" · "Web" con estos miembros:
      | usuario | papel en el proyecto |
      | ana     | admin                |
    Y que el proyecto "WEB" tiene estas tareas:
      | clave  | tipo  | título | estado    | padre |
      | WEB-1  | tarea | Tarea  | Por hacer |       |
    Cuando abre el proyecto "WEB"
    Y abre la tarea "WEB-1"
    Entonces puede asignarla a "ana"
    Y no se pidieron los miembros del proyecto

  Escenario: Conectada a un servidor, la interfaz hace todo lo del modo web
    Dado la organización "Taller Norte"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Entonces la interfaz no está en modo local