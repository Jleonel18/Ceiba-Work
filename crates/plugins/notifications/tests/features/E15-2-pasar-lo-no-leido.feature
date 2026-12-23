# language: es
@E15-2
Característica: Pasar a otro canal lo que nadie leyó en la campana
  Como miembro
  quiero que lo que no leo en la campana me llegue por otro medio
  para enterarme aunque no tenga Ceiba abierto, y sin recibirlo dos veces.

  Antecedentes:
    Dado el proyecto "Tienda" con los miembros "ana", "luis" y "sara"
    Y que la organización usa el plugin de avisos
    Y la tarea 1 "Pagar con tarjeta" creada por "ana"

  Escenario: Lo que se lee a tiempo no pasa a otro canal
    Cuando "ana" asigna la tarea 1 a "luis"
    Y "luis" marca como leídos todos sus avisos
    Y pasan 5 minutos
    Entonces nada pasa a otro canal

  Escenario: Antes de cinco minutos no pasa nada
    Cuando "ana" asigna la tarea 1 a "luis"
    Y pasan 4 minutos
    Entonces nada pasa a otro canal

  Escenario: Todo lo que una persona no leyó pasa junto
    Cuando "ana" asigna la tarea 1 a "luis"
    Y pasan 4 minutos
    Y "ana" comenta en la tarea 1 "¿Cómo va?"
    Y pasan 1 minutos
    Entonces a "luis" le pasan "ana assigned 1, ana commented 1"
    Y nada pasa a otro canal

  Escenario: Si el otro canal no pudo contarlo, vuelve más tarde
    Cuando "ana" asigna la tarea 1 a "luis"
    Y pasan 5 minutos
    Entonces a "luis" le pasan "ana assigned 1"
    Y nada pasa a otro canal
    Cuando pasan 10 minutos
    Entonces a "luis" le pasan "ana assigned 1"

  Escenario: Lo que el otro canal contó no vuelve
    Cuando "ana" asigna la tarea 1 a "luis"
    Y pasan 5 minutos
    Y el otro canal cuenta lo pendiente
    Y pasan 60 minutos
    Entonces nada pasa a otro canal
    Y la campana de "luis" muestra 1 sin leer

  Escenario: Lo de un proyecto que ya no ve no se cuenta
    Cuando "ana" asigna la tarea 1 a "luis"
    Y pasan 5 minutos
    Dado que "luis" ya no está en el proyecto
    Entonces a "luis" le pasan ""

  Escenario: Si la organización deja los avisos, no se cuenta nada
    Cuando "ana" asigna la tarea 1 a "luis"
    Y pasan 5 minutos
    Y la organización deja de usar el plugin de avisos
    Entonces a "luis" le pasan ""

  @E11-3
  Escenario: Si el proyecto apaga los avisos, lo que esperaba tampoco se cuenta
    Cuando "ana" asigna la tarea 1 a "luis"
    Y pasan 5 minutos
    Y el proyecto apaga los avisos
    Entonces a "luis" le pasan ""
    Y la campana de "luis" muestra 1 sin leer
