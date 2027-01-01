# language: es
@E9-3 @E13-3
Característica: Avisos sin leer de cada organización por la API
  Como usuario que pertenece a varias organizaciones
  quiero pedir de una vez cuántos avisos sin leer tengo en cada una
  para enterarme sin cambiar de organización (D110).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2027-01-02T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que el próximo código del equipo generado es "BBBB-CCCC-DDDD"
    Y que "ana" eligió los plugins "notifications"
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "sara" creó en el proyecto "APP" una tarea de tipo "task" con el título "Publicar la aplicación"

  Escenario: Una respuesta con el número de cada organización
    Cuando "luis" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "@sara ¿la revisas?"
    Y el navegador "sara" crea la organización "Taller Sur"
    Y "sara" elige en "Taller Sur" los plugins "notifications"
    Y "sara" pide sus avisos sin leer de cada organización
    Entonces el servidor responde 200
    Y la respuesta no se puede guardar en caché
    Y la respuesta trae los avisos sin leer "Ceiba: 1, Taller Sur: 0"

  Escenario: Una organización que no usa el plugin no aparece
    Cuando "luis" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Listo"
    Y el navegador "sara" crea la organización "Taller Sur"
    Y "sara" pide sus avisos sin leer de cada organización
    Entonces la respuesta trae los avisos sin leer "Ceiba: 1"

  Escenario: Los leídos dejan de contar
    Cuando "luis" comenta en el proyecto "APP" en la tarea "APP-1" con el cuerpo "Listo"
    Y "sara" pide sus avisos
    Y "sara" marca como leídos los avisos de la respuesta
    Y "sara" pide sus avisos sin leer de cada organización
    Entonces la respuesta trae los avisos sin leer "Ceiba: 0"

  Escenario: De la organización que la expulsó no se entera
    Dado que "ana" expulsó a "sara" de "Ceiba"
    Cuando "sara" pide sus avisos sin leer de cada organización
    Entonces el servidor responde 200
    Y la respuesta trae los avisos sin leer ""

  Escenario: De la organización de la que salió tampoco
    Cuando el navegador "sara" sale de la organización
    Y "sara" pide sus avisos sin leer de cada organización
    Entonces la respuesta trae los avisos sin leer ""

  Escenario: Hace falta una sesión
    Cuando "pedro" pide sus avisos sin leer de cada organización
    Entonces el servidor responde 401 con el error "invalid_session"
