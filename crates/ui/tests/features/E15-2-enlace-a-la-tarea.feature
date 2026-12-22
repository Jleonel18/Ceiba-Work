# language: es
@E15-2
Característica: Abrir la tarea desde el enlace de un correo
  Como miembro
  quiero que el enlace de un correo abra su tarea
  para no tener que buscarla.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | luis    | owner   |
      | marta   | miembro |
    Y que en "Taller Norte" existe el proyecto "APP" · "Aplicación móvil" con estos miembros:
      | usuario | papel en el proyecto |
      | luis    | admin                |
      | marta   | miembro              |
    Y que el proyecto "APP" tiene estas tareas:
      | clave | tipo  | título                 | estado    | padre |
      | APP-1 | tarea | Publicar la aplicación | Por hacer |       |

  Escenario: Con la sesión iniciada abre la tarea en su tablero
    Dado que "marta" ya inició sesión en el navegador
    Cuando abre el enlace de la tarea "APP-1"
    Entonces ve abierta la tarea "APP-1" en su tablero
    Y la dirección es la del proyecto "APP"

  Escenario: Sin sesión, la abre después de entrar
    Dado que nadie ha iniciado sesión en el navegador
    Cuando abre el enlace de la tarea "APP-1"
    Y "marta" entra con su contraseña
    Entonces ve abierta la tarea "APP-1" en su tablero

  Escenario: Si la tarea ya no está, queda el tablero del proyecto
    Dado que "marta" ya inició sesión en el navegador
    Cuando abre el enlace de una tarea eliminada del proyecto "APP"
    Entonces ve el tablero del proyecto "APP" sin ninguna tarea abierta
