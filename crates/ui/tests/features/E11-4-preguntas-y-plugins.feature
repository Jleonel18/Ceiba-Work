# language: es
@E11-4
Característica: Las preguntas para empezar y la página «Plugins»
  Como quien instala o despliega Ceiba
  quiero que al empezar me pregunte si es para mí o para mi equipo y qué plugins quiero
  para llevar solo lo que voy a usar, y poder cambiarlo después.

  Primero una pregunta, luego la lista de plugins y al final los datos de
  siempre (D71). La elección se guarda al entrar por primera vez.

  # --- Al empezar, en un servidor ---

  Escenario: Un equipo ve los avisos ya marcados y su elección queda guardada
    Dado un servidor sin organización
    Cuando abre Mis proyectos
    Entonces ve la pregunta de cómo usará Ceiba
    Cuando responde «En equipo»
    Entonces ve los plugins "notifications, email, github, mcp, ai" con "notifications" marcado
    Cuando marca el plugin "github"
    Y sigue con los datos
    Entonces ve la pantalla para fundar la organización
    Cuando escribe la organización "Taller Norte", el nombre de usuario "lucia.m", el correo "lucia@tallernorte.mx" y la contraseña "Ceiba-2026!"
    Y pulsa «Crear la organización»
    Entonces ve Mis proyectos
    Y el servidor guarda el uso "team" con los plugins "notifications, github"

  Escenario: Para uno solo no se ofrecen los de equipo ni hay nada marcado
    Dado un servidor sin organización
    Cuando abre Mis proyectos
    Y responde «Solo para mí»
    Entonces ve los plugins "github, mcp, ai" sin ninguno marcado
    Cuando sigue con los datos
    Y escribe la organización "Mi taller", el nombre de usuario "ana", el correo "ana@ejemplo.mx" y la contraseña "Ceiba-2026!"
    Y pulsa «Crear la organización»
    Entonces el servidor guarda el uso "personal" sin plugins

  Escenario: Marcar el correo marca los avisos, que necesita
    Dado un servidor sin organización
    Cuando abre Mis proyectos
    Y responde «En equipo»
    Y quita el plugin "notifications"
    Y marca el plugin "email"
    Entonces ve los plugins "notifications, email, github, mcp, ai" con "notifications, email" marcado
    Cuando quita el plugin "notifications"
    Entonces ve los plugins "notifications, email, github, mcp, ai" sin ninguno marcado

  Escenario: Se puede volver atrás sin perder lo respondido ni lo escrito
    Dado un servidor sin organización
    Cuando abre Mis proyectos
    Y responde «En equipo»
    Y marca el plugin "ai"
    Y sigue con los datos
    Y escribe la organización "Taller Norte", el nombre de usuario "lucia.m", el correo "lucia@tallernorte.mx" y la contraseña "Ceiba-2026!"
    Y vuelve atrás
    Entonces ve los plugins "notifications, email, github, mcp, ai" con "notifications, ai" marcado
    Cuando sigue con los datos
    Entonces lo escrito sigue en el formulario
    Cuando vuelve atrás
    Y vuelve atrás
    Entonces ve la pregunta de cómo usará Ceiba

  Escenario: Si no se puede leer la lista de plugins, se reintenta o se sigue sin elegir
    Dado un servidor sin organización
    Y que el servidor falla una vez al dar el catálogo de plugins
    Cuando abre Mis proyectos
    Y responde «En equipo»
    Entonces ve que no se pudo leer la lista de plugins
    Cuando reintenta leer los plugins
    Entonces ve los plugins "notifications, email, github, mcp, ai" con "notifications" marcado

  Escenario: Si la elección no se guarda, se entra igual y se dice
    Dado un servidor sin organización
    Y que el servidor falla una vez al guardar los plugins
    Cuando abre Mis proyectos
    Y responde «En equipo»
    Y sigue con los datos
    Y escribe la organización "Taller Norte", el nombre de usuario "lucia.m", el correo "lucia@tallernorte.mx" y la contraseña "Ceiba-2026!"
    Y pulsa «Crear la organización»
    Entonces ve Mis proyectos
    Y ve el aviso de que los plugins no se guardaron
    Cuando abre la página Plugins
    Entonces ya no ve el aviso de que los plugins no se guardaron

  Escenario: Si otra persona fundó mientras tanto, lo respondido no se guarda
    Dado un servidor sin organización
    Y que el servidor responde a fundar la organización con el error "registration_closed"
    Cuando abre Mis proyectos
    Y responde «En equipo»
    Y sigue con los datos
    Y escribe la organización "Taller Norte", el nombre de usuario "lucia.m", el correo "lucia@tallernorte.mx" y la contraseña "Ceiba-2026!"
    Y pulsa «Crear la organización»
    Entonces ve el aviso de que el servidor ya tiene organización
    Y no se envía ninguna elección de plugins

  # --- Al empezar, en el escritorio ---

  @E13-1
  Escenario: En el escritorio, para uno solo, la elección queda guardada
    Dado un escritorio en modo local sin abrir
    Cuando abre Mis proyectos
    Entonces ve la pregunta de cómo usará Ceiba
    Cuando responde «Solo para mí»
    Y marca el plugin "ai"
    Y sigue con los datos
    Entonces ve la pantalla del primer arranque
    Cuando escribe la organización "Mi taller" y el usuario "ana" en el primer arranque
    Y pulsa «Empezar»
    Entonces ve Mis proyectos
    Y el servidor guarda el uso "personal" con los plugins "ai"

  @E13-1
  Escenario: En el escritorio, un equipo necesita un servidor y se puede seguir para uno
    Dado un escritorio en modo local sin abrir
    Cuando abre Mis proyectos
    Y responde «En equipo»
    Entonces ve que un equipo necesita su propio servidor
    Cuando vuelve atrás
    Entonces ve la pregunta de cómo usará Ceiba
    Cuando responde «Solo para mí»
    Entonces ve los plugins "github, ai" sin ninguno marcado

  # --- La página «Plugins» ---

  Escenario: Quien administra ve su elección y la cambia
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Y que la organización eligió el uso "team" con los plugins "notifications"
    Cuando abre la página Plugins
    Entonces ve los plugins "notifications, email, github, mcp, ai" con "notifications" marcado
    Y no hay cambios que guardar
    Cuando marca el plugin "email"
    Y guarda los plugins
    Entonces ve el aviso de que los plugins se guardaron
    Y el servidor guarda el uso "team" con los plugins "notifications, email"
    Y no hay cambios que guardar

  @E14-7
  Escenario: Con «Conectar por MCP» guardado, la página lleva a donde se conecta
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Y que la organización eligió el uso "team" con los plugins "notifications"
    Cuando abre la página Plugins
    Y marca el plugin "mcp"
    Entonces no ve el enlace para conectar su asistente
    Cuando guarda los plugins
    Entonces ve el enlace para conectar su asistente
    Cuando pulsa el enlace para conectar su asistente
    Entonces está en Mi cuenta, en la sección para conectar un asistente
    Cuando abre Mis proyectos
    Y abre Mi cuenta
    Entonces ve Mi cuenta desde el principio

  Escenario: Una organización de antes no se interrumpe y elige cuando quiera
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Cuando abre Mis proyectos
    Entonces ve Mis proyectos
    Cuando abre la página Plugins
    Entonces ve la página Plugins sin nada elegido
    Cuando responde «En equipo»
    Y guarda los plugins
    Entonces el servidor guarda el uso "team" con los plugins "notifications"

  Escenario: Pasar a uso personal quita los plugins de equipo
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Y que la organización eligió el uso "team" con los plugins "notifications, github"
    Cuando abre la página Plugins
    Y responde «Solo para mí»
    Entonces ve los plugins "github, mcp, ai" con "github" marcado

  Escenario: Si alguien la cambió mientras tanto, se ve lo que hay ahora
    Dado la organización "Taller Norte"
    Y que "lucia.m" es owner y ya inició sesión en el navegador
    Y que la organización eligió el uso "team" con los plugins "notifications"
    Cuando abre la página Plugins
    Y marca el plugin "ai"
    Y otra persona elige el uso "team" con los plugins "github"
    Y guarda los plugins
    Entonces ve el aviso de que los plugins cambiaron mientras tanto
    Y ve los plugins "notifications, email, github, mcp, ai" con "github" marcado

  Escenario: Un miembro no tiene página Plugins
    Dado la organización "Taller Norte"
    Y que "marco" es miembro y ya inició sesión en el navegador
    Cuando abre la página Plugins
    Entonces ve Mis proyectos

  @E13-1
  Escenario: En el escritorio la página es siempre para uno solo
    Dado un escritorio en modo local abierto como "ana"
    Cuando abre la página Plugins
    Entonces ve los plugins "github, ai" sin ninguno marcado
    Cuando marca el plugin "github"
    Y guarda los plugins
    Entonces el servidor guarda el uso "personal" con los plugins "github"
