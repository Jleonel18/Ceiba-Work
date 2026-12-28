# language: es
@E11-5
Característica: La aplicación instalada solo tiene los plugins que se usan
  Para que la aplicación pese poco
  Como usuario sin servidor
  Quiero que los plugins que no uso no estén en mi equipo

  # Con la aplicación que deja el instalador y los programas que se publican
  # con ella, en cada sistema.

  Escenario: Recién instalada no tiene programas de plugins
    Dado la aplicación instalada, que nadie ha abierto
    Cuando se abre
    Y la ventana muestra la interfaz
    Entonces en el equipo no hay programas de plugins

  Escenario: El plugin elegido se descarga y pregunta a GitHub
    Dado la aplicación instalada, que nadie ha abierto
    Y un espacio de trabajo que usa los plugins "github, ai"
    Cuando se abre
    Entonces llegan al equipo los programas de "github, ai"
    Cuando se cierra
    Y un proyecto se conecta con un repositorio de GitHub
    Y se abre
    Entonces la aplicación pregunta a GitHub por ese repositorio

  @E11-7
  Escenario: Al dejar de usarlo se quita su programa
    Dado la aplicación instalada, que nadie ha abierto
    Y un espacio de trabajo que usa los plugins "github"
    Cuando se abre
    Entonces llegan al equipo los programas de "github"
    Cuando se cierra
    Y el espacio de trabajo deja de usar los plugins
    Entonces en el equipo no hay programas de plugins
