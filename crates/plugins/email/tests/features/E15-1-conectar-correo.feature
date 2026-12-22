# language: es
@E15-1
Característica: Enviar por el servidor de correo de la instalación
  Como quien opera el servidor
  quiero que Ceiba envíe por mi servidor de correo y aguante que falle
  para que un corte no pierda avisos ni bombardee a nadie.

  # La configuración (CEIBA_SMTP_URL y demás) se prueba en apps/server.

  Antecedentes:
    Dado "luis" con el correo "luis@ejemplo.com" en la organización "Taller Norte"
    Y que la organización usa el plugin de correo

  Escenario: Si el servidor de correo no responde, se envía más tarde
    Dado que "luis" no leyó "ana assigned TIE-1 Pagar con tarjeta"
    Y que el servidor de correo no responde
    Cuando se envían los correos
    Entonces no sale ningún correo
    Y lo que "luis" no leyó sigue pendiente
    Cuando el servidor de correo vuelve a responder
    Y se envían los correos
    Entonces sale 1 correo
    Y no queda nada pendiente

  Escenario: Lo que el servidor de correo rechaza no se reintenta
    Dado que "luis" no leyó "ana assigned TIE-1 Pagar con tarjeta"
    Y que el servidor de correo rechaza el envío
    Cuando se envían los correos
    Entonces no sale ningún correo
    Y no queda nada pendiente

  Escenario: Lo de hace más de un día ya no se envía
    Dado que "luis" no leyó "ana assigned TIE-1 Pagar con tarjeta"
    Y que pasa un día
    Cuando se envían los correos
    Entonces no sale ningún correo
    Y no queda nada pendiente
