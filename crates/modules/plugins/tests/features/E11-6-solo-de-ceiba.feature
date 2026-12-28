# language: es
@E11-6
Característica: Solo se instalan los plugins publicados por Ceiba
  Como usuario del escritorio
  quiero que solo se instalen plugins publicados por Ceiba y sin alterar
  para que nadie meta otro programa en mi equipo.

  Cómo se reconocen está en los escenarios de «ceiba-plugin-programs».

  Escenario: Uno que no es de Ceiba no se queda en el equipo
    Dada la organización "Mi taller" con owner "ana"
    Y que los programas de "github, ai" se descargan aparte
    Y que "ana" eligió el uso "personal" con los plugins "github"
    Y que lo que se descarga no es de Ceiba
    Cuando "ana" descarga el plugin "github"
    Entonces se rechaza porque el programa no es de fiar
    Y en el equipo no hay programas
    Y falta el programa de "github"
