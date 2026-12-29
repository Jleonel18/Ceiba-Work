# language: es
@E5-2 @E13-3
Característica: Limitar las tareas de cada columna en la interfaz
  Como admin del proyecto
  quiero poner un límite de tareas a una columna del tablero.

  El límite se pone en la ventana «Columnas del tablero», es opcional y va de
  1 a 999 (D99). La cabecera dice «5 / 3» y marca la columna cuando tiene más
  tareas que su límite, sin bloquear nada. Cuenta las tarjetas que la columna
  muestra.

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

  # --- Poner, cambiar y quitar ---

  Escenario: El admin pone un límite a una columna de un estado
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Entonces el campo del límite de la columna de "En curso" está vacío
    Cuando escribe el límite "3" en la columna de "En curso"
    Y guarda las columnas
    Entonces se pide configurar las columnas con estos límites:
      | estados     | límite |
      | Por hacer   |        |
      | En curso    | 3      |
      | En revisión |        |
      | Hecho       |        |
    Y la ventana de las columnas se cierra
    Y la columna "En curso" cuenta 2 tareas de un límite de 3
    Y la columna "Por hacer" no tiene límite

  Escenario: Cambiar solo el límite también se guarda
    Dado que la columna de "En curso" del proyecto "PC" tiene un límite de 3 tareas
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Entonces el campo del límite de la columna de "En curso" dice "3"
    Cuando escribe el límite " 5 " en la columna de "En curso"
    Y guarda las columnas
    Entonces se parte de un límite de 3 en la columna de "En curso"
    Y la columna "En curso" cuenta 2 tareas de un límite de 5

  Escenario: Dejar el campo en blanco quita el límite
    Dado que la columna de "En curso" del proyecto "PC" tiene un límite de 3 tareas
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y escribe el límite "  " en la columna de "En curso"
    Y guarda las columnas
    Entonces la columna "En curso" no tiene límite

  Escenario: Guardar una ventana con límites sin tocarlos no pregunta al servidor
    Dado que la columna de "En curso" del proyecto "PC" tiene un límite de 3 tareas
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y guarda las columnas
    Entonces la ventana de las columnas se cierra
    Y no se envía ninguna petición para cambiar el flujo

  Esquema del escenario: Un límite que no vale se marca sin preguntar al servidor
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y escribe el límite "<texto>" en la columna de "En curso"
    Y guarda las columnas
    Entonces ve bajo el límite de la columna de "En curso" el aviso de que no vale
    Y el campo del límite de la columna de "En curso" dice "<texto>"
    Y no se envía ninguna petición para cambiar el flujo
    Cuando escribe el límite "4" en la columna de "En curso"
    Entonces no ve ningún aviso bajo el límite de la columna de "En curso"

    Ejemplos:
      | texto |
      | 0     |
      | 1000  |
      | -2    |
      | +3    |
      | 2.5   |
      | tres  |

  Escenario: Si el servidor rechaza el límite, el borrador no se pierde
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente cambio del flujo con "column_limit_out_of_range"
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y escribe el límite "3" en la columna de "En curso"
    Y guarda las columnas
    Entonces ve bajo el límite de la columna de "En curso" el aviso de que no vale
    Y el campo del límite de la columna de "En curso" dice "3"

  # --- La cabecera ---

  Esquema del escenario: La columna se marca solo cuando pasa de su límite
    Dado que la columna de "En curso" del proyecto "PC" tiene un límite de <límite> tareas
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces la columna "En curso" cuenta 2 tareas de un límite de <límite>
    Y la columna "En curso" <marca> por encima del límite

    Ejemplos:
      | límite | marca    |
      | 3      | no está  |
      | 2      | no está  |
      | 1      | está     |

  Escenario: Mover una tarjeta cambia la cuenta, sin bloquear nada
    Dado que la columna de "En curso" del proyecto "PC" tiene un límite de 2 tareas
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y suelta la tarjeta "PC-1" en la columna "En curso" después de "PC-4"
    Entonces la columna "En curso" cuenta 3 tareas de un límite de 2
    Y la columna "En curso" está por encima del límite

  Escenario: Con un sprint activo cuenta solo las tareas que muestra
    Dado que el proyecto "PC" tiene el sprint activo "Sprint 1" con fechas
    Y que en el proyecto "PC" la tarea "PC-2" está en el sprint "Sprint 1"
    Y que la columna de "En curso" del proyecto "PC" tiene un límite de 1 tareas
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces la columna "En curso" cuenta 1 tareas de un límite de 1
    Y la columna "En curso" no está por encima del límite
    Cuando elige ver todas las tareas en el tablero
    Entonces la columna "En curso" cuenta 2 tareas de un límite de 1
    Y la columna "En curso" está por encima del límite

  # --- Juntar, separar y el resto del flujo ---

  Escenario: Un estado que se junta a otra columna toma el límite de esa columna
    Dado que la columna de "En curso" del proyecto "PC" tiene un límite de 3 tareas
    Y que la columna de "En revisión" del proyecto "PC" tiene un límite de 1 tareas
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y pasa el estado "En revisión" a la columna de "En curso"
    Entonces el campo del límite de la columna de "En curso" dice "3"
    Cuando guarda las columnas
    Entonces la columna "En curso" cuenta 3 tareas de un límite de 3

  Escenario: Un estado que se separa empieza sin límite
    Dado que los estados "En curso" y "En revisión" del proyecto "PC" están en la columna "Desarrollo"
    Y que la columna de "En curso" del proyecto "PC" tiene un límite de 3 tareas
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y separa el estado "En revisión" en una columna propia
    Entonces el campo del límite de la columna de "En revisión" está vacío
    Y el campo del límite de la columna de "En curso" dice "3"
    Cuando guarda las columnas
    Entonces la columna "En curso" cuenta 2 tareas de un límite de 3
    Y la columna "En revisión" no tiene límite

  Escenario: Ordenar las columnas lleva el límite con la suya
    Dado que la columna de "En curso" del proyecto "PC" tiene un límite de 3 tareas
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y arrastra la columna "En curso" antes de "Por hacer"
    Entonces la columna "En curso" cuenta 2 tareas de un límite de 3

  Escenario: Al quitar un estado, su columna conserva el límite
    Dado que los estados "En curso" y "En revisión" del proyecto "PC" están en la columna "Desarrollo"
    Y que la columna de "En curso" del proyecto "PC" tiene un límite de 3 tareas
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y elige el estado "En revisión" en el menú de la columna "Desarrollo"
    Y elige «Quitar» para ese estado
    Y confirma quitarla
    Entonces la columna "En curso" cuenta 2 tareas de un límite de 3

  Escenario: Si otra persona cambió el límite mientras tanto, no se pisa su cambio
    Dado que la columna de "En curso" del proyecto "PC" tiene un límite de 3 tareas
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y otra persona pone en el servidor un límite de 7 a la columna de "En curso" del proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y escribe el límite "4" en la columna de "En curso"
    Y guarda las columnas
    Entonces la ventana de las columnas se cierra
    Y ve el aviso de que alguien cambió el tablero mientras tanto
    Y la columna "En curso" cuenta 2 tareas de un límite de 7

  Escenario: Si la respuesta se pierde, el tablero muestra el límite guardado
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que se pierde la respuesta al siguiente cambio del flujo
    Cuando abre el proyecto "PC"
    Y pulsa «Columnas» en el tablero
    Y escribe el límite "3" en la columna de "En curso"
    Y guarda las columnas
    Entonces no ve ningún aviso en el tablero
    Y la columna "En curso" cuenta 2 tareas de un límite de 3

  Escenario: Quien no es admin también ve el límite, pero no lo cambia
    Dado que la columna de "En curso" del proyecto "PC" tiene un límite de 1 tareas
    Y que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Entonces no ve «Columnas» en el tablero
    Y la columna "En curso" cuenta 2 tareas de un límite de 1
    Y la columna "En curso" está por encima del límite
