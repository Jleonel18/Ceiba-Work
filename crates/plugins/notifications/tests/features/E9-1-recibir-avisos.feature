# language: es
@E9-1
Característica: Recibir avisos de lo que me toca
  Como miembro
  quiero un aviso cuando me asignan, me mencionan o comentan, adjuntan un archivo o cambian el estado de algo que sigo
  para enterarme sin tener que revisar cada tarea.

  Antecedentes:
    Dado el proyecto "Tienda" con los miembros "ana", "luis" y "sara"
    Y que la organización usa el plugin de avisos

  Escenario: Avisa a quien le asignan una tarea
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Cuando "ana" asigna la tarea 1 a "luis"
    Entonces "luis" tiene el aviso "ana assigned 1"
    Y "ana" no tiene avisos

  Escenario: Asignarse una tarea a uno mismo no avisa
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Cuando "luis" asigna la tarea 1 a "luis"
    Entonces "luis" no tiene avisos

  Escenario: Una asignación que ya cambió no avisa a la persona anterior
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Cuando "ana" asigna la tarea 1 a "luis" y enseguida a "sara"
    Entonces "luis" no tiene avisos
    Y "sara" tiene el aviso "ana assigned 1"

  Escenario: Avisa del cambio de estado a quien la sigue y a quien la tiene asignada
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Y que la tarea 1 está asignada a "luis"
    Cuando "sara" pasa la tarea 1 a "En curso"
    Entonces "ana" tiene el aviso "sara status_changed 1 En curso"
    Y "luis" tiene el aviso "sara status_changed 1 En curso"
    Y "sara" no tiene avisos

  Escenario: Avisa de un comentario a quien sigue la tarea
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Cuando "luis" comenta en la tarea 1 "¿Aceptamos débito?"
    Entonces "ana" tiene el aviso "luis commented 1"
    Y "sara" no tiene avisos

  @E4-6
  Escenario: Avisa de un archivo adjunto a quien sigue la tarea y a quien la tiene asignada
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Y que la tarea 1 está asignada a "luis"
    Cuando "sara" adjunta un archivo a la tarea 1
    Entonces "ana" tiene el aviso "sara attached 1"
    Y "luis" tiene el aviso "sara attached 1"
    Y "sara" no tiene avisos
    Y siguen la tarea 1 "ana, sara"

  Escenario: Quien crea, recibe o comenta una tarea empieza a seguirla
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Cuando "ana" asigna la tarea 1 a "luis"
    Y "sara" comenta en la tarea 1 "Yo la reviso"
    Entonces siguen la tarea 1 "ana, luis, sara"

  Escenario: Quien deja de seguir una tarea no recibe más avisos de ella
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Y que "ana" dejó de seguir la tarea 1
    Cuando "luis" comenta en la tarea 1 "Listo"
    Entonces "ana" no tiene avisos

  Escenario: Una mención avisa aunque no se siga la tarea
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Cuando "ana" comenta en la tarea 1 "@luis ¿puedes mirarlo?"
    Entonces "luis" tiene el aviso "ana mentioned 1"

  Escenario: Una mención cuenta una sola vez aunque también se siga la tarea
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Cuando "luis" comenta en la tarea 1 "@ana, @ana: listo"
    Entonces "ana" tiene 1 avisos
    Y "ana" tiene el aviso "luis mentioned 1"

  Escenario: La descripción de una tarea nueva también menciona
    Cuando "ana" crea la tarea 1 "Pagar con tarjeta" con la descripción "La hará @sara."
    Entonces "sara" tiene el aviso "ana mentioned 1"

  Escenario: Mencionar a quien no está en el proyecto no avisa a nadie
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Y que "pedro" es de la organización pero no del proyecto
    Cuando "ana" comenta en la tarea 1 "@pedro @nadie mirad esto"
    Entonces "pedro" no tiene avisos

  Escenario: Quien salió del proyecto no recibe más avisos
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Y que "ana" ya no está en el proyecto
    Cuando "luis" comenta en la tarea 1 "Listo"
    Entonces "ana" no tiene avisos

  Escenario: Sin el plugin no hay avisos ni se empieza a seguir nada
    Dado que la organización no usa el plugin de avisos
    Cuando "ana" crea la tarea 1 "Pagar con tarjeta" con la descripción "La hará @sara."
    Entonces "sara" no tiene avisos
    Y nadie sigue la tarea 1

  Escenario: Repetir la entrega de un evento no repite el aviso
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Cuando "luis" comenta en la tarea 1 "Listo"
    Y el último evento se entrega otra vez
    Entonces "ana" tiene 1 avisos

  @E11-3
  Escenario: Un proyecto que los tiene apagados no avisa
    Dada la tarea 1 "Pagar con tarjeta" creada por "ana"
    Y que el proyecto tiene apagados los avisos
    Cuando "ana" asigna la tarea 1 a "luis"
    Entonces "luis" no tiene avisos
