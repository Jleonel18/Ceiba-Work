# language: es
@E1-3 @E13-3
Característica: Cerrar la sesión y ver mis sesiones desde la interfaz web
  Como usuario
  quiero cerrar mi sesión, y ver y cerrar mis sesiones en cada dispositivo,
  para que nadie use mi cuenta desde un dispositivo que ya no uso.

  El menú de la persona (el avatar de la barra) lleva a «Mi cuenta» y a
  «Cerrar sesión». Mi cuenta muestra las sesiones por dispositivo
  (docs/mockups/mi-cuenta.html, D36).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "lucia.m" pertenece a "Taller Norte"

  Escenario: Cerrar sesión desde el menú lleva al inicio de sesión y la sesión deja de valer
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Cuando abre el menú de la persona
    Y elige «Cerrar sesión»
    Entonces ve la pantalla de inicio de sesión
    Y su sesión ya no vale en el servidor
    Cuando abre Mis proyectos
    Entonces ve la pantalla de inicio de sesión

  Escenario: Si el servidor no confirma el cierre, la sesión sigue abierta y se dice
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor no puede cerrar la sesión
    Cuando abre el menú de la persona
    Y elige «Cerrar sesión»
    Entonces ve el aviso de que no se pudo cerrar la sesión
    Y ve Mis proyectos de "Taller Norte"

  Escenario: Pulsar «Cerrar sesión» otra vez mientras responde no envía otro cierre
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor tarda en responder
    Cuando abre el menú de la persona
    Y elige «Cerrar sesión»
    Y elige «Cerrar sesión»
    Y llega la respuesta
    Entonces se envía una sola petición para cerrar la sesión
    Y ve la pantalla de inicio de sesión
    Y su sesión ya no vale en el servidor

  Escenario: Desde el menú se llega a Mi cuenta
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Cuando abre el menú de la persona
    Y elige «Mi cuenta»
    Entonces ve Mi cuenta de "lucia.m"

  Escenario: Mi cuenta muestra las sesiones y marca la de este navegador
    Dado que "lucia.m" tiene estas sesiones:
      | dispositivo      | estado  | este navegador |
      | Firefox · Linux  | activa  | sí             |
      | Safari · iPhone  | activa  | no             |
      | Chrome · Windows | vencida | no             |
    Cuando abre Mi cuenta
    Entonces ve estas sesiones:
      | dispositivo      | estado  | esta sesión | se puede cerrar |
      | Firefox · Linux  | activa  | sí          | no              |
      | Safari · iPhone  | activa  | no          | sí              |
      | Chrome · Windows | vencida | no          | no              |

  Escenario: Cerrar la sesión de otro dispositivo
    Dado que "lucia.m" tiene estas sesiones:
      | dispositivo     | estado | este navegador |
      | Firefox · Linux | activa | sí             |
      | Safari · iPhone | activa | no             |
    Cuando abre Mi cuenta
    Y pulsa «Cerrar» en la sesión "Safari · iPhone"
    Entonces ve el aviso de que se cerró la sesión "Safari · iPhone"
    Y la sesión "Safari · iPhone" aparece cerrada

  Escenario: Si sale de Mi cuenta y vuelve mientras se cierra una sesión, la lista se actualiza
    Dado que "lucia.m" tiene estas sesiones:
      | dispositivo     | estado | este navegador |
      | Firefox · Linux | activa | sí             |
      | Safari · iPhone | activa | no             |
    Y que el servidor tarda en responder
    Cuando abre Mi cuenta
    Y pulsa «Cerrar» en la sesión "Safari · iPhone"
    Y abre Mis proyectos
    Y abre Mi cuenta
    Y llega la respuesta
    Entonces la sesión "Safari · iPhone" aparece cerrada
    Y sigue en Mi cuenta

  Escenario: Al iniciar sesión, la interfaz da el nombre del dispositivo
    Dado que nadie ha iniciado sesión en el navegador
    Y que el navegador es "Firefox · Linux"
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Entonces la sesión nueva se llama "Firefox · Linux"

  Escenario: Si no se pudieron cargar las sesiones, se puede reintentar
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar las sesiones
    Cuando abre Mi cuenta
    Entonces ve el aviso de que no se pudieron cargar las sesiones
    Cuando pulsa «Reintentar»
    Entonces ve las sesiones de "lucia.m"
