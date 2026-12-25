# language: es
@E4-6
Característica: Adjuntar archivos a una tarea
  Como miembro del proyecto
  quiero adjuntar archivos y ver una vista previa de las imágenes.

  Adjuntar y quitar piden `WriteIssues`, que tienen el admin y el miembro del
  proyecto y no quien solo lee (D26); ver y descargar piden `ViewProject`. Al
  guardar se mira además la copia de los escritores (D46), como al comentar.

  Un archivo lleva el nombre que tenía, pesa como mucho 10 MiB y una tarea
  tiene como mucho 20 (D82). Qué tipo de archivo es lo dice su contenido, no
  su nombre ni quien lo sube: solo PNG, JPEG, GIF y WebP tienen vista previa.

  Quien opera el servidor decide cuánto pesan como mucho todos los archivos de
  una organización, para que nadie llene el disco de las demás. Cuentan
  también los de las tareas eliminadas, que siguen guardados (D48).

  Quitar un archivo borra su contenido para siempre; el historial recuerda
  quién lo adjuntó y quién lo quitó. Adjuntar no sube la revisión de la tarea.

  Antecedentes:
    Dado que "marta" creó el proyecto "PC" con la plantilla Scrum en español
    Y que "luis" es miembro del proyecto "PC"
    Y que "sara" es solo lectura del proyecto "PC"
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Publicar la aplicación"

  Escenario: Un miembro adjunta un archivo y queda guardado
    Cuando "luis" adjunta a la tarea "PC-1" el archivo "notas.txt" con el contenido "Hola"
    Entonces la tarea "PC-1" tiene estos archivos:
      | nombre    | tamaño | vista previa | quién |
      | notas.txt | 4      | no           | luis  |
    Y la tarea "PC-1" está en la revisión 1
    Y se emite el evento "AttachmentAdded" por "luis" para la tarea "PC-1"

  Esquema del escenario: El contenido dice si es una imagen
    Cuando "luis" adjunta a la tarea "PC-1" el archivo "<nombre>" con un contenido de tipo <contenido>
    Entonces el archivo "<nombre>" de la tarea "PC-1" es de tipo "<tipo>" y <vista> vista previa

    Ejemplos:
      | nombre       | contenido | tipo                     | vista    |
      | captura.png  | PNG       | image/png                | tiene    |
      | foto.jpg     | JPEG      | image/jpeg               | tiene    |
      | demo.gif     | GIF       | image/gif                | tiene    |
      | logo.webp    | WebP      | image/webp               | tiene    |
      | sin-nombre   | PNG       | image/png                | tiene    |
      # Un SVG puede llevar código: se descarga, nunca se muestra.
      | dibujo.svg   | SVG       | application/octet-stream | no tiene |
      | trampa.png   | HTML      | application/octet-stream | no tiene |

  Escenario: Quien solo lee ve los archivos y los descarga
    Dado que "luis" adjuntó a la tarea "PC-1" el archivo "notas.txt" con el contenido "Hola"
    Cuando "sara" descarga el archivo "notas.txt" de la tarea "PC-1"
    Entonces recibe el contenido "Hola"

  Escenario: Los archivos se ven del más viejo al más nuevo
    Dado que "luis" adjuntó a la tarea "PC-1" el archivo "uno.txt" con el contenido "1"
    Y que el reloj avanza un segundo
    Y que "marta" adjuntó a la tarea "PC-1" el archivo "dos.txt" con el contenido "22"
    Entonces la tarea "PC-1" tiene estos archivos:
      | nombre  | tamaño | vista previa | quién |
      | uno.txt | 1      | no           | luis  |
      | dos.txt | 2      | no           | marta |

  Escenario: Dos archivos con el mismo nombre no se pisan
    Dado que "luis" adjuntó a la tarea "PC-1" el archivo "notas.txt" con el contenido "1"
    Cuando "luis" adjunta a la tarea "PC-1" el archivo "notas.txt" con el contenido "22"
    Entonces la tarea "PC-1" tiene 2 archivos

  Escenario: Quien solo lee no adjunta
    Cuando "sara" adjunta a la tarea "PC-1" el archivo "notas.txt" con el contenido "Hola"
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-1" tiene 0 archivos

  Escenario: Quien no es miembro no encuentra el proyecto
    Dado que "pedro" no es miembro del proyecto "PC"
    Cuando "pedro" adjunta a la tarea "PC-1" el archivo "notas.txt" con el contenido "Hola"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Quien pierde el permiso mientras adjunta no guarda el archivo
    Dado que "marta" le quita a "luis" el permiso de escribir en el proyecto "PC" justo después de que se le pregunte
    Y que la copia de issues ya sabe que "luis" no puede escribir en el proyecto "PC"
    Cuando "luis" adjunta a la tarea "PC-1" el archivo "notas.txt" con el contenido "Hola"
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-1" tiene 0 archivos

  Esquema del escenario: Un nombre que no sirve se rechaza
    Cuando "luis" adjunta a la tarea "PC-1" un archivo con el nombre <nombre>
    Entonces la operación se rechaza porque el nombre del archivo <motivo>
    Y la tarea "PC-1" tiene 0 archivos

    Ejemplos:
      | nombre                             | motivo                    |
      | de solo espacios                   | falta                     |
      | de 256 caracteres                  | es demasiado largo        |
      | con una barra                      | tiene algo que no se admite |
      | con un salto de línea              | tiene algo que no se admite |
      # "fotogpj.exe" con el final al revés se lee "fotoexe.jpg".
      | con texto que se lee al revés      | tiene algo que no se admite |

  Escenario: Un archivo vacío se rechaza
    Cuando "luis" adjunta a la tarea "PC-1" el archivo "nada.txt" con el contenido ""
    Entonces la operación se rechaza porque el archivo está vacío

  Escenario: Un archivo de 10 MiB cabe y uno mayor no
    Cuando "luis" adjunta a la tarea "PC-1" un archivo de 10485760 bytes
    Entonces la tarea "PC-1" tiene 1 archivos
    Cuando "luis" adjunta a la tarea "PC-1" un archivo de 10485761 bytes
    Entonces la operación se rechaza porque el archivo es demasiado grande
    Y la tarea "PC-1" tiene 1 archivos

  Escenario: Una tarea no admite más de 20 archivos
    Dado que la tarea "PC-1" ya tiene 20 archivos de "luis"
    Cuando "luis" adjunta a la tarea "PC-1" el archivo "otro.txt" con el contenido "Hola"
    Entonces la operación se rechaza porque la tarea ya tiene el máximo de archivos
    Y la tarea "PC-1" tiene 20 archivos

  Escenario: Los archivos de una organización no pesan más de lo que se le deja
    Dado que los archivos de cada organización pesan como mucho 10 bytes
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Escribir las notas"
    Y que "luis" adjuntó a la tarea "PC-1" el archivo "uno.txt" con el contenido "123456"
    Cuando "luis" adjunta a la tarea "PC-2" el archivo "dos.txt" con el contenido "12345"
    Entonces la operación se rechaza porque la organización no tiene sitio para más archivos
    Y la tarea "PC-2" tiene 0 archivos
    Cuando "luis" adjunta a la tarea "PC-2" el archivo "tres.txt" con el contenido "1234"
    Entonces la tarea "PC-2" tiene 1 archivos

  Escenario: Quitar un archivo deja sitio en la organización
    Dado que los archivos de cada organización pesan como mucho 10 bytes
    Y que "luis" adjuntó a la tarea "PC-1" el archivo "uno.txt" con el contenido "1234567890"
    Y que "luis" quitó el archivo "uno.txt" de la tarea "PC-1"
    Cuando "luis" adjunta a la tarea "PC-1" el archivo "dos.txt" con el contenido "1234567890"
    Entonces la tarea "PC-1" tiene 1 archivos

  Escenario: Los archivos de una tarea eliminada siguen ocupando sitio
    Dado que los archivos de cada organización pesan como mucho 10 bytes
    Y que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Escribir las notas"
    Y que "luis" adjuntó a la tarea "PC-1" el archivo "uno.txt" con el contenido "1234567890"
    Cuando "luis" elimina la tarea "PC-1"
    Y "luis" adjunta a la tarea "PC-2" el archivo "dos.txt" con el contenido "1"
    Entonces la operación se rechaza porque la organización no tiene sitio para más archivos

  Escenario: Cualquiera que escribe en el proyecto quita un archivo
    Dado que "luis" adjuntó a la tarea "PC-1" el archivo "claves.txt" con el contenido "Hola"
    Cuando "marta" quita el archivo "claves.txt" de la tarea "PC-1"
    Entonces la tarea "PC-1" tiene 0 archivos
    Y del archivo "claves.txt" no queda contenido
    Y se emite el evento "AttachmentRemoved" por "marta" para la tarea "PC-1"

  Escenario: Quien solo lee no quita archivos
    Dado que "luis" adjuntó a la tarea "PC-1" el archivo "notas.txt" con el contenido "Hola"
    Cuando "sara" quita el archivo "notas.txt" de la tarea "PC-1"
    Entonces la operación se rechaza porque no tiene permiso
    Y la tarea "PC-1" tiene 1 archivos

  Escenario: Un archivo ya quitado no se encuentra
    Dado que "luis" adjuntó a la tarea "PC-1" el archivo "notas.txt" con el contenido "Hola"
    Y que "luis" quitó el archivo "notas.txt" de la tarea "PC-1"
    Cuando "marta" quita el archivo "notas.txt" de la tarea "PC-1"
    Entonces la operación se rechaza porque el archivo no se encuentra
    Cuando "marta" descarga el archivo "notas.txt" de la tarea "PC-1"
    Entonces la operación se rechaza porque el archivo no se encuentra

  Escenario: Un archivo de otra tarea no se encuentra
    Dado que "luis" creó en el proyecto "PC" una tarea de tipo tarea con el título "Escribir las notas"
    Y que "luis" adjuntó a la tarea "PC-1" el archivo "notas.txt" con el contenido "Hola"
    Cuando "luis" descarga de la tarea "PC-2" el archivo "notas.txt" que es de otra
    Entonces la operación se rechaza porque el archivo no se encuentra

  Escenario: Los archivos de una tarea eliminada no se ven
    Dado que "luis" adjuntó a la tarea "PC-1" el archivo "notas.txt" con el contenido "Hola"
    Cuando "luis" elimina la tarea "PC-1"
    Y "marta" descarga el archivo "notas.txt" de la tarea "PC-1"
    Entonces la operación se rechaza porque la tarea no se encuentra
    Cuando "marta" adjunta a la tarea "PC-1" el archivo "otro.txt" con el contenido "Hola"
    Entonces la operación se rechaza porque la tarea no se encuentra

  Escenario: El historial dice qué se adjuntó y qué se quitó
    Dado que "luis" adjuntó a la tarea "PC-1" el archivo "notas.txt" con el contenido "Hola"
    Y que el reloj avanza un segundo
    Y que "marta" quitó el archivo "notas.txt" de la tarea "PC-1"
    Entonces el historial de archivos de la tarea "PC-1" es:
      | quién | qué               | archivo   |
      | luis  | AttachmentAdded   | notas.txt |
      | marta | AttachmentRemoved | notas.txt |
