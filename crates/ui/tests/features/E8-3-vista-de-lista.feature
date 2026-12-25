# language: es
@E8-3
Característica: La vista de lista
  Como miembro del proyecto
  quiero ver las tareas en una tabla y elegir sus columnas.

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
      | estado    | grupo     |
      | Por hacer | por hacer |
      | Hecho     | hecho     |
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título           | columna   | padre |
      | PC-1  | tarea | Pantalla de pago | Por hacer |       |
      | PC-2  | error | Cobro duplicado  | Por hacer |       |
      | PC-3  | tarea | Recibo por email | Hecho     |       |
    Y que "pedro.r" ya inició sesión en el navegador

  Escenario: Las columnas de entrada
    Cuando abre la pestaña «Lista» del proyecto "PC"
    Entonces las columnas de la lista son "key, type, title, status, assignee, priority, due"

  Escenario: Elegir las columnas y su orden
    Dado que abre la pestaña «Lista» del proyecto "PC"
    Cuando abre la elección de columnas
    Y quita la columna "priority"
    Y añade la columna "points"
    Y sube la columna "title"
    Y cierra la elección de columnas
    Entonces las columnas de la lista son "key, title, type, status, assignee, due, points"

  Escenario: Siempre queda una columna
    Dado que abre la pestaña «Lista» del proyecto "PC"
    Cuando abre la elección de columnas
    Y quita la columna "type"
    Y quita la columna "title"
    Y quita la columna "status"
    Y quita la columna "assignee"
    Y quita la columna "priority"
    Y quita la columna "due"
    Y quita la columna "key"
    Entonces las columnas de la lista son "key"

  Escenario: Se dibujan 100 filas y «Mostrar más» añade 100
    Dado que el proyecto "PC" tiene 147 tareas más
    Cuando abre la pestaña «Lista» del proyecto "PC"
    Entonces la lista dibuja 100 filas
    Y la lista cuenta 150 tareas
    Cuando pulsa «Mostrar más»
    Entonces la lista dibuja 150 filas
    Y no ofrece «Mostrar más»

  Escenario: Lo que se edita en el panel vuelve a buscarse
    Dado que abre la pestaña «Lista» del proyecto "PC"
    Cuando abre la tarea "PC-2" desde la lista
    Y cambia el título de la tarea abierta a "Cobro repetido"
    Entonces la consulta vacía se ha buscado 2 veces
    Y la lista muestra el título "Cobro repetido" en la tarea "PC-2"

  Escenario: Una tarea eliminada sale de la lista
    Dado que abre la pestaña «Lista» del proyecto "PC"
    Cuando abre la tarea "PC-2" desde la lista
    Y elimina la tarea abierta
    Entonces la lista muestra las tareas "PC-1, PC-3"
    Y la lista cuenta 2 tareas
    Y las tareas se han pedido 1 veces

  Escenario: Una tarea creada por otra persona se pide al servidor
    Dado que abre la pestaña «Lista» del proyecto "PC"
    Cuando otra persona crea en el servidor la tarea "PC-4" en la columna "Por hacer"
    Y pulsa «Buscar»
    Entonces la lista muestra las tareas "PC-1, PC-2, PC-3, PC-4"
    Y las tareas se han pedido 2 veces

  Escenario: Un identificador desconocido se omite, sin pedir las tareas sin fin
    Dado que el servidor responde a la consulta "clave = PC-1" con "PC-1, PC-99" y la escribe "clave = PC-1"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando escribe la consulta "clave = PC-1"
    Y pulsa «Buscar»
    Entonces la lista muestra las tareas "PC-1"
    Y las tareas se han pedido 2 veces

  Escenario: Volver a buscar al editar una tarea no pisa lo que se está escribiendo
    Dado que abre la pestaña «Lista» del proyecto "PC"
    Y que escribe la consulta "tipo = error"
    Cuando abre la tarea "PC-2" desde la lista
    Y cambia el título de la tarea abierta a "Cobro repetido"
    Entonces la consulta vacía se ha buscado 2 veces
    Y el campo de la consulta dice "tipo = error"

  Escenario: Al volver a la pestaña se busca de nuevo
    Dado que abre la pestaña «Lista» del proyecto "PC"
    Cuando pulsa la pestaña «Tablero»
    Y vuelve atrás a la lista
    Entonces la consulta vacía se ha buscado 2 veces
    Y la lista muestra las tareas "PC-1, PC-2, PC-3"
