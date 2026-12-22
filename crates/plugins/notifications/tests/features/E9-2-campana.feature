# language: es
@E9-2
Característica: Ver la campana y marcar los avisos como leídos
  Como usuario
  quiero ver la campana con los avisos no leídos y marcarlos como leídos
  para saber qué me falta por mirar.

  Antecedentes:
    Dado el proyecto "Tienda" con los miembros "ana", "luis" y "sara"
    Y que la organización usa el plugin de avisos
    Y la tarea 1 "Pagar con tarjeta" creada por "ana"

  Escenario: Los más recientes van primero
    Cuando "luis" comenta en la tarea 1 "Empiezo"
    Y "luis" pasa la tarea 1 a "Listo"
    Entonces la campana de "ana" muestra 2 sin leer
    Y el primer aviso de "ana" es "luis status_changed 1 Listo"

  Escenario: Marcar uno deja los demás
    Dado que "luis" comentó 3 veces en la tarea 1
    Cuando "ana" marca como leído su primer aviso
    Entonces la campana de "ana" muestra 2 sin leer
    Y "ana" tiene 3 avisos

  Escenario: Marcar todos
    Dado que "luis" comentó 3 veces en la tarea 1
    Cuando "ana" marca como leídos todos sus avisos
    Entonces la campana de "ana" muestra 0 sin leer

  Escenario: Nadie marca los avisos de otra persona
    Dado que "luis" comentó 1 veces en la tarea 1
    Cuando "sara" intenta marcar como leídos los avisos de "ana"
    Entonces la campana de "ana" muestra 1 sin leer

  Escenario: La campana guarda los 50 más recientes
    Dado que "luis" comentó 60 veces en la tarea 1
    Entonces la campana de "ana" muestra 50 sin leer

  Escenario: Al salir de un proyecto ya no se ven sus avisos
    Dado que "luis" comentó 1 veces en la tarea 1
    Y que "ana" ya no está en el proyecto
    Entonces la campana de "ana" muestra 0 sin leer

  Escenario: Los avisos de una tarea eliminada desaparecen
    Dado que "luis" comentó 1 veces en la tarea 1
    Cuando "luis" elimina la tarea 1
    Entonces "ana" no tiene avisos

  Escenario: Sin el plugin no hay campana, y al volver a activarlo siguen los avisos
    Dado que "luis" comentó 1 veces en la tarea 1
    Cuando la organización deja de usar el plugin de avisos
    Entonces "ana" no tiene campana
    Cuando la organización vuelve a usar el plugin de avisos
    Entonces la campana de "ana" muestra 1 sin leer

  Escenario: Quien no es de la organización no la ve
    Entonces "pedro" no puede ver la campana
