# language: es
@E11-6 @E11-8
Característica: Solo se usan los programas que firmó Ceiba
  Como usuario del escritorio
  quiero que solo se instalen plugins publicados por Ceiba y sin alterar
  para que nadie meta otro programa en mi equipo.

  La firma dice de qué plugin, versión y sistema es cada programa. Se
  comprueba al descargarlo y cada vez que se va a usar.

  Antecedentes:
    Dada la aplicación en la versión "1.2.0"
    Y que Ceiba publicó el programa de "github" para la versión "1.2.0"

  Escenario: El publicado por Ceiba se instala
    Cuando se descarga el programa de "github"
    Entonces el programa de "github" está en el equipo

  Esquema del escenario: Otro cualquiera se tira sin instalarlo
    Dado que lo publicado <qué>
    Cuando se descarga el programa de "github"
    Entonces se rechaza porque no es de fiar
    Y no queda nada en la carpeta de los plugins

    Ejemplos:
      | qué                               |
      | tiene un byte cambiado            |
      | no trae firma válida              |
      | lo firmó otra clave               |
      | se firmó para el plugin "ai"      |
      | se firmó para la versión "1.1.0"  |
      | se firmó para otro sistema        |

  Escenario: Si no está publicado o no hay conexión, se dice y no queda nada
    Dado que lo publicado no está
    Cuando se descarga el programa de "github"
    Entonces se rechaza porque no se pudo descargar
    Y no queda nada en la carpeta de los plugins

  Escenario: Uno enorme no se descarga
    Dado que lo publicado pesa más de lo admitido
    Cuando se descarga el programa de "github"
    Entonces se rechaza porque no se pudo descargar
    Y no queda nada en la carpeta de los plugins

  Escenario: Si alguien lo cambia después, no se usa
    Cuando se descarga el programa de "github"
    Y alguien cambia el programa de "github" en el equipo
    Entonces el programa de "github" no está en el equipo
    Y preguntarle algo a "github" falla porque falta su programa

  Escenario: Al actualizar la aplicación, el de antes no sirve y se borra al llegar el nuevo
    Cuando se descarga el programa de "github"
    Y la aplicación se actualiza a la versión "1.3.0"
    Entonces el programa de "github" no está en el equipo
    Dado que Ceiba publicó el programa de "github" para la versión "1.3.0"
    Cuando se descarga el programa de "github"
    Entonces el programa de "github" está en el equipo
    Y en la carpeta de los plugins solo queda la versión "1.3.0"

  Escenario: Quitarlo borra todas sus versiones
    Cuando se descarga el programa de "github"
    Y la aplicación se actualiza a la versión "1.3.0"
    Y se quita el programa de "github"
    Entonces no queda nada en la carpeta de los plugins

  Escenario: Una aplicación sin clave no descarga nada
    Dado que la aplicación no lleva la clave de Ceiba
    Cuando se descarga el programa de "github"
    Entonces se rechaza porque no es de fiar
