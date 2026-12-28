# language: es
@E11-8
Característica: Los plugins siguen tras actualizar y sin conexión
  Como usuario del escritorio
  quiero que mis plugins sigan funcionando cuando actualizo la aplicación y que sin conexión todo lo demás funcione
  para no quedarme a medias.

  Cada versión de la aplicación solo usa los programas de su versión.

  Antecedentes:
    Dada la organización "Mi taller" con owner "ana"
    Y que los programas de "github, ai" se descargan aparte
    Y que "ana" eligió el uso "personal" con los plugins "github"
    Y que "ana" descargó los plugins "github"

  Escenario: Al actualizar se descarga solo el programa de la versión nueva
    Cuando se actualiza la aplicación
    Entonces falta el programa de "github"
    Cuando se abre la aplicación
    Entonces en el equipo están los programas de "github"
    Y la elección es el uso "personal" con los plugins "github"

  Escenario: Al abrirla sin cambios no se descarga nada
    Cuando se abre la aplicación
    Entonces se ha descargado 1 vez

  Escenario: Sin conexión la elección se conserva y se descarga más tarde
    Cuando se actualiza la aplicación
    Y se queda sin conexión
    Y se abre la aplicación
    Entonces falta el programa de "github"
    Y la elección es el uso "personal" con los plugins "github"
    Cuando "ana" descarga el plugin "github"
    Entonces se rechaza porque no se pudo descargar
    Cuando vuelve la conexión
    Y "ana" descarga el plugin "github"
    Entonces no falta ningún programa

  Escenario: Que uno no se pueda descargar no impide descargar otro
    Dado que "ana" eligió el uso "personal" con los plugins "github, ai"
    Cuando se actualiza la aplicación
    Y el programa de "github" no se puede descargar
    Y se abre la aplicación
    Entonces falta el programa de "github"
    Y en el equipo están los programas de "ai"
