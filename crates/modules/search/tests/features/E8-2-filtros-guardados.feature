# language: es
@E8-2
Característica: Filtros guardados
  Como miembro del proyecto
  quiero guardar búsquedas con su nombre y sus columnas para volver a ellas.

  Un filtro es privado salvo que su dueño lo comparta: solo su dueño lo ve y
  para los demás no existe, ni siquiera para un administrador. Guardar uno
  privado y listar piden `ViewProject`; guardar o dejar compartido uno pide
  `WriteIssues`. Solo su dueño lo edita; lo borra su dueño y, si está
  compartido, también quien puede configurar el proyecto. La búsqueda se
  guarda como el árbol y se escribe en el idioma que se pida.

  Antecedentes:
    Dado que hoy es "2026-12-24T10:00:00Z"
    Y que "marta" y "luis" son miembros del proyecto "PC" y "sara" es solo lectura
    Y que "ana" es administradora del proyecto
    Y que el proyecto tiene estos sprints
      | sprint   | activo |
      | Sprint 1 | sí     |

  Escenario: Un filtro guardado es privado si no se comparte
    Cuando "marta" guarda el filtro "Mis errores" con la búsqueda «tipo = error»
    Entonces se guarda el filtro "Mis errores" con la revisión 1
    Y el filtro tiene las columnas por defecto
    Y "marta" ve los filtros "Mis errores"
    Y "luis" no ve ningún filtro
    Y "ana" no ve ningún filtro

  Escenario: Un filtro compartido lo ve quien ve el proyecto
    Cuando "marta" guarda el filtro compartido "Errores" con la búsqueda «tipo = error»
    Entonces "sara" ve los filtros "Errores"

  Escenario: Quien solo lee guarda filtros privados
    Cuando "sara" guarda el filtro "Lo mío" con la búsqueda «asignado = yo()»
    Entonces se guarda el filtro "Lo mío" con la revisión 1

  Escenario: Quien solo lee no guarda filtros compartidos
    Cuando "sara" guarda el filtro compartido "Lo mío" con la búsqueda «tipo = error»
    Entonces no está permitido
    Y "sara" no ve ningún filtro

  Escenario: Quien solo lee no comparte el suyo al editarlo
    Dado que "sara" guardó el filtro "Lo mío" con la búsqueda «tipo = error»
    Cuando "sara" comparte su filtro "Lo mío"
    Entonces no está permitido

  Escenario: Quien pasa a solo lectura no deja compartido el suyo
    Dado que "marta" guardó el filtro compartido "Errores" con la búsqueda «tipo = error»
    Y que "marta" pasó a ser solo lectura
    Cuando "marta" cambia el nombre de "Errores" a "Fallos" desde la revisión 1
    Entonces no está permitido
    Cuando "marta" deja de compartir su filtro "Errores"
    Entonces se guarda el filtro "Errores" con la revisión 2
    Y "luis" no ve ningún filtro

  Escenario: Quien no es miembro del proyecto no encuentra nada
    Dado que "marta" guardó el filtro compartido "Errores" con la búsqueda «tipo = error»
    Cuando "eva" lista los filtros
    Entonces no existe el proyecto
    Cuando "eva" guarda el filtro "Míos" con la búsqueda «tipo = error»
    Entonces no existe el proyecto

  Escenario: El dueño edita su filtro
    Dado que "marta" guardó el filtro "Errores" con la búsqueda «tipo = error»
    Cuando "marta" cambia el nombre de "Errores" a "Fallos" desde la revisión 1
    Entonces se guarda el filtro "Fallos" con la revisión 2
    Y se emitieron los eventos "FilterSaved, FilterEdited"

  Escenario: Editar desde una revisión antigua
    Dado que "marta" guardó el filtro "Errores" con la búsqueda «tipo = error»
    Y que "marta" cambió el nombre de "Errores" a "Fallos" desde la revisión 1
    Cuando "marta" cambia el nombre de "Fallos" a "Otro" desde la revisión 1
    Entonces alguien lo cambió entretanto

  Escenario: Guardar lo que ya tiene no cambia nada
    Dado que "marta" guardó el filtro "Errores" con la búsqueda «tipo = error»
    Cuando "marta" guarda otra vez lo mismo en "Errores" con la búsqueda «type = bug»
    Entonces se guarda el filtro "Errores" con la revisión 1
    Y se emitieron los eventos "FilterSaved"

  Escenario: Otra persona no edita un filtro compartido, ni un administrador
    Dado que "marta" guardó el filtro compartido "Errores" con la búsqueda «tipo = error»
    Cuando "luis" cambia el nombre de "Errores" a "Mío" desde la revisión 1
    Entonces no está permitido
    Cuando "ana" cambia el nombre de "Errores" a "Mío" desde la revisión 1
    Entonces no está permitido

  Escenario: Un filtro privado de otra persona no existe, se haga lo que se haga
    Dado que "marta" guardó el filtro "Errores" con la búsqueda «tipo = error»
    Cuando "ana" cambia el nombre de "Errores" a "Mío" desde la revisión 1
    Entonces no existe el filtro
    Cuando "ana" borra el filtro "Errores"
    Entonces no existe el filtro
    Cuando "luis" borra el filtro "Errores"
    Entonces no existe el filtro

  Escenario: El dueño borra su filtro
    Dado que "sara" guardó el filtro "Lo mío" con la búsqueda «tipo = error»
    Cuando "sara" borra el filtro "Lo mío"
    Entonces "sara" no ve ningún filtro
    Y se emitieron los eventos "FilterSaved, FilterDeleted"

  Escenario: Un administrador borra un filtro compartido de otra persona
    Dado que "marta" guardó el filtro compartido "Errores" con la búsqueda «tipo = error»
    Cuando "ana" borra el filtro "Errores"
    Entonces "marta" no ve ningún filtro

  Escenario: Otra persona no borra un filtro compartido
    Dado que "marta" guardó el filtro compartido "Errores" con la búsqueda «tipo = error»
    Cuando "luis" borra el filtro "Errores"
    Entonces no está permitido
    Y "marta" ve los filtros "Errores"

  Escenario: Quien sale del proyecto conserva lo que compartió a los demás
    Dado que "luis" guardó el filtro compartido "De Luis" con la búsqueda «tipo = error»
    Y que "luis" dejó el proyecto
    Entonces "marta" ve los filtros "De Luis"
    Cuando "luis" lista los filtros
    Entonces no existe el proyecto
    Cuando "ana" borra el filtro "De Luis"
    Entonces "marta" no ve ningún filtro

  Escenario: Una persona no tiene más de 100 filtros en un proyecto
    Dado que "marta" guardó 100 filtros
    Cuando "marta" guarda el filtro "Uno más" con la búsqueda «tipo = error»
    Entonces ya tiene demasiados filtros
    Cuando "luis" guarda el filtro "Uno" con la búsqueda «tipo = error»
    Entonces se guarda el filtro "Uno" con la revisión 1

  Escenario: Se listan por nombre sin distinguir mayúsculas ni acentos
    Dado que "marta" guardó el filtro "cielo" con la búsqueda «tipo = error»
    Y que "marta" guardó el filtro "Árbol" con la búsqueda «tipo = error»
    Y que "marta" guardó el filtro "Bosque" con la búsqueda «tipo = error»
    Entonces "marta" ve los filtros "Árbol, Bosque, cielo"

  Escenario: El nombre se guarda sin espacios a los lados
    Cuando "marta" guarda el filtro "   Errores   " con la búsqueda «tipo = error»
    Entonces se guarda el filtro "Errores" con la revisión 1

  Esquema del escenario: Un nombre que no vale
    Cuando "marta" guarda un filtro cuyo nombre es <nombre>
    Entonces el filtro se rechaza porque <motivo>

    Ejemplos:
      | nombre                    | motivo                      |
      | vacío                     | falta el nombre             |
      | solo espacios             | falta el nombre             |
      | de 65 caracteres          | el nombre es demasiado largo |
      | con un salto de línea     | el nombre tiene un carácter no válido |
      | con el carácter nulo      | el nombre tiene un carácter no válido |

  Escenario: Un nombre de 64 caracteres vale
    Cuando "marta" guarda un filtro cuyo nombre es de 64 caracteres
    Entonces se guarda el filtro con la revisión 1

  Escenario: Las columnas se guardan en el orden elegido, también sin clave ni título
    Cuando "marta" guarda el filtro "Fechas" con las columnas "due, start, status"
    Entonces se guarda el filtro "Fechas" con la revisión 1
    Y el filtro tiene las columnas "due, start, status"

  Escenario: Se admiten las dieciséis columnas
    Cuando "marta" guarda el filtro "Todo" con las columnas "type, key, title, status, assignee, reporter, priority, points, labels, sprint, version, parent, start, due, created, updated"
    Entonces se guarda el filtro "Todo" con la revisión 1

  Esquema del escenario: Unas columnas que no valen
    Cuando "marta" guarda el filtro "Mal" con las columnas "<columnas>"
    Entonces el filtro se rechaza porque las columnas no valen

    Ejemplos:
      | columnas        |
      |                 |
      | key, key        |
      | key, nada       |

  Escenario: Editar sin decir columnas conserva las que tiene
    Dado que "marta" guardó el filtro "Fechas" con las columnas "due, start"
    Cuando "marta" cambia el nombre de "Fechas" a "Plazos" desde la revisión 1
    Entonces el filtro tiene las columnas "due, start"

  Escenario: Una búsqueda mal escrita no se guarda
    Cuando "marta" guarda el filtro "Mal" con la búsqueda «tipo = »
    Entonces la búsqueda no se entiende en la posición 7
    Y "marta" no ve ningún filtro

  Escenario: Lo escrito en español se lee en inglés
    Cuando "marta" guarda el filtro "Urgentes" con la búsqueda «tipo = error y prioridad = alta»
    Entonces el filtro "Urgentes" se lee en inglés como «type = bug AND priority = high»
    Y el filtro "Urgentes" se lee en español como «tipo = error Y prioridad = alta»

  Escenario: Renombrar un sprint no rompe el filtro que lo nombra
    Dado que "marta" guardó el filtro "Del sprint" con la búsqueda «sprint = "Sprint 1"»
    Y que el sprint "Sprint 1" pasó a llamarse "Sprint uno"
    Entonces "marta" ve los filtros "Del sprint"
    Cuando "marta" ejecuta el filtro "Del sprint"
    Entonces el proyecto no tiene el valor "Sprint 1"

  Escenario: Los eventos no dicen el nombre ni la búsqueda
    Dado que "marta" guardó el filtro "Secreto" con la búsqueda «titulo ~ reservado»
    Y que "marta" cambió el nombre de "Secreto" a "Confidencial" desde la revisión 1
    Cuando "marta" borra el filtro "Confidencial"
    Entonces ningún evento dice "Secreto", "Confidencial" ni "reservado"
