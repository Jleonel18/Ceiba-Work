# language: es
@E13-6
Característica: Instalar la aplicación de escritorio
  Para usar Ceiba sin compilarla
  Como usuario sin servidor
  Quiero instalarla en macOS, Windows o Linux con un instalador

  # Se prueba la aplicación que deja el instalador, no la recién compilada:
  # el flujo installers.yml la instala en cada sistema antes de publicarla.

  Escenario: El instalador pesa poco
    Dado los instaladores de este sistema
    Entonces ninguno pesa más de 15 MB

  Escenario: Se abre recién instalada, sin preparar nada
    Dado la aplicación instalada, que nadie ha abierto
    Cuando se abre
    Entonces la ventana muestra la interfaz
    Y es la versión que se publica
    Y los datos quedan en la carpeta de la persona

  Escenario: Al abrirla otra vez siguen los mismos datos
    Dado la aplicación instalada, que nadie ha abierto
    Cuando se abre
    Y la ventana muestra la interfaz
    Y se cierra
    Y se abre
    Entonces la ventana muestra la interfaz
    Y los datos son los de la primera vez

  @windows
  Escenario: En Windows no abre además una consola
    Dado la aplicación instalada, que nadie ha abierto
    Entonces es un programa de ventana, no de consola
