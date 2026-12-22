# language: es
@E13-3
Característica: La entrega de eventos espera más cuando falla el almacenamiento
  Como quien opera el servidor
  quiero que la entrega de eventos no inunde los registros cuando la base
  de datos no responde
  para poder leer qué pasa y que la entrega siga sola cuando vuelva.

  Cada suscriptor tiene su propia espera (D66). Si su pasada entrega un
  lote entero, la siguiente va enseguida; si entrega menos, espera el
  intervalo de un segundo (D29). Si su pasada falla porque no se puede leer
  el almacenamiento, espera un segundo y luego el doble tras cada fallo
  seguido, hasta 30 segundos, y escribe una sola línea de error por pasada
  fallida. La primera pasada que funciona vuelve al intervalo normal y lo
  dice en una línea. Un aviso de que se publicó un evento termina cualquier
  espera, también la de un suscriptor que falla.

  Los suscriptores no se esperan entre sí: uno lento, o que no termina, no
  retrasa a los demás (D67). Un pánico en el código de uno es un fallo más:
  se escribe, el evento se reintenta y la entrega sigue.

  Escenario: Sin fallos, la entrega espera el intervalo normal
    Dado un suscriptor con 3 eventos pendientes
    Cuando la entrega corre durante 10 segundos
    Entonces el suscriptor recibe los 3 eventos en el segundo 0
    Y no se escribe ninguna línea de error

  Escenario: Un lote entero va seguido de otra pasada enseguida
    Dado un suscriptor con 150 eventos pendientes
    Cuando la entrega corre durante 10 segundos
    Entonces el suscriptor recibe los 150 eventos en el segundo 0

  Escenario: Con el almacenamiento caído, cada fallo seguido espera el doble
    Dado un suscriptor con 1 eventos pendientes
    Y que el almacenamiento no responde
    Cuando la entrega corre durante 70 segundos
    Entonces el suscriptor intenta leer en los segundos 0, 1, 3, 7, 15, 31 y 61
    Y se escriben 7 líneas de error de "delivering events failed"
    Y cada una nombra al suscriptor, el número de fallos seguidos y la espera

  Escenario: Cuando el almacenamiento vuelve, la entrega sigue sola
    Dado un suscriptor con 1 eventos pendientes
    Y que el almacenamiento no responde
    Y que el almacenamiento vuelve en el segundo 20
    Cuando la entrega corre durante 70 segundos
    Entonces el suscriptor recibe 1 evento en el segundo 31
    Y se escribe una línea de nivel "info" de "delivering events resumed" tras 5 fallos

  Escenario: Un aviso termina la espera de un suscriptor que falla
    Dado un suscriptor con 1 eventos pendientes
    Y que el almacenamiento no responde
    Y que el almacenamiento vuelve en el segundo 20
    Y que se publica un evento en el segundo 21
    Cuando la entrega corre durante 70 segundos
    Entonces el suscriptor recibe 1 evento en el segundo 21

  Escenario: El fallo de un suscriptor no retrasa a los demás
    Dado un suscriptor con 1 eventos pendientes
    Y otro suscriptor cuyo almacenamiento no responde
    Y que al primero le llega otro evento a los 4500 milisegundos
    Cuando la entrega corre durante 10 segundos
    Entonces el suscriptor recibe 1 evento en el segundo 0
    Y el suscriptor recibe 1 evento en el segundo 5

  Escenario: Un suscriptor que no termina no retrasa a los demás
    Dado otro suscriptor que no termina nunca con su evento
    Y un suscriptor con 1 eventos pendientes
    Y que al primero le llega otro evento a los 4500 milisegundos
    Cuando la entrega corre durante 10 segundos
    Entonces el suscriptor recibe 1 evento en el segundo 0
    Y el suscriptor recibe 1 evento en el segundo 5

  Escenario: Un pánico en un suscriptor no detiene su entrega
    Dado un suscriptor con 3 eventos pendientes
    Y que el suscriptor entra en pánico con el primero
    Y que al primero le llega otro evento a los 4500 milisegundos
    Cuando la entrega corre durante 10 segundos
    Entonces el suscriptor recibe los 2 eventos en el segundo 0
    Y el suscriptor recibe 1 evento en el segundo 5
    Y se escribe una línea de error que dice "a bug in the subscriber"
