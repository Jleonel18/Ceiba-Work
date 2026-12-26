# language: es
@E8-1
Característica: Buscar tareas con consultas
  Como miembro del proyecto
  quiero buscar sus tareas con una consulta, en la pestaña «Lista».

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
      | PC-3  | tarea | Recibo por email | Hecho     |       |

  Escenario: Al abrir la pestaña se ven todas las tareas
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña «Lista» del proyecto "PC"
    Entonces la lista muestra las tareas "PC-1, PC-2, PC-3"
    Y la lista cuenta 3 tareas
    Y solo se buscó la consulta vacía

  Escenario: La consulta corre al pulsar «Buscar», no al escribirla
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor responde a la consulta "prioridad = alta" con "PC-2" y la escribe "prioridad = Alta"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando escribe la consulta "prioridad = alta"
    Entonces solo se buscó la consulta vacía
    Cuando pulsa «Buscar»
    Entonces la lista muestra las tareas "PC-2"
    Y la lista cuenta 1 tareas
    Y el campo de la consulta dice "prioridad = Alta"

  Escenario: Lo escrito mientras se espera la respuesta no se pisa
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor responde a la consulta "estado = hecho" con "PC-3" y la escribe "estado = Hecho"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que el servidor tarda en responder las búsquedas
    Cuando escribe la consulta "estado = hecho"
    Y pulsa «Buscar»
    Y escribe la consulta "estado = hecho Y tipo = error"
    Y llegan las respuestas
    Entonces la lista muestra las tareas "PC-3"
    Y el campo de la consulta dice "estado = hecho Y tipo = error"

  Escenario: La respuesta de una búsqueda anterior que llega tarde no cuenta
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor responde a la consulta "tipo = error" con "PC-2" y la escribe "tipo = error"
    Y que el servidor responde a la consulta "tipo = tarea" con "PC-1, PC-3" y la escribe "tipo = tarea"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que el servidor tarda en responder las búsquedas
    Cuando escribe la consulta "tipo = error"
    Y pulsa «Buscar»
    Y escribe la consulta "tipo = tarea"
    Y pulsa «Buscar»
    Y las respuestas llegan en orden contrario
    Entonces la lista muestra las tareas "PC-1, PC-3"
    Y el campo de la consulta dice "tipo = tarea"

  Escenario: Una consulta mal escrita dice qué pasa y en qué carácter, y conserva el resultado
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que el servidor rechaza la siguiente búsqueda con "query_unknown_field" en la posición 0 por "prioridda"
    Cuando escribe la consulta "prioridda = alta"
    Y pulsa «Buscar»
    Entonces la lista avisa de un campo que no existe, "prioridda", en el carácter 1
    Y la lista muestra las tareas "PC-1, PC-2, PC-3"
    Y el campo de la consulta dice "prioridda = alta"

  Escenario: Un nombre que el proyecto no tiene se dice sin carácter
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Y que el servidor rechaza la siguiente búsqueda con "query_unknown_value" por "Revisión"
    Cuando escribe la consulta "estado = Revisión"
    Y pulsa «Buscar»
    Entonces la lista avisa de un nombre que no existe, "Revisión", sin carácter

  Escenario: Sin respuesta del servidor se puede reintentar
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde a la siguiente búsqueda
    Cuando abre la pestaña «Lista» del proyecto "PC"
    Entonces la lista avisa de que no hubo respuesta
    Cuando pulsa «Reintentar» en la lista
    Entonces la lista muestra las tareas "PC-1, PC-2, PC-3"
    Y la lista no tiene ningún aviso de la búsqueda

  Escenario: Un ejemplo de «Cómo buscar» se ejecuta al pulsarlo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor responde a la consulta "asignado = yo()" con "PC-1" y la escribe "asignado = yo()"
    Y que abre la pestaña «Lista» del proyecto "PC"
    Cuando elige el ejemplo "asignado = yo()"
    Entonces la lista muestra las tareas "PC-1"
    Y el campo de la consulta dice "asignado = yo()"

  Escenario: Quien solo lee también busca
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre la pestaña «Lista» del proyecto "PC"
    Entonces la lista muestra las tareas "PC-1, PC-2, PC-3"

  Escenario: La lista tiene su propia dirección
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que abre la pestaña «Lista» del proyecto "PC"
    Entonces la dirección es la de la lista del proyecto
    Cuando recarga la página de la lista
    Entonces está en la pestaña «Lista»
    Y la lista muestra las tareas "PC-1, PC-2, PC-3"
    Cuando pulsa la pestaña «Tablero»
    Y vuelve atrás a la lista
    Entonces está en la pestaña «Lista»
