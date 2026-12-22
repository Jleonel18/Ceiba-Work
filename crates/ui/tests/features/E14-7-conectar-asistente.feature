# language: es
@E1-12 @E14-7
Característica: Conectar un asistente de IA desde Mi cuenta
  Como miembro
  quiero crear en Mi cuenta un token para mi asistente y ver cómo conectarlo
  para no tener que buscar instrucciones ni dar mi contraseña.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "lucia.m" pertenece a "Taller Norte"
    Y que "lucia.m" ya inició sesión en el navegador

  Escenario: Sin el plugin, Mi cuenta no habla de asistentes
    Cuando abre Mi cuenta
    Entonces no ve la sección para conectar un asistente

  Escenario: Al crear un token se ve cómo conectar el asistente
    Dado que la organización usa el plugin "mcp"
    Cuando abre Mi cuenta
    Entonces ve la sección para conectar un asistente sin ningún token
    Cuando escribe el nombre de token "Claude Code"
    Y elige que el asistente también haga cambios
    Y pulsa «Crear token»
    Entonces ve el token nuevo con el comando para conectarlo
    Y ve los tokens "Claude Code write active"
    Y el nombre del token queda vacío
    Cuando copia el comando
    Entonces el portapapeles tiene el comando con el token

  Escenario: Si no se dice otra cosa, el asistente solo lee
    Dado que la organización usa el plugin "mcp"
    Cuando abre Mi cuenta
    Y escribe el nombre de token "Claude Code"
    Y pulsa «Crear token»
    Entonces ve los tokens "Claude Code read active"

  Escenario: El token no se vuelve a ver
    Dado que la organización usa el plugin "mcp"
    Cuando abre Mi cuenta
    Y escribe el nombre de token "Claude Code"
    Y pulsa «Crear token»
    Y abre Mis proyectos
    Y abre Mi cuenta
    Entonces ve los tokens "Claude Code read active"
    Y no ve ningún token nuevo

  Escenario: Falta el nombre
    Dado que la organización usa el plugin "mcp"
    Cuando abre Mi cuenta
    Y pulsa «Crear token»
    Entonces ve que falta el nombre del token
    Y no se pide ningún token
    Cuando escribe el nombre de token "C"
    Entonces no ve ningún error en el nombre del token

  Escenario: El servidor rechaza el nombre
    Dado que la organización usa el plugin "mcp"
    Cuando abre Mi cuenta
    Y escribe un nombre de token de 61 caracteres
    Y pulsa «Crear token»
    Entonces ve que el nombre del token no vale

  Escenario: Revocar un token
    Dado que la organización usa el plugin "mcp"
    Cuando abre Mi cuenta
    Y escribe el nombre de token "Claude Code"
    Y pulsa «Crear token»
    Y revoca el token "Claude Code"
    Entonces ve el aviso de que "Claude Code" ya no entra
    Y ve los tokens "Claude Code read revoked"
    Y no ve ningún token nuevo

  Escenario: Al cambiar la contraseña los tokens dejan de valer y se ve
    Dado que la organización usa el plugin "mcp"
    Cuando abre Mi cuenta
    Y escribe el nombre de token "Claude Code"
    Y pulsa «Crear token»
    Y cambia la contraseña de "correcta-larga-1" a "Otra-larga-22"
    Entonces ve los tokens "Claude Code read password_changed"
    Y no ve ningún token nuevo

  Escenario: Si no se pudieron cargar los tokens, se puede reintentar
    Dado que la organización usa el plugin "mcp"
    Y que el servidor falla una vez al dar los tokens
    Cuando abre Mi cuenta
    Entonces ve el aviso de que no se pudieron cargar los tokens
    Cuando pulsa «Reintentar»
    Entonces ve la sección para conectar un asistente sin ningún token
