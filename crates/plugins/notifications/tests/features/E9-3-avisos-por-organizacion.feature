# language: es
@E9-3
Característica: Avisos sin leer de cada organización
  Como usuario que pertenece a varias organizaciones
  quiero saber cuántos avisos sin leer tengo en cada una
  para enterarme sin cambiar de organización.

  El número de cada una es el de su campana (D110).

  Antecedentes:
    Dado el proyecto "Tienda" con los miembros "ana", "luis" y "sara"
    Y que la organización usa el plugin de avisos
    Y la tarea 1 "Pagar con tarjeta" creada por "ana"
    Y que "ana" y "luis" también trabajan en "Taller Sur"
    Y que en "Taller Sur" está la tarea 2 "Pintar la puerta" creada por "ana"

  Escenario: Cada organización con su número
    Dado que "luis" comentó 1 veces en la tarea 1
    Y que "luis" comentó 3 veces en la tarea 2 de "Taller Sur"
    Entonces "ana" tiene 1 sin leer en la suya y 3 en "Taller Sur"

  Escenario: Los leídos no cuentan
    Dado que "luis" comentó 3 veces en la tarea 1
    Cuando "ana" marca como leído su primer aviso
    Entonces "ana" tiene 2 sin leer en la suya y 0 en "Taller Sur"

  Escenario: Cuenta entre los 50 más recientes, como la campana
    Dado que "luis" comentó 60 veces en la tarea 2 de "Taller Sur"
    Entonces "ana" tiene 0 sin leer en la suya y 50 en "Taller Sur"

  Escenario: Los de un proyecto que ya no puede ver no cuentan
    Dado que "luis" comentó 1 veces en la tarea 1
    Y que "ana" ya no está en el proyecto
    Entonces "ana" tiene 0 sin leer en la suya y 0 en "Taller Sur"

  Escenario: Cada persona sabe solo de los suyos
    Dado que "luis" comentó 2 veces en la tarea 2 de "Taller Sur"
    Entonces "luis" tiene 0 sin leer en la suya y 0 en "Taller Sur"

  Escenario: Una organización que no usa el plugin no aparece
    Dado que "luis" comentó 1 veces en la tarea 1
    Y que "Taller Sur" no usa el plugin de avisos
    Entonces "ana" solo sabe de la suya, con 1 sin leer

  Escenario: Aquella en la que ya no puede trabajar no aparece
    Dado que "luis" comentó 1 veces en la tarea 1
    Y que "luis" comentó 3 veces en la tarea 2 de "Taller Sur"
    Y que "ana" ya no trabaja en "Taller Sur"
    Entonces "ana" solo sabe de la suya, con 1 sin leer
