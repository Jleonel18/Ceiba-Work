# language: es
@E11-5 @E11-9
Característica: Descargar solo los plugins que se van a usar
  Como usuario del escritorio
  quiero descargar solo los plugins que voy a usar
  para que la aplicación no lleve dentro los demás.

  En el escritorio, lo que habla con el exterior es un programa aparte
  (D91). Elegir un plugin y tener su programa son cosas distintas: la
  elección se conserva aunque el programa falte (D93).

  Antecedentes:
    Dada la organización "Mi taller" con owner "ana"
    Y que los programas de "github, ai" se descargan aparte

  Escenario: Al instalar la aplicación no hay ningún programa
    Cuando "ana" mira los plugins
    Entonces no falta ningún programa
    Y en el equipo no hay programas

  Esquema del escenario: Se descarga el que se elige
    Cuando "ana" elige el uso "personal" con los plugins "<plugin>"
    Entonces falta el programa de "<plugin>"
    Cuando "ana" descarga el plugin "<plugin>"
    Entonces no falta ningún programa
    Y en el equipo están los programas de "<plugin>"

    Ejemplos:
      | plugin |
      | github |
      | ai     |

  Escenario: Uno que no se ha elegido no se descarga
    Dado que "ana" eligió el uso "personal" con los plugins "ai"
    Cuando "ana" descarga el plugin "github"
    Entonces se rechaza porque la organización no usa el plugin
    Y en el equipo no hay programas

  Escenario: Pedirlo otra vez no lo descarga dos veces
    Dado que "ana" eligió el uso "personal" con los plugins "github"
    Cuando "ana" descarga el plugin "github"
    Y "ana" descarga el plugin "github"
    Entonces se ha descargado 1 vez

  Escenario: Quien no administra la organización no descarga nada
    Dado que "ana" eligió el uso "personal" con los plugins "github"
    Cuando "marco" descarga el plugin "github"
    Entonces se rechaza porque no tiene permiso
    Y en el equipo no hay programas

  Escenario: Los que la aplicación lleva dentro no se descargan
    Dado que "ana" eligió el uso "team" con los plugins "notifications"
    Entonces no falta ningún programa
    Cuando "ana" descarga el plugin "notifications"
    Entonces se ha descargado 0 veces
