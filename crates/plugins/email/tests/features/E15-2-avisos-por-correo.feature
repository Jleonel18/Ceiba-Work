# language: es
@E15-2
Característica: Recibir por correo lo que no leí en la campana
  Como miembro
  quiero un correo con lo que me toca y aún no he leído
  para enterarme aunque no tenga Ceiba abierto.

  Antecedentes:
    Dado "luis" con el correo "luis@ejemplo.com" en la organización "Taller Norte"
    Y que la organización usa el plugin de correo

  Escenario: Un solo aviso va en el asunto y lleva a su tarea
    Dado que "luis" no leyó "ana assigned TIE-1 Pagar con tarjeta"
    Cuando se envían los correos
    Entonces sale 1 correo
    Y "luis@ejemplo.com" recibe el asunto "ana te asignó TIE-1 «Pagar con tarjeta»"
    Y el correo lleva a la tarea
    Y el correo dice cómo dejar de recibirlos

  Escenario: Varios avisos van en un solo correo
    Dado que "luis" no leyó "ana assigned TIE-1 Pagar con tarjeta"
    Y que "luis" no leyó "sara mentioned TIE-1 Pagar con tarjeta"
    Y que "luis" no leyó "sara commented TIE-2 Elegir pasarela"
    Y que "luis" no leyó "ana status_changed:En_curso TIE-2 Elegir pasarela"
    Cuando se envían los correos
    Entonces sale 1 correo
    Y "luis@ejemplo.com" recibe el asunto "4 avisos en Taller Norte"
    Y el correo dice "ana te asignó TIE-1 «Pagar con tarjeta»"
    Y el correo dice "sara te mencionó en TIE-1 «Pagar con tarjeta»"
    Y el correo dice "sara comentó en TIE-2 «Elegir pasarela»"
    Y el correo dice "ana pasó TIE-2 «Elegir pasarela» a «En_curso»"

  @E4-6
  Escenario: Un archivo adjunto también va en el correo
    Dado que "luis" no leyó "ana attached TIE-1 Pagar con tarjeta"
    Cuando se envían los correos
    Entonces "luis@ejemplo.com" recibe el asunto "ana adjuntó un archivo a TIE-1 «Pagar con tarjeta»"

  Escenario: Si son muchos, el correo cuenta los demás
    Dado que "luis" no leyó 25 comentarios
    Cuando se envían los correos
    Entonces "luis@ejemplo.com" recibe el asunto "25 avisos en Taller Norte"
    Y el correo dice "Y 5 más, en la campana"

  Escenario: Un título no puede partir el correo
    Dado que "luis" no leyó un aviso de la tarea "Pagar" con otra línea "Bcc: todos@ejemplo.com"
    Cuando se envían los correos
    Entonces "luis@ejemplo.com" recibe el asunto "ana te asignó TIE-1 «Pagar Bcc: todos@ejemplo.com»"

  Escenario: Sin el plugin no se envía nada
    Dado que "luis" no leyó "ana assigned TIE-1 Pagar con tarjeta"
    Y que la organización deja de usar el plugin de correo
    Cuando se envían los correos
    Entonces no sale ningún correo
    Y no queda nada pendiente

  Escenario: Quien ya no está en la organización no recibe nada
    Dado que "luis" no leyó "ana assigned TIE-1 Pagar con tarjeta"
    Y que "luis" ya no está en la organización
    Cuando se envían los correos
    Entonces no sale ningún correo
    Y no queda nada pendiente

  Escenario: Lo que ya no puede ver no se le cuenta
    Dado que "luis" ya no puede ver lo que no leyó
    Cuando se envían los correos
    Entonces no sale ningún correo
    Y no queda nada pendiente
