# language: es
@E3-1 @E3-2 @E13-3
Característica: Gestionar los miembros del proyecto desde la interfaz web
  Como admin del proyecto
  quiero añadir y quitar miembros del proyecto y dar a cada uno su papel
  (admin, miembro o solo lectura).

  Se hace en la página del proyecto, en la pestaña «Miembros»
  (docs/mockups/proyecto-miembros.html, D36); al abrir el proyecto se ve
  su tablero (D39). La API da identificadores de
  cuenta; la interfaz los nombra con los miembros de la organización.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario   | papel   |
      | lucia.m   | owner   |
      | andres.v  | admin   |
      | pedro.r   | miembro |
      | sofia.g   | miembro |
      | valeria.p | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario  | papel en el proyecto |
      | lucia.m  | admin                |
      | pedro.r  | miembro              |
      | sofia.g  | solo lectura         |

  # Ver

  Escenario: Cualquier miembro del proyecto ve quién está en él y con qué papel
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Entonces ve estos miembros del proyecto:
      | usuario | papel        |
      | lucia.m | admin        |
      | pedro.r | miembro      |
      | sofia.g | solo lectura |
    Y no puede cambiar papeles ni quitar a nadie
    Y no ve el botón «Añadir miembro»

  # Añadir

  Escenario: El admin añade a alguien de la organización con el papel elegido
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y pulsa «Añadir miembro»
    Entonces puede elegir entre "andres.v" y "valeria.p"
    Y el papel elegido es «Miembro»
    Cuando elige a "valeria.p" con el papel «Solo lectura»
    Y pulsa «Añadir»
    Entonces el modal se cierra
    Y ve a "valeria.p" en el proyecto con el papel «Solo lectura»

  Escenario: Si ya están todos, el modal lo dice
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que "andres.v" y "valeria.p" ya están en el proyecto "PC"
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y pulsa «Añadir miembro»
    Entonces ve dentro del modal el aviso de que ya están todos

  # Quitar y salir

  Escenario: El admin quita a alguien tras confirmarlo
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y pulsa «Quitar» en la fila de "pedro.r"
    Entonces ve el modal para quitar a "pedro.r" del proyecto
    Cuando confirma quitarlo
    Entonces ve el aviso de que quitó a "pedro.r" del proyecto
    Y "pedro.r" no aparece en el proyecto

  Escenario: El último admin no puede salir del proyecto
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y pulsa «Salir» en la fila de "lucia.m"
    Y confirma quitarlo
    Entonces ve el aviso de que el proyecto necesita al menos un admin
    Y "lucia.m" sigue en el proyecto

  Escenario: Un admin que sale del proyecto vuelve a Mis proyectos
    Dado que "andres.v" está en el proyecto "PC" con el papel «Admin del proyecto»
    Y que "andres.v" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y pulsa «Salir» en la fila de "andres.v"
    Y confirma quitarlo
    Entonces ve Mis proyectos de "Taller Norte"
    Y no ve el proyecto "PC" en su lista

  # Papel (E3-2)

  Escenario: El admin cambia el papel en la propia fila
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y cambia el papel de "pedro.r" a «Solo lectura»
    Entonces ve a "pedro.r" en el proyecto con el papel «Solo lectura»
    Y "pedro.r" tiene el papel «Solo lectura» en el servidor

  Escenario: Si el cambio de papel se rechaza, la fila vuelve al papel anterior
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y cambia el papel de "lucia.m" a «Miembro»
    Entonces ve el aviso de que el proyecto necesita al menos un admin
    Y ve a "lucia.m" en el proyecto con el papel «Admin del proyecto»

  Escenario: Si el cambio de papel se aplicó pero su respuesta se perdió, la fila muestra el del servidor
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que la respuesta a cambiar el papel se pierde
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y cambia el papel de "pedro.r" a «Solo lectura»
    Entonces ve el aviso de que algo salió mal en el proyecto
    Y ve a "pedro.r" en el proyecto con el papel «Solo lectura»

  Escenario: Si su propio cambio de papel se aplicó pero la respuesta se perdió, la página refleja su papel nuevo
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que "pedro.r" está en el proyecto "PC" con el papel «Admin del proyecto»
    Y que la respuesta a cambiar el papel se pierde
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y cambia el papel de "lucia.m" a «Solo lectura»
    Entonces ve el aviso de que algo salió mal en el proyecto
    Y ve a "lucia.m" en el proyecto con el papel «Solo lectura»
    Y ya no gestiona los miembros del proyecto

  Escenario: Si tampoco se pudo volver a pedir el proyecto, se abre de nuevo
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que "pedro.r" está en el proyecto "PC" con el papel «Admin del proyecto»
    Y que la respuesta a cambiar el papel se pierde
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Y la próxima vez que pida el proyecto el servidor falla
    Y cambia el papel de "lucia.m" a «Solo lectura»
    Entonces ve a "lucia.m" en el proyecto con el papel «Solo lectura»
    Y ya no gestiona los miembros del proyecto

  Escenario: Si otra persona cambió el papel mientras tanto, la lista se vuelve a cargar
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa la pestaña «Miembros»
    Dado que "pedro.r" está en el proyecto "PC" con el papel «Solo lectura»
    Y que el servidor responde a cambiar el papel con el error "changed_meanwhile"
    Cuando cambia el papel de "pedro.r" a «Admin del proyecto»
    Entonces ve el aviso de que alguien lo cambió mientras tanto
    Y ve a "pedro.r" en el proyecto con el papel «Solo lectura»
