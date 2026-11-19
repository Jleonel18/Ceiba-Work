# language: es
@E2-1 @E13-3
Característica: Crear un proyecto desde la interfaz web
  Como miembro de la organización
  quiero crear en ella un proyecto desde una plantilla y quedar como su admin.

  El formulario es un modal que se abre desde Mis proyectos y sigue el
  mockup aprobado docs/mockups/crear-proyecto.html (D32). En el MVP la única
  plantilla es Scrum (D23). La interfaz solo comprueba que el nombre y la
  clave no estén vacíos; las demás reglas del nombre y de la clave viven en
  el dominio, y la interfaz pone el texto de cada código de error que
  devuelve la API (D30). Los errores se muestran al enviar, bajo su campo.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "lucia.m" pertenece a "Taller Norte"
    Y que en "Taller Norte" existe el proyecto "API" · "Pasarela de pagos"
    Y que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos

  # Abrir y cerrar

  Escenario: Abrir y cerrar el modal sin cambios
    Cuando pulsa «Crear proyecto»
    Entonces ve el modal para crear un proyecto
    Y la plantilla Scrum está elegida
    Cuando pulsa «Cancelar»
    Entonces el modal se cierra
    Y no se envía ninguna petición para crear un proyecto

  # Crear

  Esquema del escenario: La petición lleva el idioma de la interfaz
    Cuando elige el idioma <idioma>
    Y pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Entonces la petición para crear el proyecto lleva el idioma <idioma>

    Ejemplos:
      | idioma  |
      | español |
      | inglés  |

  Escenario: Crear un proyecto lleva a él como admin
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Entonces se pide crear el proyecto "Portal de clientes" con la clave "PC" y la plantilla Scrum
    Y el modal se cierra
    Y ve el proyecto "PC" · "Portal de clientes"
    Cuando vuelve a Mis proyectos
    Entonces el proyecto "PC" aparece con el papel «Admin del proyecto»

  Esquema del escenario: La clave se sugiere a partir del nombre
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "<nombre>"
    Entonces la clave sugerida es "<clave>"

    Ejemplos:
      | nombre             | clave |
      | Portal de clientes | PC    |
      | Ceiba para equipos | CE    |
      | Infraestructura    | INF   |
      | Año 2027           | A2    |

  Escenario: Una clave escrita a mano no se cambia al editar el nombre
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes"
    Y escribe la clave "web"
    Y cambia el nombre a "Portal web"
    Entonces la clave es "WEB"

  # Datos que faltan: no se envía nada

  Esquema del escenario: Sin nombre o sin clave no se envía el formulario
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "<nombre>" y la clave "<clave>"
    Y pulsa «Crear proyecto» en el modal
    Entonces no se envía ninguna petición para crear un proyecto
    Y ve bajo el campo «<campo>» el aviso de que falta

    Ejemplos:
      | nombre             | clave | campo  |
      |                    | PC    | Nombre |
      | Portal de clientes |       | Clave  |

  # Errores que devuelve la API

  Esquema del escenario: Un dato que no cumple las reglas se explica bajo su campo
    Dado que el servidor responde a crear el proyecto con el error "<código>"
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Entonces ve bajo el campo «<campo>» el aviso de "<código>"
    Y el modal sigue abierto con lo que escribió

    Ejemplos:
      | código                        | campo  |
      | project_name_too_long         | Nombre |
      | project_key_too_short         | Clave  |
      | project_key_too_long          | Clave  |
      | project_key_invalid_character | Clave  |
      | project_key_starts_with_digit | Clave  |

  Escenario: Una clave que ya existe en la organización
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Pasarela nueva" y la clave "api"
    Y pulsa «Crear proyecto» en el modal
    Entonces ve bajo el campo «Clave» el aviso de que ya hay un proyecto con la clave "API" en "Taller Norte"
    Y el modal sigue abierto con lo que escribió

  Escenario: El contador avisa cuando el nombre pasa de 80 caracteres
    Cuando pulsa «Crear proyecto»
    Y escribe un nombre de 81 caracteres
    Entonces el contador del nombre muestra "81 / 80" señalado como error

  Escenario: Mientras se crea no se puede volver a enviar
    Dado que el servidor tarda en responder
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Entonces el botón muestra «Creando…» y no se puede pulsar hasta que llega la respuesta
    Y se envía una sola petición para crear un proyecto
