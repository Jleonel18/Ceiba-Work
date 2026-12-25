# language: es
@E8-5
Característica: Exportar tareas a CSV
  Como miembro del proyecto
  quiero bajar sus tareas en un archivo CSV para trabajarlas en una hoja de
  cálculo o llevarlas a otra parte.

  Exportar pide `ExportData`, así que también exporta quien solo lee. Salen las
  tareas de una búsqueda, en su orden y con todos sus campos, con los
  encabezados y las palabras del idioma pedido, separados por coma o por punto
  y coma.

  Antecedentes:
    Dado que hoy es "2026-12-24T23:30:00Z"
    Y que la clave del proyecto es "PC"
    Y que "marta" puede exportar
    Y que "sara" solo lee y puede exportar
    Y que "nora" es miembro sin permiso para exportar
    Y que el proyecto tiene estos estados
      | estado    | grupo    |
      | Por hacer | todo     |
      | En curso  | en_curso |
      | Hecho     | hecho    |
    Y que el proyecto tiene estos sprints
      | sprint   | activo |
      | Sprint 1 | sí     |
      | Sprint 2 | no     |
    Y que el proyecto tiene las versiones "1.0"
    Y que el proyecto tiene estas tareas
      | clave | tipo     | título                    | estado    | asignado | creador | prioridad | puntos | etiquetas     | sprint   | versión | padre | inicio     | vencimiento | creada     | actualizada | orden |
      | PC-1  | épica    | Acceso al sistema         | En curso  | marta    | marta   | alta      | -      | seguridad     | -        | 1.0     | -     | -          | -           | 2026-11-01 | 2026-12-01  | m     |
      | PC-2  | historia | Iniciar sesión con correo | En curso  | luis     | marta   | más_alta  | 5      | seguridad, ux | Sprint 1 | 1.0     | PC-1  | 2026-12-01 | 2026-12-20  | 2026-11-02 | 2026-12-24  | c     |
      | PC-3  | subtarea | Validar el correo         | Por hacer | -        | luis    | -         | -      | -             | -        | -       | PC-2  | -          | -           | 2026-12-10 | 2026-12-10  | e     |

  Escenario: El archivo lleva todos los campos, en español
    Cuando "marta" exporta «» en español
    Entonces el archivo se llama "PC.csv"
    Y la cabecera del archivo es «Clave,Tipo,Título,Descripción,Estado,Grupo del estado,Asignado,Creador,Prioridad,Puntos,Etiquetas,Sprint,Versión,Padre,Fecha de inicio,Fecha de vencimiento,Creada,Actualizada»
    Y el archivo lista, en este orden, "PC-1, PC-2, PC-3"
    Y en el archivo, "PC-2" tiene
      | columna              | valor                     |
      | Tipo                 | Historia                  |
      | Título               | Iniciar sesión con correo |
      | Estado               | En curso                  |
      | Grupo del estado     | En curso                  |
      | Asignado             | luis                      |
      | Creador              | marta                     |
      | Prioridad            | Más alta                  |
      | Puntos               | 5                         |
      | Etiquetas            | seguridad, ux             |
      | Sprint               | Sprint 1                  |
      | Versión              | 1.0                       |
      | Padre                | PC-1                      |
      | Fecha de inicio      | 2026-12-01                |
      | Fecha de vencimiento | 2026-12-20                |
      | Creada               | 2026-11-02T12:00:00Z      |
      | Actualizada          | 2026-12-24T12:00:00Z      |

  Escenario: Y en inglés
    Cuando "marta" exporta «» en inglés
    Entonces la cabecera del archivo es «Key,Type,Title,Description,Status,Status group,Assignee,Reporter,Priority,Points,Labels,Sprint,Version,Parent,Start date,Due date,Created,Updated»
    Y en el archivo, "PC-2" tiene
      | columna      | valor       |
      | Type         | Story       |
      | Status group | In progress |
      | Priority     | Highest     |
    Y en el archivo, "PC-3" tiene
      | columna      | valor   |
      | Type         | Subtask |
      | Status group | To do   |
      | Assignee     |         |
      | Priority     |         |
      | Points       |         |

  Escenario: Salen las tareas de la búsqueda, en su orden
    Cuando "marta" exporta «grupo = en_curso ORDENAR POR clave DESC» en español
    Entonces el archivo lista, en este orden, "PC-2, PC-1"

  Escenario: Sin tareas, el archivo es la cabecera
    Cuando "marta" exporta «clave = PC-99» en español
    Entonces el archivo se llama "PC.csv"
    Y el archivo lista, en este orden, ""

  Escenario: El archivo lo abre bien una hoja de cálculo
    Dado que "PC-1" tiene este texto como descripción
      """
      Primera línea, con comas y "comillas"
      Segunda línea
      """
    Cuando "marta" exporta «clave = PC-1» en español
    Entonces el archivo empieza con la marca de UTF-8 y sus filas terminan en CRLF
    Y en el archivo, "PC-1" tiene esta descripción
      """
      Primera línea, con comas y "comillas"
      Segunda línea
      """

  Esquema del escenario: Una celda que la hoja de cálculo ejecutaría sale como texto
    Dado que "PC-1" se llama «<título>»
    Cuando "marta" exporta «clave = PC-1» en español
    Entonces el archivo contiene «<escrito>»

    Ejemplos:
      | título         | escrito          |
      | =SUMA(A1:A9)   | '=SUMA(A1:A9)    |
      | +34 600        | '+34 600         |
      | -1 de margen   | '-1 de margen    |
      | @todos         | '@todos          |
      | '=ya con marca | ''=ya con marca  |

  Escenario: El separador puede ser punto y coma, el que espera Excel en muchos países
    Dado que "PC-1" se llama «Uno; y medio, casi»
    Cuando "marta" exporta «clave = PC-1» en español con punto y coma
    Entonces el archivo contiene «Clave;Tipo;Título;Descripción»
    Y el archivo contiene «PC-1;Épica;"Uno; y medio, casi";»

  # Si se abre con otro separador, la celda se parte por dentro.
  Esquema del escenario: Una fórmula escondida dentro de una celda tampoco se ejecuta
    Dado que "PC-1" se llama «<título>»
    Cuando "marta" exporta «clave = PC-1» en español con <separador>
    Entonces el archivo contiene «<escrito>»

    Ejemplos:
      | título         | separador    | escrito           |
      | x;=1+41;y      | coma         | "x;'=1+41;y"      |
      | x,=1+41,y      | punto y coma | "x,'=1+41,y"      |
      | x;@todos       | coma         | "x;'@todos"       |
      | 3 - 1 = 2; -no | coma         | "3 - 1 = 2; -no"  |

  Escenario: Ni al empezar una línea de la descripción
    Dado que "PC-1" tiene este texto como descripción
      """
      Primera
      =1+41
      """
    Cuando "marta" exporta «clave = PC-1» en español
    Entonces el archivo contiene «'=1+41»

  Esquema del escenario: Lo exportado se importa igual, en los dos idiomas
    Dado que el proyecto tiene estas tareas
      | clave | tipo     | título                  | estado    | asignado | creador | prioridad | puntos | etiquetas     | sprint   | versión | padre | inicio     | vencimiento | creada     | actualizada | orden |
      | PC-4  | historia | =SUMA «con marca», comas | Hecho     | luis     | marta   | más_alta  | 5      | seguridad, ux | Sprint 2 | 1.0     | PC-1  | 2026-12-01 | 2026-12-20  | 2026-11-02 | 2026-12-24  | f     |
      | PC-5  | subtarea | '=Con marca ya puesta   | Por hacer | -        | luis    | -         | -      | -             | -        | -       | PC-4  | -          | -           | 2026-12-10 | 2026-12-10  | g     |
      | PC-6  | error    | "Comillas" ; y punto    | Por hacer | luis     | luis    | más_baja  | 0      | @casa         | -        | -       | -     | -          | 2026-12-31  | 2026-12-10 | 2026-12-10  | h     |
    Y que "PC-4" tiene este texto como descripción
      """
      @todos: primera línea
      "segunda", línea
      - un punto;=otro
      '- ya con marca,'=y otra
      """
    Y que "marta" puede importar el archivo que exporta
    Cuando "marta" exporta «» en <idioma> con <separador>
    Y "marta" importa lo exportado en otro proyecto con los mismos nombres
    Entonces se importan 6 tareas y ninguna fila falla
    Y las tareas importadas son iguales a las exportadas

    Ejemplos:
      | idioma  | separador    |
      | español | coma         |
      | español | punto y coma |
      | inglés  | coma         |
      | inglés  | punto y coma |

  Escenario: Quien solo lee también exporta
    Cuando "sara" exporta «» en español
    Entonces el archivo lista, en este orden, "PC-1, PC-2, PC-3"

  Escenario: Sin permiso para exportar no se exporta
    Cuando "nora" exporta «» en español
    Entonces no se exporta porque no tiene permiso

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "eva" exporta «» en español
    Entonces no se exporta porque el proyecto no se encuentra

  Escenario: Una búsqueda que no se entiende no exporta nada
    Cuando "marta" exporta «estado =» en español
    Entonces no se exporta porque la búsqueda no se entiende

  Escenario: Una búsqueda con un nombre que no existe no exporta nada
    Cuando "marta" exporta «estado = Archivado» en español
    Entonces no se exporta porque el proyecto no conoce "Archivado"
