# language: es
@E2-7
Característica: Empezar con los estados de la plantilla
  Como miembro de la organización
  quiero crear un proyecto desde las plantillas Kanban y seguimiento de
  errores, además de Scrum, para empezar con los estados que necesita ese
  trabajo.

  La plantilla solo decide con qué estados nace el flujo (D24, D83); después
  el admin del proyecto lo cambia como el de cualquier otro (E5-1). Los de
  Scrum están en E5-1-definir-estados.feature. Elegir entre tablero por
  sprints y Kanban continuo es E5-3: hasta entonces el tablero es el mismo
  con todas, y sin sprint activo muestra todas las tareas.

  Escenario: Un proyecto Kanban nace con un paso para lo que está listo y otro para revisar
    Dado que "marta" creó el proyecto "KAN" con la plantilla Kanban en español
    Cuando "marta" consulta el flujo del proyecto "KAN"
    Entonces ve estos estados:
      | estado             | grupo     | hecho por defecto |
      | Pendiente          | por hacer | no                |
      | Listo para empezar | por hacer | no                |
      | En curso           | en curso  | no                |
      | En revisión        | en curso  | no                |
      | Hecho              | hecho     | sí                |

  Escenario: Un proyecto Kanban creado en inglés recibe los estados en inglés
    Dado que "marta" creó el proyecto "KAN" con la plantilla Kanban en inglés
    Cuando "marta" consulta el flujo del proyecto "KAN"
    Entonces ve estos estados:
      | estado         | grupo     | hecho por defecto |
      | Pending        | por hacer | no                |
      | Ready to start | por hacer | no                |
      | In progress    | en curso  | no                |
      | In review      | en curso  | no                |
      | Done           | hecho     | sí                |

  Escenario: Un proyecto de seguimiento de errores distingue lo resuelto de lo descartado
    Dado que "marta" creó el proyecto "ERR" con la plantilla seguimiento de errores en español
    Cuando "marta" consulta el flujo del proyecto "ERR"
    Entonces ve estos estados:
      | estado        | grupo     | hecho por defecto |
      | Nuevo         | por hacer | no                |
      | Confirmado    | por hacer | no                |
      | En curso      | en curso  | no                |
      | Por verificar | en curso  | no                |
      | Resuelto      | hecho     | sí                |
      | Descartado    | hecho     | no                |

  Escenario: Un proyecto de seguimiento de errores creado en inglés recibe los estados en inglés
    Dado que "marta" creó el proyecto "ERR" con la plantilla seguimiento de errores en inglés
    Cuando "marta" consulta el flujo del proyecto "ERR"
    Entonces ve estos estados:
      | estado      | grupo     | hecho por defecto |
      | New         | por hacer | no                |
      | Confirmed   | por hacer | no                |
      | In progress | en curso  | no                |
      | To verify   | en curso  | no                |
      | Resolved    | hecho     | sí                |
      | Discarded   | hecho     | no                |

  Escenario: El flujo que viene de una plantilla se cambia como cualquier otro
    Dado que "marta" creó el proyecto "KAN" con la plantilla Kanban en español
    Cuando "marta" añade al proyecto "KAN" el estado "En pruebas" en el grupo en curso
    Entonces el flujo del proyecto "KAN" tiene 6 estados
