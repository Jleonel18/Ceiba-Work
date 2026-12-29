# language: es
@E10-2
Característica: Actividad del proyecto
  Como miembro del proyecto
  quiero un registro de su actividad para saber qué ha pasado mientras no miraba.

  La actividad sale del registro de eventos del proyecto (D96): de lo más
  nuevo a lo más viejo, por páginas. Verla pide `ViewProject`, así que
  también la ve quien solo lee. De una tarea eliminada solo queda su
  eliminación, igual que su historial deja de verse (D50).

  Antecedentes:
    Dado que "luis" es miembro del proyecto y "sara" es solo lectura
    Y que ha pasado esto en el proyecto
      | hora  | quién | qué                                               |
      | 09:00 | ana   | creó el proyecto                                  |
      | 09:05 | ana   | añadió a "luis" con el papel "member"             |
      | 09:10 | luis  | creó la tarea 1 "Preparar el servidor"            |
      | 09:20 | luis  | movió la tarea 1 de "Por hacer" a "En curso"      |
      | 09:30 | ana   | cambió "points" de la tarea 1 de "-" a "5"        |
      | 09:40 | ana   | empezó el sprint "Sprint 1"                       |

  Escenario: Se ve de lo más nuevo a lo más viejo, con quién y cuándo
    Cuando "luis" mira la actividad del proyecto
    Entonces ve, en este orden
      | hora  | quién | qué                                               |
      | 09:40 | ana   | empezó el sprint "Sprint 1"                       |
      | 09:30 | ana   | cambió "points" de la tarea 1 de "-" a "5"        |
      | 09:20 | luis  | movió la tarea 1 de "Por hacer" a "En curso"      |
      | 09:10 | luis  | creó la tarea 1 "Preparar el servidor"            |
      | 09:05 | ana   | añadió a "luis" con el papel "member"             |
      | 09:00 | ana   | creó el proyecto                                  |
    Y no hay más actividad

  Escenario: Quien solo lee también la ve
    Cuando "sara" mira la actividad del proyecto
    Entonces ve 6 entradas

  Escenario: Quien no es miembro no encuentra el proyecto
    Cuando "eva" mira la actividad del proyecto
    Entonces no encuentra el proyecto

  Escenario: Quien ya no puede trabajar en la organización no la ve
    Dado que "luis" ya no puede trabajar en la organización
    Cuando "luis" mira la actividad del proyecto
    Entonces no se le permite

  Escenario: Se lee por páginas
    Cuando "luis" mira 4 entradas de la actividad del proyecto
    Entonces ve 4 entradas
    Y hay más actividad
    Cuando "luis" mira las siguientes
    Entonces ve, en este orden
      | hora  | quién | qué                                               |
      | 09:05 | ana   | añadió a "luis" con el papel "member"             |
      | 09:00 | ana   | creó el proyecto                                  |
    Y no hay más actividad

  Escenario: Una página trae 50 entradas si no se pide otra cosa, y 100 como mucho
    Dado que "ana" comentó 120 veces la tarea 1
    Cuando "luis" mira la actividad del proyecto
    Entonces ve 50 entradas
    Y hay más actividad
    Cuando "luis" mira 500 entradas de la actividad del proyecto
    Entonces ve 100 entradas
    Y hay más actividad

  Escenario: De una tarea eliminada solo queda su eliminación
    Dado que a las "09:50" "ana" eliminó la tarea 1 "Preparar el servidor"
    Cuando "luis" mira la actividad del proyecto
    Entonces ve, en este orden
      | hora  | quién | qué                                               |
      | 09:50 | ana   | eliminó la tarea 1 "Preparar el servidor"         |
      | 09:40 | ana   | empezó el sprint "Sprint 1"                       |
      | 09:05 | ana   | añadió a "luis" con el papel "member"             |
      | 09:00 | ana   | creó el proyecto                                  |

  Escenario: Se sigue leyendo aunque se elimine la tarea de la última entrada
    Cuando "luis" mira 3 entradas de la actividad del proyecto
    Y a las "09:50" "ana" elimina la tarea 1 "Preparar el servidor"
    Y "luis" mira las siguientes
    Entonces ve, en este orden
      | hora  | quién | qué                                               |
      | 09:05 | ana   | añadió a "luis" con el papel "member"             |
      | 09:00 | ana   | creó el proyecto                                  |

  Escenario: La actividad de otro proyecto no aparece
    Dado que en otro proyecto "ana" creó el proyecto
    Cuando "luis" mira la actividad del proyecto
    Entonces ve 6 entradas
