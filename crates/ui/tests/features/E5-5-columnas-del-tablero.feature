# language: es
@E5-5 @E13-3
Característica: Configurar las columnas del tablero en la interfaz
  Como admin del proyecto
  quiero configurar las columnas del tablero y qué estados caen en cada una.

  La ventana «Columnas del tablero» edita un borrador y lo guarda entero
  (D98). Una columna de varios estados tiene nombre propio; una de uno se
  llama como él. Soltar una tarjeta en otra columna la pasa a su primer
  estado que no se esté retirando.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | lucia.m | owner   |
      | pedro.r | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
      | pedro.r | miembro              |
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado      | grupo     |
      | Por hacer   | por hacer |
      | En curso    | en curso  |
      | En revisión | en curso  |
      | Hecho       | hecho     |
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título                   | estado      | padre |
      | PC-1  | tarea | Publicar la aplicación   | Por hacer   |       |
      | PC-2  | tarea | Revisar los textos       | En curso    |       |
      | PC-3  | tarea | Preparar la demo         | En revisión |       |
      | PC-4  | tarea | Medir el tiempo de carga | En curso    |       |

  # --- La ventana ---

  Escenario: El admin junta dos estados y le pone nombre a la columna
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Entonces ve la ventana «Columnas del tablero» con una columna por estado
    Cuando pasa el estado "En revisión" a la columna de "En curso"
    Entonces la columna del borrador con "En curso" y "En revisión" se llama "En curso"
    Cuando llama "Desarrollo" a la columna del borrador de "En curso"
    Y guarda las columnas
    Entonces se pide configurar las columnas así:
      | columna    | estados               |
      |            | Por hacer             |
      | Desarrollo | En curso, En revisión |
      |            | Hecho                 |
    Y la ventana de las columnas se cierra
    Y ve el tablero con las columnas "Por hacer", "Desarrollo" y "Hecho"

  Escenario: Quien no es admin no ve «Columnas»
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces no ve «Columnas» en el tablero

  Escenario: Un estado se separa en una columna propia, detrás de la suya
    Dado que los estados "En curso" y "En revisión" del proyecto "PC" están en la columna "Desarrollo"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y separa el estado "En curso" en una columna propia
    Y guarda las columnas
    Entonces ve el tablero con las columnas "Por hacer", "En revisión", "En curso" y "Hecho"

  Escenario: Subir un estado en su columna decide adónde van las tarjetas que se sueltan
    Dado que los estados "En curso" y "En revisión" del proyecto "PC" están en la columna "Desarrollo"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y sube el estado "En revisión" en su columna
    Y guarda las columnas
    Entonces se pide configurar las columnas así:
      | columna    | estados               |
      |            | Por hacer             |
      | Desarrollo | En revisión, En curso |
      |            | Hecho                 |

  Escenario: Guardar sin cambios cierra la ventana sin preguntar al servidor
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y guarda las columnas
    Entonces la ventana de las columnas se cierra
    Y no se envía ninguna petición para cambiar el flujo

  Escenario: Cancelar no cambia nada
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y pasa el estado "En revisión" a la columna de "En curso"
    Y cancela las columnas
    Entonces ve el tablero con las columnas "Por hacer", "En curso", "En revisión" y "Hecho"
    Y no se envía ninguna petición para cambiar el flujo

  Escenario: Una columna de varios estados sin nombre se marca sin preguntar al servidor
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y pasa el estado "En revisión" a la columna de "En curso"
    Y llama "  " a la columna del borrador de "En curso"
    Y guarda las columnas
    Entonces ve bajo el nombre de la columna de "En curso" el aviso de que falta
    Y no se envía ninguna petición para cambiar el flujo

  Escenario: Si alguien cambió los estados mientras tanto, se cierra la ventana y se vuelve a leer el tablero
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "incomplete_status_order"
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y pasa el estado "En revisión" a la columna de "En curso"
    Y guarda las columnas
    Entonces la ventana de las columnas se cierra
    Y ve el aviso de que alguien cambió el tablero mientras tanto
    Y el tablero se vuelve a pedir

  Escenario: Si otra persona cambió las columnas mientras tanto, no se pisa su cambio
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y otra persona junta en el servidor los estados "En curso" y "En revisión" del proyecto "PC" en la columna "Desarrollo"
    Y pulsa «Columnas» en el tablero
    Y pasa el estado "En curso" a la columna de "Por hacer"
    Y guarda las columnas
    Entonces la ventana de las columnas se cierra
    Y ve el aviso de que alguien cambió el tablero mientras tanto
    Y ve el tablero con las columnas "Por hacer", "Desarrollo" y "Hecho"

  Escenario: Si la respuesta se pierde, el tablero muestra lo que sí se guardó
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que se pierde la respuesta al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y pasa el estado "En revisión" a la columna de "En curso"
    Y guarda las columnas
    Entonces no ve ningún aviso en el tablero
    Y ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"

  # --- Una columna de varios estados ---

  Escenario: La columna reúne las tarjetas de sus estados, y cada una dice el suyo
    Dado que los estados "En curso" y "En revisión" del proyecto "PC" están en la columna "Desarrollo"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces la columna "Desarrollo" tiene las tarjetas "PC-2", "PC-3" y "PC-4"
    Y la tarjeta "PC-3" dice que está en "En revisión"
    Y la tarjeta "PC-1" no dice su estado

  Escenario: Al arrastrar una columna de varios estados se mueven todos
    Dado que los estados "En curso" y "En revisión" del proyecto "PC" están en la columna "Desarrollo"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y arrastra la columna "Desarrollo" antes de "Por hacer"
    Entonces ve el tablero con las columnas "Desarrollo", "Por hacer" y "Hecho"
    Y se pide ordenar las columnas así: "En curso", "En revisión", "Por hacer", "Hecho"

  Escenario: Desde el menú de la columna se llega al de cada estado
    Dado que los estados "En curso" y "En revisión" del proyecto "PC" están en la columna "Desarrollo"
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige el estado "En revisión" en el menú de la columna "Desarrollo"
    Y elige «Quitar» para ese estado
    Y confirma quitarla
    Entonces se pide quitar "En revisión"
    Y ve el tablero con las columnas "Por hacer", "En curso" y "Hecho"

  # --- Soltar tarjetas ---

  Escenario: Soltar en una columna de varios estados pasa la tarjeta al primero
    Dado que los estados "En curso" y "En revisión" del proyecto "PC" están en la columna "Desarrollo"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "Desarrollo" después de "PC-3"
    Entonces se pide mover la tarea "PC-1" de "Por hacer" a "En curso" después de "PC-3", que está en "En revisión"
    Y la columna "Desarrollo" tiene las tarjetas "PC-2", "PC-3", "PC-1" y "PC-4"

  Escenario: Ordenar dentro de la columna conserva el estado
    Dado que los estados "En curso" y "En revisión" del proyecto "PC" están en la columna "Desarrollo"
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-3" arriba del todo de la columna "Desarrollo"
    Entonces se pide mover la tarea "PC-3" de "En revisión" a "En revisión" antes de "PC-2", que está en "En curso"
    Y la columna "Desarrollo" tiene las tarjetas "PC-3", "PC-2" y "PC-4"

  Escenario: Si el primer estado se está retirando, la tarjeta va al siguiente
    Dado que los estados "En curso" y "En revisión" del proyecto "PC" están en la columna "Desarrollo"
    Y que el estado "En curso" del proyecto "PC" se está retirando
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" arriba del todo de la columna "Desarrollo"
    Entonces se pide mover la tarea "PC-1" de "Por hacer" a "En revisión" antes de "PC-2", que está en "En curso"
