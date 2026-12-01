# language: es
@E13-5 @E13-3
Característica: La interfaz en español o en inglés
  Como usuario
  quiero la interfaz en español o en inglés
  para trabajar en el idioma que entiendo mejor.

  La primera vez, la interfaz usa el idioma del navegador: el primero de los
  que prefiere que sea español o inglés, y si no prefiere ninguno, español.
  Lo que la persona elige con el selector lo recuerda este navegador, no la
  cuenta, así que vale también antes de entrar (D35). Los escenarios
  comprueban en qué idioma está la interfaz, no sus palabras (D34): las
  palabras de cada idioma las pone la vista.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "lucia.m" pertenece a "Taller Norte"

  # El idioma al arrancar

  Esquema del escenario: La primera vez se usa el idioma del navegador
    Dado que nadie ha iniciado sesión en el navegador
    Y que el navegador prefiere los idiomas "<preferidos>"
    Cuando abre la pantalla de inicio de sesión
    Entonces la interfaz está en <idioma>

    Ejemplos:
      | preferidos   | idioma  |
      | es-MX, es    | español |
      | en-US, en    | inglés  |
      | en-GB        | inglés  |
      | fr-FR, en-US | inglés  |
      | de-DE, es    | español |
      | fr-FR        | español |
      | ES           | español |
      | EN-us        | inglés  |
      | en-US, es-MX | inglés  |
      | es-MX, en-US | español |

  Escenario: Si el navegador no dice ningún idioma, la interfaz está en español
    Dado que nadie ha iniciado sesión en el navegador
    Y que el navegador no dice qué idiomas prefiere
    Cuando abre la pantalla de inicio de sesión
    Entonces la interfaz está en español

  Escenario: El idioma elegido antes en este navegador manda sobre el del navegador
    Dado que nadie ha iniciado sesión en el navegador
    Y que el navegador prefiere los idiomas "es-MX, es"
    Y que en este navegador se eligió antes el inglés
    Cuando abre la pantalla de inicio de sesión
    Entonces la interfaz está en inglés

  Escenario: Si el navegador no puede guardar nada, se usa su idioma
    Dado que nadie ha iniciado sesión en el navegador
    Y que el navegador prefiere los idiomas "en-US"
    Y que el almacenamiento del navegador no funciona
    Cuando abre la pantalla de inicio de sesión
    Entonces la interfaz está en inglés

  # Cambiar de idioma

  Escenario: Cambiar el idioma en el inicio de sesión conserva lo escrito
    Dado que nadie ha iniciado sesión en el navegador
    Y que el navegador prefiere los idiomas "es-MX"
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y elige el idioma inglés
    Entonces la interfaz está en inglés
    Y sigue en la pantalla de inicio de sesión
    Y el nombre de usuario y la contraseña siguen escritos
    Y no se envía ninguna petición al servidor al cambiar de idioma

  Escenario: Cambiar el idioma conserva el aviso que se ve
    Dado que nadie ha iniciado sesión en el navegador
    Y que el servidor responde al inicio de sesión con el error "server_busy"
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Y elige el idioma inglés
    Entonces ve el aviso de servidor ocupado
    Y la interfaz está en inglés

  Escenario: El idioma elegido se recuerda al volver a abrir la interfaz
    Dado que nadie ha iniciado sesión en el navegador
    Y que el navegador prefiere los idiomas "es-MX"
    Cuando abre la pantalla de inicio de sesión
    Y elige el idioma inglés
    Y vuelve a abrir la interfaz en este navegador
    Entonces la interfaz está en inglés

  Escenario: Se puede volver al español
    Dado que nadie ha iniciado sesión en el navegador
    Y que el navegador prefiere los idiomas "en-US"
    Cuando abre la pantalla de inicio de sesión
    Y elige el idioma español
    Y vuelve a abrir la interfaz en este navegador
    Entonces la interfaz está en español

  Escenario: Elegir el idioma que ya está no cambia nada
    Dado que nadie ha iniciado sesión en el navegador
    Y que el navegador prefiere los idiomas "es-MX"
    Cuando abre la pantalla de inicio de sesión
    Y elige el idioma español
    Entonces la interfaz está en español
    Y el navegador no guardó ningún idioma

  Escenario: Cambiar el idioma en Mis proyectos conserva el filtro y el modal abierto
    Dado que en "Taller Norte" existen estos proyectos:
      | clave | nombre             | papel de lucia.m |
      | PC    | Portal de clientes | admin            |
      | INF   | Infraestructura    | miembro          |
    Y que "lucia.m" ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Y elige el filtro «Miembro»
    Y pulsa «Unirme con un código»
    Y escribe el código del proyecto "K7PM-XQ4R-9WTD"
    Y elige el idioma inglés
    Entonces la interfaz está en inglés
    Y ve el modal para unirse a un proyecto con su código
    Y el modal sigue abierto con el código escrito
    Y el filtro «Miembro» sigue elegido
    Y no se envía ninguna petición al servidor al cambiar de idioma

  Escenario: Cambiar el idioma no cambia la dirección
    Dado que en "Taller Norte" existen estos proyectos:
      | clave | nombre             | papel de lucia.m |
      | PC    | Portal de clientes | admin            |
    Y que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto el proyecto "PC"
    Cuando elige el idioma inglés
    Entonces la interfaz está en inglés
    Y ve el proyecto "PC" · "Portal de clientes"
    Y la dirección es la del proyecto "PC"

  Escenario: El idioma no se pierde al cerrarse la sesión
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el navegador prefiere los idiomas "es-MX"
    Cuando abre Mis proyectos
    Y elige el idioma inglés
    Y su sesión vence mientras usa la interfaz
    Y vuelve a Mis proyectos
    Entonces ve la pantalla de inicio de sesión
    Y la interfaz está en inglés
