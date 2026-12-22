# language: es
@E19-3
Característica: Errores que la persona entiende
  Como usuario
  quiero que un error me diga en mi idioma si puedo corregirlo yo (dato
  inválido, sin permiso, no existe, alguien lo cambió antes) o si es un fallo
  del sistema. Un fallo del sistema se muestra sin detalles internos y con un
  código para reportarlo.

  Cada código de error que una pantalla conoce conserva sus propias palabras
  (D30). Lo que una pantalla no conoce se explica por su categoría, que sale
  del estado HTTP de la respuesta, no del cuerpo (RFC 9457, D64):
  400, 401, 413, 422 y los 409 que no son «changed_meanwhile» son un dato
  que la persona puede corregir; 403, sin permiso; 404, no existe; 409
  «changed_meanwhile», alguien lo cambió antes; 429 y 503, un límite: hay
  que esperar; los demás 5xx, o una respuesta que no se puede leer, un fallo
  del sistema, y si la respuesta no se pudo leer, quizá se hizo, así que el
  aviso no invita a repetirlo sin comprobar; y sin respuesta, no se pudo
  llegar al servidor, que no es un fallo del sistema. El código de un fallo es el
  identificador de la petición (cabecera X-Request-Id, E19-2): va en segundo
  plano, debajo del título, y se puede copiar. Los escenarios comprueban la
  categoría y el código, no las palabras (D34): las palabras de cada idioma
  las pone la vista.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "lucia.m" pertenece a "Taller Norte"
    Y que en "Taller Norte" existe el proyecto "API" · "Pasarela de pagos"

  # La categoría sale del estado

  Esquema del escenario: Un error que la pantalla no conoce se explica por su categoría
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor responde a crear el proyecto con el estado <estado> y el error "<código>"
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Entonces ve dentro del modal el aviso de <categoría>
    Y el modal sigue abierto con lo que escribió

    Ejemplos:
      | estado | código              | categoría                    |
      | 400    | malformed_body      | un dato que puede corregir   |
      | 413    | body_too_large      | un dato que puede corregir   |
      | 422    | some_new_rule       | un dato que puede corregir   |
      | 409    | some_new_conflict   | un dato que puede corregir   |
      | 403    | not_allowed         | que no tiene permiso         |
      | 404    | organization_gone   | que eso ya no existe         |
      | 409    | changed_meanwhile   | que alguien lo cambió antes  |
      | 500    | internal            | un fallo del sistema         |
      | 502    | bad_gateway         | un fallo del sistema         |

  Escenario: Un código que la pantalla conoce conserva sus propias palabras
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor responde a crear el proyecto con el estado 422 y el error "project_key_too_short"
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Entonces ve bajo el campo «Clave» el aviso de "project_key_too_short"
    Y no ve ningún aviso dentro del modal

  # El código de un fallo del sistema

  Escenario: Un fallo del sistema lleva el identificador de la petición como código
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor responde a crear el proyecto con el estado 500, el error "internal" y el identificador "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Entonces ve dentro del modal el aviso de un fallo del sistema con el código "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"

  Escenario: El código se puede copiar
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor responde a crear el proyecto con el estado 500, el error "internal" y el identificador "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Y pulsa «Copiar código» en el aviso
    Entonces el portapapeles tiene "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"

  Escenario: Una respuesta que no se puede leer es un fallo del sistema que quizá se hizo, con su código
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor responde a crear el proyecto con el estado 502, un cuerpo que no se puede leer y el identificador "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Entonces ve dentro del modal el aviso de un fallo del sistema que quizá se hizo, con el código "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"

  Escenario: Sin identificador, el fallo del sistema se muestra sin código
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor responde a crear el proyecto con el estado 502, un cuerpo que no se puede leer y sin identificador
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Entonces ve dentro del modal el aviso de un fallo del sistema sin código

  # Sin respuesta no es un fallo del sistema

  Escenario: Sin respuesta, el aviso dice que no se pudo llegar al servidor
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos
    Y que el servidor no responde a crear el proyecto
    Cuando pulsa «Crear proyecto»
    Y escribe el nombre "Portal de clientes" y la clave "PC"
    Y pulsa «Crear proyecto» en el modal
    Entonces ve dentro del modal el aviso de que no pudo llegar al servidor

  # El inicio de sesión no dice la causa de un rechazo (D32)

  Esquema del escenario: Al entrar, solo el fallo del sistema y la falta de respuesta se separan del aviso genérico
    Dado que nadie ha iniciado sesión en el navegador
    Y que el servidor responde al inicio de sesión con el estado <estado> y el error "<código>"
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Entonces ve el aviso genérico de inicio de sesión

    Ejemplos:
      | estado | código         |
      | 400    | malformed_body |
      | 403    | not_allowed    |
      | 404    | account_gone   |

  Escenario: Al entrar, un fallo del sistema muestra su código
    Dado que nadie ha iniciado sesión en el navegador
    Y que el servidor responde al inicio de sesión con el estado 500, el error "internal" y el identificador "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Entonces ve el aviso de un fallo del sistema con el código "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"
    Y el nombre de usuario y la contraseña siguen escritos

  Escenario: Al entrar sin respuesta, el aviso dice que no se pudo llegar al servidor
    Dado que nadie ha iniciado sesión en el navegador
    Y que el servidor no responde al inicio de sesión
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Entonces ve el aviso de que no pudo llegar al servidor

  Escenario: El servidor ocupado no es un fallo del sistema
    Dado que nadie ha iniciado sesión en el navegador
    Y que el servidor responde al inicio de sesión con el estado 503 y el error "server_busy"
    Cuando abre la pantalla de inicio de sesión
    Y escribe el nombre de usuario "lucia.m" y la contraseña "correcta-larga-1"
    Y pulsa «Entrar»
    Entonces ve el aviso de servidor ocupado

  # Lo mismo en el tablero

  Escenario: Al crear una tarea, un fallo del sistema muestra su código
    Dado que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | Hecho     | hecho     |
    Y que "lucia.m" ya inició sesión en el navegador
    Y que el servidor responde a la siguiente creación de una tarea con el estado 500, el error "internal" y el identificador "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces el modal de la tarea avisa de un fallo del sistema con el código "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"

  Escenario: Si la respuesta a crear una tarea no se puede leer, avisa de que quizá se creó y no la reenvía
    Dado que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | Hecho     | hecho     |
    Y que "lucia.m" ya inició sesión en el navegador
    Y que el servidor responde a la siguiente creación de una tarea con el estado 201, un cuerpo que no se puede leer y el identificador "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"
    Cuando abre el proyecto "PC"
    Y pulsa «Nueva tarea»
    Y escribe el título "Publicar la aplicación"
    Y pulsa «Crear» en el modal de la tarea
    Entonces el modal de la tarea avisa de que quizá se creó, con el código "0193b8a2f1c47e3a9d2b5c6e8f0a1b2c"
    Y se envió una sola petición para crear una tarea
