# language: es
@E11-7
Característica: Quitar del equipo un plugin descargado
  Como usuario del escritorio
  quiero quitar de mi equipo un plugin descargado y decidir si conservo sus datos
  para recuperar el espacio.

  Antecedentes:
    Dada la organización "Mi taller" con owner "ana"
    Y que los programas de "github, ai" se descargan aparte
    Y que "ana" eligió el uso "personal" con los plugins "github, ai"
    Y que "ana" descargó los plugins "github, ai"
    Y que el plugin "github" guardó datos

  Escenario: Al quitarlo se borra su programa y se conservan sus datos
    Cuando "ana" elige el uso "personal" con los plugins "ai"
    Y "ana" mira los plugins
    Entonces en el equipo están los programas de "ai"
    Y se conservan los datos de "github"

  Escenario: Sus datos se borran si se pide
    Cuando "ana" elige el uso "personal" con los plugins "ai"
    Y "ana" borra los datos del plugin "github"
    Y "ana" mira los plugins
    Entonces no se conservan datos de plugins apagados

  Escenario: Si se vuelve a poner, hay que descargarlo y sus datos siguen
    Cuando "ana" elige el uso "personal" con los plugins "ai"
    Y "ana" elige el uso "personal" con los plugins "github, ai"
    Entonces falta el programa de "github"
    Cuando "ana" descarga el plugin "github"
    Entonces en el equipo están los programas de "github, ai"

  Escenario: Lo que no se pudo borrar se borra al abrir la aplicación
    Dado que el equipo no deja borrar programas
    Cuando "ana" elige el uso "personal" con los plugins "ai"
    Entonces la elección es el uso "personal" con los plugins "ai"
    Y en el equipo están los programas de "github, ai"
    Cuando el equipo ya deja borrar programas
    Y se abre la aplicación
    Entonces en el equipo están los programas de "ai"
