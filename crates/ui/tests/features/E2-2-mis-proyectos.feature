# language: es
@E2-2 @E13-3
Característica: Ver mis proyectos en la interfaz web
  Como usuario
  quiero ver mis proyectos y cambiar de uno a otro.

  La pantalla sigue el mockup aprobado docs/mockups/mis-proyectos.html
  (D32): una tabla con la clave, el nombre y tu papel en cada proyecto de la
  organización, ordenada por clave, con filtros por papel. Siempre ofrece
  crear un proyecto (E2-1) y unirse a uno con su código (E3-5, D33); sin
  proyectos, es lo único que muestra.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "lucia.m" pertenece a "Taller Norte"
    Y que en "Taller Norte" existen estos proyectos:
      | clave | nombre            | papel de lucia.m |
      | MOV   | App móvil         | miembro          |
      | CEI   | Ceiba Web         | admin            |
      | DOC   | Documentación     | solo lectura     |
      | INF   | Infraestructura   | admin            |
      | API   | Pasarela de pagos | miembro          |
      | RRH   | Recursos humanos  |                  |

  # La lista

  Escenario: Ve solo los proyectos en los que participa, ordenados por clave
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Entonces ve estos proyectos:
      | clave | nombre            | tu papel           |
      | API   | Pasarela de pagos | Miembro            |
      | CEI   | Ceiba Web         | Admin del proyecto |
      | DOC   | Documentación     | Solo lectura       |
      | INF   | Infraestructura   | Admin del proyecto |
      | MOV   | App móvil         | Miembro            |

  Escenario: Los filtros cuentan los proyectos de cada papel
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Entonces ve estos filtros por papel:
      | filtro             | proyectos |
      | Todos              | 5         |
      | Admin del proyecto | 2         |
      | Miembro            | 2         |
      | Solo lectura       | 1         |
    Y el filtro «Todos» está elegido

  Esquema del escenario: Filtrar por papel
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y elige el filtro «<filtro>»
    Entonces ve solo los proyectos <claves>

    Ejemplos:
      | filtro             | claves        |
      | Admin del proyecto | "CEI", "INF"  |
      | Miembro            | "API", "MOV"  |
      | Solo lectura       | "DOC"         |
      | Todos              | "API", "CEI", "DOC", "INF", "MOV" |

  Escenario: Abrir un proyecto de la lista
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y pulsa «Abrir» en el proyecto "CEI"
    Entonces ve el proyecto "CEI" · "Ceiba Web"

  Escenario: Cambiar de un proyecto a otro
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto el proyecto "CEI"
    Cuando vuelve a Mis proyectos
    Y pulsa «Abrir» en el proyecto "MOV"
    Entonces ve el proyecto "MOV" · "App móvil"

  # Último abierto (provisional: se guarda en el navegador, D32)

  Escenario: Mis proyectos recuerda el último proyecto abierto
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto el proyecto "CEI"
    Cuando vuelve a Mis proyectos
    Entonces ve como último abierto el proyecto "CEI" · "Ceiba Web"
    Cuando pulsa «Volver a él»
    Entonces ve el proyecto "CEI" · "Ceiba Web"

  Escenario: Sin un proyecto abierto antes, no se muestra el último abierto
    Dado que "lucia.m" ya inició sesión en un navegador donde no abrió ningún proyecto
    Cuando abre Mis proyectos
    Entonces no ve el último abierto

  Escenario: Un último abierto del que ya no es miembro no se muestra
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto el proyecto "MOV"
    Y que un admin quitó a "lucia.m" del proyecto "MOV"
    Cuando vuelve a Mis proyectos
    Entonces no ve el último abierto

  Escenario: Con proyectos, también se puede crear otro o unirse con un código
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Entonces ve el botón «Crear proyecto» (E2-1)
    Y ve el botón «Unirme con un código» (E3-5)

  # Estado vacío

  Escenario: Sin proyectos, ofrece crear uno o unirse con un código
    Dado que "pedro" pertenece a "Taller Norte"
    Y que "pedro" no participa en ningún proyecto
    Y que "pedro" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Entonces ve que todavía no participa en ningún proyecto
    Y ve el botón «Crear proyecto» (E2-1)
    Y ve el botón «Unirme con un código» (E3-5)
    Y no ve la tabla ni los filtros por papel

  # Errores

  Escenario: Si no se pueden cargar los proyectos, lo dice y deja reintentar
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar los proyectos
    Cuando abre Mis proyectos
    Entonces ve el aviso de que no se pudieron cargar los proyectos
    Cuando pulsa «Reintentar»
    Entonces ve 5 proyectos
