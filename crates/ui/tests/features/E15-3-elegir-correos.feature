# language: es
@E15-3
Característica: Elegir en Mi cuenta qué recibo por correo
  Como miembro
  quiero decidir en Mi cuenta si recibo correos y en qué idioma
  para que no me lleguen los que no quiero.

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "lucia.m" pertenece a "Taller Norte"
    Y que "lucia.m" ya inició sesión en el navegador

  Escenario: Sin el plugin, Mi cuenta no habla de correos
    Cuando abre Mi cuenta
    Entonces no ve la sección de correos

  Escenario: Al principio los recibe, en español
    Dado que la organización usa el plugin "email"
    Cuando abre Mi cuenta
    Entonces ve que recibe correos en "es" en "persona@ejemplo.com"
    Y ve que el servidor aún no puede enviarlos

  Escenario: Lo que se elige se guarda enseguida
    Dado que la organización usa el plugin "email"
    Cuando abre Mi cuenta
    Y elige los correos en "en"
    Entonces ve que recibe correos en "en" en "persona@ejemplo.com"
    Y ve que los correos se guardaron
    Cuando deja de querer correos
    Y abre Mis proyectos
    Y abre Mi cuenta
    Entonces ve que no recibe correos

  Escenario: Lo que se elige mientras se guarda también queda
    Dado que la organización usa el plugin "email"
    Cuando abre Mi cuenta
    Y el servidor tarda en guardar los correos
    Y elige los correos en "en"
    Y deja de querer correos
    Y vuelve a querer correos
    Y elige los correos en "es"
    Y deja de querer correos
    Y el servidor contesta sobre los correos
    Entonces ve que no recibe correos
    Y ve que los correos se guardaron
    Y el servidor guardó los correos 2 veces y no los quiere, en "es"

  Escenario: Si no se pudo guardar, se ve lo que había
    Dado que la organización usa el plugin "email"
    Y que el servidor falla una vez al guardar los correos
    Cuando abre Mi cuenta
    Y deja de querer correos
    Entonces ve que recibe correos en "es" en "persona@ejemplo.com"
    Y ve que los correos no se guardaron

  Escenario: Si no se pudieron cargar, se puede reintentar
    Dado que la organización usa el plugin "email"
    Y que el servidor falla una vez al dar los correos
    Cuando abre Mi cuenta
    Entonces ve que los correos no se cargaron
    Cuando pulsa «Reintentar»
    Entonces ve que recibe correos en "es" en "persona@ejemplo.com"
