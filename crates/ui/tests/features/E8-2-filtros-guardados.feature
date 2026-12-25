# language: es
@E8-2
Característica: Filtros guardados
  Como miembro del proyecto
  quiero guardar mis consultas con sus columnas y compartirlas.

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
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título           | columna   | padre |
      | PC-1  | tarea | Pantalla de pago | Por hacer |       |
      | PC-2  | error | Cobro duplicado  | Por hacer |       |

  Escenario: Guardar un filtro propio
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando escribe la consulta "tipo = error"
    Y pulsa «Buscar»
    Y guarda un filtro llamado "Errores"
    Entonces «Mis filtros» son "Errores"
    Y el servidor tiene el filtro "Errores" de "pedro.r" con la consulta "tipo = error", privado
    Y el filtro elegido es "Errores"

  Escenario: Los compartidos del equipo se eligen y se ejecutan
    Dado que "lucia.m" guardó el filtro compartido "Del equipo" con la consulta "tipo = tarea" y las columnas "key, title"
    Y que el servidor responde a la consulta "tipo = tarea" con "PC-1" y la escribe "tipo = tarea"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Entonces los compartidos con el equipo son "Del equipo"
    Cuando elige el filtro "Del equipo"
    Entonces el campo de la consulta dice "tipo = tarea"
    Y las columnas de la lista son "key, title"
    Y la lista muestra las tareas "PC-1"

  Escenario: Quien solo lee guarda filtros privados
    Dado que "sofia.g" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando abre el diálogo de un filtro nuevo
    Y marca compartir
    Y llama al filtro "Míos" y lo guarda
    Entonces el servidor tiene el filtro "Míos" de "sofia.g" con la consulta "", privado

  Escenario: Su dueño guarda los cambios
    Dado que "pedro.r" guardó el filtro "Errores" con la consulta "tipo = error" y las columnas "key, title"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que elige el filtro "Errores"
    Cuando escribe la consulta "tipo = tarea"
    Entonces el filtro elegido tiene cambios sin guardar
    Cuando guarda los cambios del filtro
    Entonces el servidor tiene el filtro "Errores" de "pedro.r" con la consulta "tipo = tarea", privado
    Y el filtro elegido no tiene cambios sin guardar

  Escenario: Si otra persona lo cambió, se vuelven a leer y lo escrito se conserva
    Dado que "pedro.r" guardó el filtro "Errores" con la consulta "tipo = error" y las columnas "key, title"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que elige el filtro "Errores"
    Y que el filtro "Errores" cambió en el servidor
    Cuando escribe la consulta "tipo = tarea"
    Y guarda los cambios del filtro
    Entonces la lista avisa de que alguien cambió el filtro
    Y el campo de la consulta dice "tipo = tarea"
    Cuando guarda los cambios del filtro
    Entonces el servidor tiene el filtro "Errores" de "pedro.r" con la consulta "tipo = tarea", privado

  Escenario: El filtro de otra persona solo se guarda como nuevo
    Dado que "lucia.m" guardó el filtro compartido "Del equipo" con la consulta "tipo = tarea" y las columnas "key, title"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que elige el filtro "Del equipo"
    Cuando escribe la consulta "tipo = error"
    Y intenta guardar los cambios, renombrar y borrar el filtro
    Entonces el servidor tiene el filtro "Del equipo" de "lucia.m" con la consulta "tipo = tarea", compartido
    Y no hay ningún diálogo de filtro abierto
    Cuando guarda un filtro llamado "Mi copia"
    Entonces el servidor tiene el filtro "Mi copia" de "pedro.r" con la consulta "tipo = error", privado

  Escenario: El admin borra un filtro compartido de otra persona, confirmando
    Dado que "pedro.r" guardó el filtro compartido "Del equipo" con la consulta "tipo = tarea" y las columnas "key, title"
    Y que "lucia.m" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que elige el filtro "Del equipo"
    Cuando pide borrar el filtro
    Entonces se pide confirmar el borrado de "Del equipo"
    Cuando cancela el borrado
    Entonces los compartidos con el equipo son "Del equipo"
    Cuando pide borrar el filtro
    Y confirma el borrado
    Entonces los compartidos con el equipo son ""

  Escenario: Su dueño renombra y comparte
    Dado que "pedro.r" guardó el filtro "Errores" con la consulta "tipo = error" y las columnas "key, title"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que elige el filtro "Errores"
    Cuando abre el diálogo para cambiar el filtro
    Y marca compartir
    Y llama al filtro "Fallos" y lo guarda
    Entonces el servidor tiene el filtro "Fallos" de "pedro.r" con la consulta "tipo = error", compartido
    Y «Mis filtros» son "Fallos"

  Escenario: Un filtro que ya no existe sale de la lista
    Dado que "pedro.r" guardó el filtro "Errores" con la consulta "tipo = error" y las columnas "key, title"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que elige el filtro "Errores"
    Y que el filtro "Errores" se borró en el servidor
    Cuando escribe la consulta "tipo = tarea"
    Y guarda los cambios del filtro
    Entonces la lista avisa de que el filtro ya no existe
    Y «Mis filtros» son ""

  Esquema del escenario: Si el filtro desaparece con su diálogo abierto, el diálogo se cierra
    Dado que "pedro.r" guardó el filtro "Errores" con la consulta "tipo = error" y las columnas "key, title"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que elige el filtro "Errores"
    Cuando <abre>
    Y el filtro "Errores" se borra en el servidor
    Y se vuelven a leer los filtros
    Entonces no hay ningún diálogo de filtro abierto
    Y la lista avisa de que el filtro ya no existe
    Cuando guarda un filtro llamado "Otro"
    Entonces «Mis filtros» son "Otro"

    Ejemplos:
      | abre                                   |
      | pide borrar el filtro                  |
      | abre el diálogo para cambiar el filtro |

  Escenario: Un nombre que el sistema rechaza se dice en el diálogo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando guarda un filtro llamado "  "
    Entonces el diálogo del filtro dice que falta el nombre

  Escenario: Si los filtros no cargan, se puede reintentar
    Dado que "pedro.r" guardó el filtro "Errores" con la consulta "tipo = error" y las columnas "key, title"
    Y que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde a la siguiente lectura de los filtros
    Cuando abre la pestaña «Lista» del proyecto "PC"
    Entonces no se pudieron cargar los filtros
    Cuando pulsa «Reintentar» en los filtros
    Entonces «Mis filtros» son "Errores"
