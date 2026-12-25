# language: es
@E4-6 @E13-3
Característica: Adjuntar archivos desde el navegador
  Como miembro del proyecto
  quiero adjuntar archivos y ver una vista previa de las imágenes.

  Las rutas cuelgan de la tarea (D82): `POST …/issues/{issue}/attachments?name=…`
  con el propio archivo como cuerpo, `GET` sobre la misma dirección para verlos,
  y `GET` y `DELETE …/attachments/{adjunto}`. Una imagen se muestra; lo demás se
  descarga. Ninguna respuesta deja que el navegador ejecute algo del archivo.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-24T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"

  Escenario: Una imagen se adjunta y se muestra
    Cuando "sara" adjunta a la tarea "APP-1" del proyecto "APP" el archivo "mi captura.gif" con el contenido "GIF89a..."
    Entonces el servidor responde 201
    Y la respuesta no se puede guardar en caché
    Y el archivo de la respuesta es de "sara", se llama "mi captura.gif", es "image/gif", pesa 9 y es una imagen
    Cuando "luis" pide el archivo "mi captura.gif" del proyecto "APP"
    Entonces el servidor responde 200
    Y recibe el contenido "GIF89a..." de tipo "image/gif"
    Y el navegador lo muestra con el nombre "mi%20captura.gif"
    Y el navegador no adivina otro tipo ni ejecuta nada
    Y la respuesta no se puede guardar en caché

  Escenario: Lo que no es una imagen se descarga, se llame como se llame
    Dado que "sara" adjuntó a la tarea "APP-1" del proyecto "APP" el archivo "año.png" con el contenido "<script>alert(1)</script>"
    Cuando "luis" pide el archivo "año.png" del proyecto "APP"
    Entonces el servidor responde 200
    Y recibe el contenido "<script>alert(1)</script>" de tipo "application/octet-stream"
    Y el navegador lo descarga con el nombre "a%C3%B1o.png"
    Y el navegador no adivina otro tipo ni ejecuta nada

  Escenario: Una imagen también se puede descargar
    Dado que "sara" adjuntó a la tarea "APP-1" del proyecto "APP" el archivo "logo.gif" con el contenido "GIF89a..."
    Cuando "luis" descarga el archivo "logo.gif" del proyecto "APP"
    Entonces el servidor responde 200
    Y el navegador lo descarga con el nombre "logo.gif"

  Escenario: Los archivos se ven y se quitan
    Dado que "sara" adjuntó a la tarea "APP-1" del proyecto "APP" el archivo "notas.txt" con el contenido "Hola"
    Cuando "luis" consulta los archivos de la tarea "APP-1" del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae los archivos "notas.txt"
    Cuando "luis" quita el archivo "notas.txt" del proyecto "APP"
    Entonces el servidor responde 204
    Cuando "luis" consulta los archivos de la tarea "APP-1" del proyecto "APP"
    Entonces la respuesta trae los archivos ""
    Cuando "luis" pide el archivo "notas.txt" del proyecto "APP"
    Entonces el servidor responde 404 con el error "attachment_not_found"
    Cuando "luis" quita el archivo "notas.txt" del proyecto "APP"
    Entonces el servidor responde 404 con el error "attachment_not_found"

  Escenario: El historial dice qué archivo se adjuntó y cuál se quitó
    Dado que "sara" adjuntó a la tarea "APP-1" del proyecto "APP" el archivo "notas.txt" con el contenido "Hola"
    Y que el reloj avanza un segundo
    Cuando "luis" quita el archivo "notas.txt" del proyecto "APP"
    Entonces el historial de la tarea "APP-1" del proyecto "APP" dice "attached notas.txt, detached notas.txt" para "sara"

  Esquema del escenario: Un archivo que no sirve se rechaza
    Cuando "sara" adjunta a la tarea "APP-1" del proyecto "APP" con la consulta "<consulta>" un contenido de <bytes> bytes
    Entonces el servidor responde <estado> con el error "<código>"

    Ejemplos:
      | consulta        | bytes    | estado | código                   |
      | name=%20        | 4        | 422    | attachment_name_missing  |
      | name=a%2Fb      | 4        | 422    | attachment_name_invalid  |
      | name=a.txt      | 0        | 422    | attachment_empty         |
      | name=a.txt      | 10485761 | 413    | payload_too_large        |
      | nombre=a.txt    | 4        | 400    | malformed_request        |

  Escenario: Un nombre demasiado largo se rechaza
    Cuando "sara" adjunta a la tarea "APP-1" del proyecto "APP" un archivo con un nombre de 256 caracteres
    Entonces el servidor responde 422 con el error "attachment_name_too_long"

  Escenario: Un archivo de 10 MiB cabe
    Cuando "sara" adjunta a la tarea "APP-1" del proyecto "APP" con la consulta "name=a.bin" un contenido de 10485760 bytes
    Entonces el servidor responde 201

  Escenario: Una tarea tiene como mucho 20 archivos
    Dado que "sara" adjuntó 20 archivos a la tarea "APP-1" del proyecto "APP"
    Cuando "sara" adjunta a la tarea "APP-1" del proyecto "APP" el archivo "otro.txt" con el contenido "Hola"
    Entonces el servidor responde 409 con el error "too_many_attachments"

  Escenario: Los archivos de una organización no pesan más de lo que deja el servidor
    Dado que el servidor deja 10 bytes para los archivos de cada organización
    Y que "sara" adjuntó a la tarea "APP-1" del proyecto "APP" el archivo "uno.txt" con el contenido "123456"
    Cuando "sara" adjunta a la tarea "APP-1" del proyecto "APP" el archivo "dos.txt" con el contenido "12345"
    Entonces el servidor responde 409 con el error "organization_attachments_full"

  Escenario: Quien solo lee descarga, pero ni adjunta ni quita
    Dado que "luis" adjuntó a la tarea "APP-1" del proyecto "APP" el archivo "notas.txt" con el contenido "Hola"
    Y que "luis" cambió el papel de "sara" en el proyecto "APP" a "read_only"
    Cuando "sara" pide el archivo "notas.txt" del proyecto "APP"
    Entonces el servidor responde 200
    Cuando "sara" adjunta a la tarea "APP-1" del proyecto "APP" el archivo "otro.txt" con el contenido "Hola"
    Entonces el servidor responde 403 con el error "not_allowed"
    Cuando "sara" quita el archivo "notas.txt" del proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Quien no es miembro no encuentra el proyecto
    Dado que "sara" adjuntó a la tarea "APP-1" del proyecto "APP" el archivo "notas.txt" con el contenido "Hola"
    Cuando "ana" pide el archivo "notas.txt" del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"

  Escenario: Sin sesión no se descarga nada
    Dado que "sara" adjuntó a la tarea "APP-1" del proyecto "APP" el archivo "notas.txt" con el contenido "Hola"
    Cuando alguien sin sesión pide el archivo "notas.txt" del proyecto "APP"
    Entonces el servidor responde 401 con el error "invalid_session"
