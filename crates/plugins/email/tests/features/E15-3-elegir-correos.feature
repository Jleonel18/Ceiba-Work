# language: es
@E15-3
Característica: Elegir si recibo correos
  Como miembro
  quiero decidir si recibo correos y en qué idioma
  para que no me lleguen los que no quiero.

  Antecedentes:
    Dado "luis" con el correo "luis@ejemplo.com" en la organización "Taller Norte"
    Y que la organización usa el plugin de correo

  Escenario: Si nadie dice otra cosa, los recibe en español
    Entonces "luis" recibe correos en "es" en "luis@ejemplo.com"

  Escenario: Quien no los quiere no los recibe
    Dado que "luis" no leyó "ana assigned TIE-1 Pagar con tarjeta"
    Cuando "luis" deja de recibir correos
    Y se envían los correos
    Entonces no sale ningún correo
    Y no queda nada pendiente

  Escenario: Recibirlos en inglés
    Dado que "luis" no leyó "ana assigned TIE-1 Pagar con tarjeta"
    Cuando "luis" elige recibir correos en "en"
    Entonces "luis" recibe correos en "en" en "luis@ejemplo.com"
    Cuando se envían los correos
    Entonces "luis@ejemplo.com" recibe el asunto "ana assigned you TIE-1 «Pagar con tarjeta»"

  Escenario: Sin el plugin no hay nada que elegir
    Dado que la organización deja de usar el plugin de correo
    Entonces "luis" no tiene nada que elegir
    Y "luis" no puede cambiar sus correos

  Escenario: Quien no es de la organización no puede verlo ni cambiarlo
    Dado que "luis" ya no está en la organización
    Entonces "luis" no puede ver sus correos
    Y "luis" no puede cambiar sus correos
