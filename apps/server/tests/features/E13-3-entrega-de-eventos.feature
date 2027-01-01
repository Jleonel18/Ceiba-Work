# language: es
@E13-3
Característica: Entregar los eventos de un módulo a otro sin perderlos
  Como sistema
  quiero entregar cada evento guardado a los módulos que reaccionan a él,
  aunque el servidor se caiga o una reacción falle,
  para que una expulsión nunca deje a nadie con acceso a los proyectos
  ni un proyecto sin admin (D25).

  Cada evento ya queda guardado en el registro de cambios en la misma
  transacción que su cambio (D12, D18). La entrega lee de ese registro:
  un evento está pendiente para un suscriptor hasta que su reacción
  responde bien. Se entrega al menos una vez, así que cada reacción se
  puede repetir sin efecto (D29).

  Estos escenarios usan los adaptadores en memoria y la misma reacción que
  monta el servidor: el suscriptor "projects.organization-standing".

  Antecedentes:
    Dado la organización "Acme" con "ana" como owner
    Y que "marta", "luis" y "sara" pertenecen a "Acme"
    Y que "marta" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"
    Y que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que todos los eventos guardados hasta ahora ya se entregaron

  # --- Lo que la entrega hace llegar a projects ---

  Escenario: Una expulsión saca al expulsado de sus proyectos al entregarse
    Cuando "ana" expulsa a "luis" de "Acme"
    Y se entregan los eventos pendientes
    Entonces "luis" no es miembro del proyecto "APP"
    Y no queda ningún evento pendiente para "projects.organization-standing"

  Escenario: Si el expulsado era el único admin, el owner queda como admin al entregarse
    Cuando "ana" expulsa a "marta" de "Acme"
    Y se entregan los eventos pendientes
    Entonces "marta" no es miembro del proyecto "APP"
    Y "ana" es admin del proyecto "APP"

  Escenario: Hasta que se entrega, la expulsión ya quita el acceso pero no borra la membresía
    Cuando "ana" expulsa a "luis" de "Acme"
    Entonces hay 1 evento pendiente para "projects.organization-standing"
    Y "luis" no puede abrir el proyecto "APP"
    Y el proyecto "APP" todavía guarda la membresía de "luis"

  Escenario: Readmitir a alguien no le devuelve sus proyectos
    Dado que "ana" expulsó a "luis" de "Acme" y se entregaron los eventos
    Cuando "ana" readmite a "luis" en "Acme"
    Y se entregan los eventos pendientes
    Entonces "luis" no es miembro del proyecto "APP"
    Y no queda ningún evento pendiente para "projects.organization-standing"

  Escenario: Quien entra en la organización queda registrado en la copia de projects
    Cuando "pablo" se registra en "Acme" con el código del equipo
    Y se entregan los eventos pendientes
    Entonces la copia de projects dice que "pablo" puede trabajar en "Acme"

  Escenario: Los eventos que no interesan al suscriptor no quedan pendientes para él
    Cuando "luis" cambia su contraseña
    Entonces no queda ningún evento pendiente para "projects.organization-standing"

  # --- Lo guardado antes de que existiera la entrega (D25, D27) ---

  Escenario: Una expulsión guardada antes de que existiera la entrega se entrega igual
    Dado que "ana" expulsó a "luis" de "Acme" cuando el servidor todavía no entregaba eventos
    Cuando el servidor arranca y entrega los eventos pendientes
    Entonces "luis" no es miembro del proyecto "APP"
    Y se emite el evento "MemberRemoved" del proyecto "APP" por "ana" para "luis"

  # --- Fallos, reintentos y reinicios ---

  Escenario: Si la reacción falla, el evento queda pendiente y se reintenta
    Dado que el almacenamiento de projects falla
    Cuando "ana" expulsa a "luis" de "Acme"
    Y se entregan los eventos pendientes
    Entonces la entrega informa 1 evento fallido
    Y hay 1 evento pendiente para "projects.organization-standing"
    Cuando el almacenamiento de projects vuelve a funcionar
    Y se entregan los eventos pendientes
    Entonces "luis" no es miembro del proyecto "APP"
    Y no queda ningún evento pendiente para "projects.organization-standing"

  Escenario: Un evento que falla no detiene la entrega de los demás
    Dado que la reacción a la expulsión de "luis" falla
    Cuando "ana" expulsa a "luis" de "Acme"
    Y "ana" expulsa a "sara" de "Acme"
    Y se entregan los eventos pendientes
    Entonces la entrega informa 1 evento entregado y 1 fallido
    Y la copia de projects dice que "sara" no puede trabajar en "Acme"

  Escenario: Un evento ya entregado no se vuelve a entregar tras un reinicio
    Dado que "ana" expulsó a "luis" de "Acme" y se entregaron los eventos
    Cuando el servidor arranca y entrega los eventos pendientes
    Entonces la entrega informa 0 eventos entregados

  Escenario: Si el servidor se cae antes de marcar la entrega, repetir la reacción no cambia nada
    Dado que "ana" expulsó a "marta" de "Acme"
    Y que la reacción se hizo pero el servidor se cayó antes de marcar el evento como entregado
    Cuando el servidor arranca y entrega los eventos pendientes
    Entonces "ana" es admin del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros
    Y no se emite ningún evento nuevo del proyecto "APP"

  Escenario: Dos entregas a la vez del mismo evento dejan el mismo resultado
    Cuando "ana" expulsa a "marta" de "Acme"
    Y dos procesos del servidor entregan a la vez los eventos pendientes
    Entonces "marta" no es miembro del proyecto "APP"
    Y "ana" es admin del proyecto "APP"
    Y no queda ningún evento pendiente para "projects.organization-standing"

  # --- Orden y lotes ---

  Escenario: Los eventos se entregan en el orden en que ocurrieron
    Cuando "ana" expulsa a "luis" de "Acme"
    Y "ana" readmite a "luis" en "Acme"
    Y se entregan los eventos pendientes
    Entonces el suscriptor recibió primero "MemberExpelled" y después "MemberReadmitted"

  Escenario: Una pasada entrega como mucho 100 eventos y la siguiente sigue donde quedó
    Dado que hay 150 eventos pendientes para "projects.organization-standing"
    Cuando se hace una pasada de entrega
    Entonces la entrega informa 100 eventos entregados
    Y hay 50 eventos pendientes para "projects.organization-standing"

  # --- Reintentos con espera creciente ---
  #
  # Un evento cuya reacción falla espera antes del siguiente intento: 1
  # segundo tras el primer fallo, y el doble tras cada fallo siguiente, hasta
  # 15 minutos. Mientras espera no ocupa sitio en la pasada, así que los
  # eventos de detrás avanzan. Ningún evento se descarta (D29).

  Escenario: Un evento que sigue fallando no bloquea los posteriores
    Dado que cada pasada entrega como mucho 2 eventos
    Y que la reacción a la expulsión de "luis" falla
    Y que la reacción a la expulsión de "sara" falla
    Cuando "ana" expulsa a "luis" de "Acme"
    Y "ana" expulsa a "sara" de "Acme"
    Y "ana" expulsa a "marta" de "Acme"
    Y se entregan los eventos pendientes
    Entonces la entrega informa 0 eventos entregados y 2 fallidos
    Cuando se entregan los eventos pendientes
    Entonces la entrega informa 1 evento entregado y 0 fallidos
    Y "marta" no es miembro del proyecto "APP"

  Escenario: Un evento que falla espera 1 segundo antes de reintentarse
    Dado que la reacción a la expulsión de "luis" falla
    Y que "ana" expulsó a "luis" de "Acme"
    Y que la entrega falló a las "2026-11-17T10:00:00Z"
    Cuando se entregan los eventos pendientes a las "2026-11-17T10:00:00.500Z"
    Entonces la entrega informa 0 eventos entregados y 0 fallidos
    Cuando se entregan los eventos pendientes a las "2026-11-17T10:00:01Z"
    Entonces la entrega informa 0 eventos entregados y 1 fallido

  Esquema del escenario: La espera se duplica tras cada fallo, hasta 15 minutos
    Dado que la reacción a la expulsión de "luis" falla
    Y que "ana" expulsó a "luis" de "Acme"
    Y que la entrega de ese evento ya falló <fallos> veces
    Entonces el siguiente intento es <espera> después del último fallo

    Ejemplos:
      | fallos | espera      |
      | 1      | 1 segundo   |
      | 2      | 2 segundos  |
      | 3      | 4 segundos  |
      | 10     | 512 segundos |
      | 11     | 900 segundos |
      | 30     | 900 segundos |

  Escenario: Cuando la reacción vuelve a funcionar, el evento se entrega en su siguiente intento
    Dado que la reacción a la expulsión de "luis" falla
    Y que "ana" expulsó a "luis" de "Acme"
    Y que la entrega de ese evento ya falló 3 veces
    Cuando la reacción a la expulsión de "luis" vuelve a funcionar
    Y se entregan los eventos pendientes cuando toca su siguiente intento
    Entonces "luis" no es miembro del proyecto "APP"
    Y no queda ningún evento pendiente para "projects.organization-standing"

  Escenario: Los fallos de un suscriptor no hacen esperar a otro
    Dado que la reacción a la expulsión de "luis" falla
    Y que "ana" expulsó a "luis" de "Acme"
    Y que la entrega de ese evento ya falló 3 veces
    Entonces el evento sigue pendiente sin espera para otro suscriptor

  # Los pendientes salen por el instante desde el que están listos: un
  # evento que nunca falló, desde que ocurrió; uno que falló, desde que
  # terminó su espera. Al fallar, un evento pasa detrás de lo que ya esperaba.

  Escenario: Un evento que acaba de cumplir su espera no se adelanta a otro que ya esperaba
    Dado que cada pasada entrega como mucho 1 evento
    Y que la reacción a la expulsión de "luis" falla
    Y que "ana" expulsó a "luis" de "Acme"
    Y que la entrega de ese evento ya falló 1 vez
    Y que "ana" expulsó a "marta" de "Acme" antes de que terminara la espera de ese evento
    Cuando se entregan los eventos pendientes cuando toca su siguiente intento
    Entonces la entrega informa 1 evento entregado y 0 fallidos
    Y "marta" no es miembro del proyecto "APP"

  Escenario: Muchos eventos que siguen fallando y tardan en fallar no dejan sin entrega a uno posterior
    Dado que cada pasada entrega como mucho 1 evento
    Y que cada reacción tarda 20 minutos
    Y que la reacción a la expulsión de "luis" falla
    Y que la reacción a la expulsión de "sara" falla
    Cuando "ana" expulsa a "luis" de "Acme"
    Y "ana" expulsa a "sara" de "Acme"
    Y "ana" expulsa a "marta" de "Acme"
    Y se hacen 3 pasadas de entrega seguidas
    Entonces "marta" no es miembro del proyecto "APP"

  # --- Nombrar y quitar admins no cambia quién puede trabajar (E18-4, D101) ---

  @E18-4
  Escenario: Cambiar el rol en la organización no toca los proyectos ni sus papeles
    Cuando "ana" nombra admin a "luis" en "Acme"
    Y "ana" nombra admin a "marta" en "Acme"
    Y "ana" quita como admin a "marta" en "Acme"
    Entonces no queda ningún evento pendiente para "projects.organization-standing"
    Cuando se entregan los eventos pendientes
    Entonces "marta" es admin del proyecto "APP"
    Y "luis" sigue siendo miembro del proyecto "APP", no admin

  @E18-4
  Escenario: Una expulsión posterior a un cambio de rol llega igual a projects
    Cuando "ana" nombra admin a "luis" en "Acme"
    Y "ana" expulsa a "luis" de "Acme"
    Y se entregan los eventos pendientes
    Entonces "luis" no es miembro del proyecto "APP"
    Y la copia de projects dice que "luis" no puede trabajar en "Acme"

  # --- Transferir la propiedad tampoco cambia quién puede trabajar (E18-5, D102) ---

  @E18-5
  Escenario: Transferir la propiedad no toca los proyectos ni sus papeles
    Cuando "ana" transfiere la propiedad de "Acme" a "luis", que la acepta
    Entonces no queda ningún evento pendiente para "projects.organization-standing"
    Cuando se entregan los eventos pendientes
    Entonces "marta" es admin del proyecto "APP"
    Y "luis" sigue siendo miembro del proyecto "APP", no admin

  @E18-5
  Escenario: Un proyecto que se queda sin admin pasa al nuevo owner
    Cuando "ana" transfiere la propiedad de "Acme" a "luis", que la acepta
    Y "luis" expulsa a "marta" de "Acme"
    Y se entregan los eventos pendientes
    Entonces "luis" es admin del proyecto "APP"

  @E18-5
  Escenario: Quien era el único admin y vuelve como owner sigue administrando el proyecto
    # Expulsada y readmitida antes de que se entreguen los eventos, su
    # membresía antigua ya no vale, y ahora es quien hereda el proyecto.
    Dado que "ana" expulsó a "marta" de "Acme"
    Cuando "ana" readmite a "marta" en "Acme"
    Y "ana" transfiere la propiedad de "Acme" a "marta", que la acepta
    Y se entregan los eventos pendientes
    Entonces no queda ningún evento pendiente para "projects.organization-standing"
    Y "marta" es admin del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros

  # --- Desactivar la propia cuenta (E1-10, D103) ---

  @E1-10
  Escenario: Al desactivar la cuenta el único admin, el owner entra como admin
    Cuando "marta" desactiva su cuenta
    Entonces hay 1 evento pendiente para "projects.organization-standing"
    Y "marta" no puede abrir el proyecto "APP"
    Cuando se entregan los eventos pendientes
    Entonces "ana" es admin del proyecto "APP"
    Y el proyecto "APP" todavía guarda la membresía de "marta"
    Y la copia de projects dice que "marta" no puede trabajar en "Acme"

  @E1-10
  Escenario: Al reactivarla recupera sus proyectos con su papel
    Dado que "marta" desactivó su cuenta y se entregaron los eventos
    Cuando "marta" reactiva su cuenta
    Y se entregan los eventos pendientes
    Entonces no queda ningún evento pendiente para "projects.organization-standing"
    Y la copia de projects dice que "marta" puede trabajar en "Acme"
    Y "marta" es admin del proyecto "APP"
    Y "ana" es admin del proyecto "APP"

  @E1-10
  Escenario: Si vuelve antes de que se entreguen los eventos, el owner no entra
    Cuando "marta" desactiva su cuenta
    Y "marta" reactiva su cuenta
    Y se entregan los eventos pendientes
    Entonces "marta" es admin del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros

  # --- Salir de la organización por cuenta propia (E18-9, D109) ---

  @E18-9
  Escenario: Quien sale deja sus proyectos al entregarse
    Cuando "luis" sale de "Acme"
    Entonces hay 1 evento pendiente para "projects.organization-standing"
    Y "luis" no puede abrir el proyecto "APP"
    Cuando se entregan los eventos pendientes
    Entonces "luis" no es miembro del proyecto "APP"
    Y se emite el evento "MemberRemoved" del proyecto "APP" por "luis" para "luis"
    Y no queda ningún evento pendiente para "projects.organization-standing"

  @E18-9
  Escenario: Si quien sale era el único admin, el owner queda como admin
    Cuando "marta" sale de "Acme"
    Y se entregan los eventos pendientes
    Entonces "marta" no es miembro del proyecto "APP"
    Y "ana" es admin del proyecto "APP"

  @E18-9
  Escenario: Al volver no recupera sus proyectos
    Cuando "luis" sale de "Acme"
    Y se entregan los eventos pendientes
    Y "luis" vuelve a "Acme" con el código del equipo
    Y se entregan los eventos pendientes
    Entonces "luis" no es miembro del proyecto "APP"
    Y la copia de projects dice que "luis" puede trabajar en "Acme"

  @E18-9
  Escenario: Tampoco si vuelve antes de que se entreguen los eventos
    Cuando "marta" sale de "Acme"
    Y "marta" vuelve a "Acme" con el código del equipo
    Y se entregan los eventos pendientes
    Entonces "marta" no es miembro del proyecto "APP"
    Y "ana" es admin del proyecto "APP"
    Y la copia de projects dice que "marta" puede trabajar en "Acme"
    Y no queda ningún evento pendiente para "projects.organization-standing"

  @E18-9
  Escenario: Si lo añaden de nuevo al volver, el aviso atrasado de su salida no lo saca
    Dado que el almacenamiento de projects falla
    Cuando "luis" sale de "Acme"
    Y se entregan los eventos pendientes
    Entonces la entrega informa 1 evento fallido
    Cuando el almacenamiento de projects vuelve a funcionar
    Y "luis" vuelve a "Acme" con el código del equipo
    Y "marta" añade a "luis" al proyecto "APP" como miembro
    Y se entregan los eventos pendientes
    Entonces "luis" sigue siendo miembro del proyecto "APP", no admin
