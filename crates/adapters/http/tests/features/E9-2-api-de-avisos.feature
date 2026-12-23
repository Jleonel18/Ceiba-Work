# language: es
@E9-1 @E9-2 @E13-3
Característica: Avisos por la API
  Como miembro del proyecto
  quiero pedir mis avisos y marcarlos como leídos
  para enterarme de lo que me toca.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-22T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"

  Escenario: Un equipo con avisos se entera de una mención y la marca como leída
    Dado que "ana" eligió los plugins "notifications"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Cuando "luis" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "@sara ¿la revisas?"
    Y "sara" pide sus avisos
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae 1 avisos y 1 sin leer
    Y el primer aviso es "luis mentioned APP-1 Publicar la aplicación" del "2026-12-22T15:00:00Z"
    Y el primer aviso lleva a esa tarea del proyecto "APP"
    Cuando "sara" marca como leídos los avisos de la respuesta
    Entonces el servidor responde 204 sin cuerpo
    Cuando "sara" pide sus avisos
    Entonces la respuesta trae 1 avisos y 0 sin leer

  Escenario: Cada persona ve solo los suyos y no marca los de otra
    Dado que "ana" eligió los plugins "notifications"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Cuando "luis" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Listo"
    Y "luis" pide sus avisos
    Entonces la respuesta trae 0 avisos y 0 sin leer
    Cuando "sara" pide sus avisos
    Y "luis" marca como leídos los avisos de la respuesta
    Entonces el servidor responde 204 sin cuerpo
    Cuando "sara" pide sus avisos
    Entonces la respuesta trae 1 avisos y 1 sin leer

  Escenario: Los avisos de una tarea eliminada desaparecen
    Dado que "ana" eligió los plugins "notifications"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"
    Cuando "luis" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Listo"
    Y "luis" elimina en el proyecto "APP" la tarea "APP-1"
    Y "sara" pide sus avisos
    Entonces la respuesta trae 0 avisos y 0 sin leer

  Escenario: Sin el plugin no hay campana
    Cuando "sara" pide sus avisos
    Entonces el servidor responde 200
    Y la respuesta dice que no hay campana

  Escenario: No se marcan más avisos de los que caben en la campana
    Dado que "ana" eligió los plugins "notifications"
    Cuando "sara" marca como leídos 51 avisos
    Entonces el servidor responde 422 con el error "notifications_too_many"

  Escenario: Quien fue expulsado no los ve
    Dado que "ana" eligió los plugins "notifications"
    Y que "ana" expulsó a "sara" de "Ceiba"
    Cuando "sara" pide sus avisos
    Entonces el servidor responde 403 con el error "not_allowed"

  Escenario: Hace falta una sesión
    Cuando "pedro" pide sus avisos
    Entonces el servidor responde 401 con el error "invalid_session"
