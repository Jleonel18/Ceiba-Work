# language: es
@E11-5 @E11-9
Característica: La aplicación habla con el programa de un plugin
  Como usuario del escritorio
  quiero que un plugin descargado funcione como si estuviera dentro
  para no notar la diferencia.

  Una pregunta en JSON por la entrada y una respuesta por la salida (D91).
  Las claves van por la entrada, nunca en los argumentos ni en el entorno.

  Escenario: GitHub responde lo mismo que si estuviera dentro
    Dado un GitHub de prueba con el repositorio "taller/tienda"
    Cuando la aplicación busca el repositorio "Taller/Tienda" con el programa
    Entonces la respuesta es "taller/tienda"
    Cuando la aplicación pide la actividad de "taller/tienda" con el programa
    Entonces la actividad es la misma que sin el programa

  Escenario: Los motivos de GitHub llegan enteros
    Dado un GitHub de prueba que no acepta el token
    Cuando la aplicación busca el repositorio "taller/tienda" con el programa
    Entonces falla porque GitHub no acepta el token

  Escenario: La IA responde lo mismo que si estuviera dentro
    Dado un proveedor de IA de prueba
    Cuando la aplicación le hace una pregunta con el programa
    Entonces la respuesta es la misma que sin el programa

  Escenario: Los motivos de la IA llegan enteros
    Dado un proveedor de IA de prueba que no acepta la clave
    Cuando la aplicación comprueba la clave con el programa
    Entonces falla porque el proveedor no acepta la clave

  Escenario: La clave no se ve desde fuera
    Dado un programa que cuenta sus argumentos y su entorno
    Cuando la aplicación le pregunta algo con la clave "secreta-123"
    Entonces ni los argumentos ni el entorno llevan "secreta-123"

  Esquema del escenario: Un programa que falla no bloquea la aplicación
    Dado un programa que <qué>
    Cuando la aplicación le pregunta algo
    Entonces falla porque no contesta
    Y el programa ya no está en marcha

    Ejemplos:
      | qué                            |
      | no termina nunca               |
      | responde algo que no se lee    |
      | responde sin parar             |
      | termina con un error           |

  Escenario: Falta el programa
    Dado un equipo sin programas
    Cuando la aplicación le pregunta algo
    Entonces falla porque falta su programa
