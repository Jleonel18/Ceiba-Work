# language: es
@E4-6 @E13-3
Característica: Adjuntar archivos a una tarea desde su panel
  Como miembro del proyecto
  quiero adjuntar archivos y ver una vista previa de las imágenes.

  En el panel de la tarea hay una sección «Adjuntos» (D82): cada archivo con su
  nombre, su tamaño, quién lo subió y un enlace para descargarlo, y una vista
  previa si es una imagen. Quien puede escribir también adjunta y quita, y quitar
  pide confirmación. Un archivo que no cabe se rechaza sin enviarlo. Sin
  respuesta, avisa de que no sabe si se guardó, relee la lista y no reenvía solo.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que en "Taller Norte" están estas personas:
      | usuario | papel   |
      | lucia.m | owner   |
      | pedro.r | miembro |
      | sofia.g | miembro |
    Y que en "Taller Norte" existe el proyecto "PC" · "Portal de clientes" con estos miembros:
      | usuario | papel en el proyecto |
      | lucia.m | admin                |
      | pedro.r | miembro              |
      | sofia.g | solo lectura         |
    Y que el flujo del proyecto "PC" tiene estas columnas:
      | estado    | grupo     |
      | Por hacer | por hacer |
      | En curso  | en curso  |
      | Hecho     | hecho     |
    Y que el estado hecho por defecto del proyecto "PC" es "Hecho"
    Y que el proyecto "PC" tiene estas tareas:
      | clave | tipo  | título                 | estado    | padre |
      | PC-1  | tarea | Publicar la aplicación | Por hacer |       |
      | PC-2  | tarea | Elegir pasarela        | Por hacer |       |
    Y que "lucia.m" adjuntó "captura.png" a la tarea "PC-1"

  Escenario: Al abrir la tarea se ven sus archivos
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces el panel muestra los archivos "captura.png de lucia.m"
    Y el archivo "captura.png" tiene vista previa

  Escenario: Un miembro adjunta un archivo y aparece en la lista
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el archivo "notas.txt" con "Hola"
    Entonces el panel muestra los archivos "captura.png de lucia.m, notas.txt de pedro.r"
    Y el archivo "notas.txt" no tiene vista previa
    Y los archivos se han pedido 1 vez

  Escenario: Un archivo que no cabe no se envía
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige un archivo de 10485761 bytes
    Entonces el panel avisa de que el archivo no cabe
    Y no se envía ningún archivo
    Cuando elige el archivo "vacío.txt" con ""
    Entonces el panel avisa de que el archivo está vacío
    Y no se envía ningún archivo

  Esquema del escenario: El servidor rechaza un archivo
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor rechaza el siguiente archivo con "<código>"
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el archivo "notas.txt" con "Hola"
    Entonces el panel avisa de que <motivo>
    Y el panel muestra los archivos "captura.png de lucia.m"

    Ejemplos:
      | código                        | motivo                         |
      | too_many_attachments          | no caben más archivos          |
      | organization_attachments_full | la organización no tiene sitio |
      | payload_too_large             | el archivo no cabe             |
      | attachment_name_too_long      | el nombre es demasiado largo   |
      | attachment_name_invalid       | el nombre no sirve             |
      | too_many_requests             | hay que esperar un momento     |

  Escenario: Si no hay respuesta, relee los archivos y no reenvía
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde al siguiente archivo
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el archivo "notas.txt" con "Hola"
    Entonces el panel avisa de que no sabemos si se adjuntó el archivo
    Y los archivos se han pedido 2 veces
    Y se envió 1 archivo

  Escenario: Mientras se sube uno no se envía otro ni se cierra el panel
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el archivo "notas.txt" con "Hola" y todavía no hay respuesta
    Y elige el archivo "otro.txt" con "Hola"
    Y cierra el panel de la tarea
    Entonces el panel de la tarea sigue abierto
    Cuando llega la respuesta
    Entonces el panel muestra los archivos "captura.png de lucia.m, notas.txt de pedro.r"

  Escenario: Un archivo leído tras cambiar de tarea no va a la otra
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-2"
    Y termina de leerse el archivo "notas.txt" elegido en la tarea "PC-1"
    Entonces no se envía ningún archivo

  Escenario: Quitar un archivo pide confirmación
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Quitar» en el archivo "captura.png"
    Entonces el panel pregunta si quitar "captura.png"
    Cuando cancela quitar el archivo
    Entonces el panel no pregunta si quitar un archivo
    Y el panel muestra los archivos "captura.png de lucia.m"
    Cuando pulsa «Quitar» en el archivo "captura.png"
    Y confirma quitar el archivo
    Entonces el panel muestra los archivos ""

  Escenario: Quitar un archivo que ya no está lo deja quitado
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y alguien quita "captura.png" desde otro sitio
    Y pulsa «Quitar» en el archivo "captura.png"
    Y confirma quitar el archivo
    Entonces el panel muestra los archivos ""
    Y el panel no avisa de nada sobre los archivos

  Escenario: Si no hay respuesta al quitar, relee los archivos
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor no responde al quitar el siguiente archivo
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y pulsa «Quitar» en el archivo "captura.png"
    Y confirma quitar el archivo
    Entonces el panel avisa de que no sabemos si se quitó el archivo
    Y los archivos se han pedido 2 veces

  Escenario: Quien solo lee ni adjunta ni quita
    Dado que "sofia.g" ya inició sesión en el navegador
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Y elige el archivo "notas.txt" con "Hola"
    Entonces no se envía ningún archivo
    Cuando pulsa «Quitar» en el archivo "captura.png"
    Entonces el panel no pregunta si quitar un archivo

  Escenario: Si la lista no llega se puede pedir otra vez
    Dado que "pedro.r" ya inició sesión en el navegador
    Y que el servidor falla una vez al dar los archivos de una tarea
    Cuando abre el proyecto "PC"
    Y abre la tarea "PC-1"
    Entonces el panel avisa de que no se pudieron cargar los archivos
    Cuando pulsa «Reintentar» en el aviso de los archivos
    Entonces el panel muestra los archivos "captura.png de lucia.m"
