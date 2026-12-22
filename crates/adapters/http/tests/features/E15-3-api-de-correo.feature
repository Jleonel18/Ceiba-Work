# language: es
@E15-3 @E13-3
Característica: Elegir por la API qué recibo por correo
  Como miembro
  quiero ver y cambiar si recibo correos y en qué idioma
  para que no me lleguen los que no quiero.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-22T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador

  Escenario: Cada persona elige lo suyo
    Dado que "ana" eligió los plugins "notifications, email"
    Y que el servidor tiene un servidor de correo
    Cuando "luis" pide qué recibe por correo
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y recibe correos: "sí" en "es", y el servidor "sí" puede enviarlos
    Cuando "luis" elige recibir correos: "no" en "en"
    Entonces el servidor responde 204 sin cuerpo
    Cuando "luis" pide qué recibe por correo
    Entonces recibe correos: "no" en "en", y el servidor "sí" puede enviarlos
    Cuando "sara" pide qué recibe por correo
    Entonces recibe correos: "sí" en "es", y el servidor "sí" puede enviarlos

  Escenario: Se sabe si el servidor aún no puede enviarlos
    Dado que "ana" eligió los plugins "notifications, email"
    Cuando "luis" pide qué recibe por correo
    Entonces recibe correos: "sí" en "es", y el servidor "no" puede enviarlos

  Escenario: Sin el plugin no hay nada que elegir
    Cuando "luis" pide qué recibe por correo
    Entonces el servidor responde 200
    Y la respuesta dice que no hay correos que elegir
    Cuando "luis" elige recibir correos: "sí" en "es"
    Entonces el servidor responde 403 con el error "plugin_not_chosen"

  Escenario: Un idioma que Ceiba no habla
    Dado que "ana" eligió los plugins "notifications, email"
    Cuando "luis" elige recibir correos: "sí" en "fr"
    Entonces el servidor responde 422 con el error "unknown_language"
