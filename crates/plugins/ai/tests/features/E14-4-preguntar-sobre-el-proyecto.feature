# language: es
@E14-1 @E14-3 @E14-4
Característica: Preguntar a la IA sobre el proyecto
  Como miembro del proyecto
  quiero resúmenes, respuestas e ideas de historias
  para entender el proyecto y avanzar sin leerlo todo.

  Antecedentes:
    Dado que la organización usa el plugin de IA
    Y que "ana" es "dueña" de la organización
    Y que "luis" es "miembro" de la organización
    Y que "eva" es "miembro" de la organización
    Y que "luis" ve el proyecto "APP" · "Aplicación"
    Y que el proyecto tiene estas tareas:
      | número | tipo  | título             | estado    | terminada | descripción           |
      | 1      | story | Entrar con correo  | En curso  | no        | Con enlace de un uso  |
      | 2      | bug   | El icono se corta  | Por hacer | no        |                       |
      | 3      | task  | Publicar la página | Hecho     | sí        | Ya está en el dominio |
    Y que el proveedor acepta la clave "sk-buena"
    Y que "ana" conectó la IA con la clave "sk-buena" y el modelo "balanced"

  @E14-4
  Escenario: La respuesta sale de lo que hay en el proyecto
    Dado que el modelo contesta "Van dos tareas abiertas."
    Cuando "luis" pregunta "¿Cómo vamos?"
    Entonces la respuesta es "Van dos tareas abiertas."
    Y el modelo recibió "¿Cómo vamos?"
    Y el modelo leyó "APP-1"
    Y el modelo leyó "Entrar con correo"
    Y el modelo leyó "Con enlace de un uso"
    Y el modelo leyó "Publicar la página"
    Y se usó el modelo "balanced" con la clave "sk-buena"

  @E14-4 @E4-9
  Escenario: Sabe qué tareas esperan a otras
    Dado que a la tarea 1 la bloquea la tarea 2
    Cuando "luis" pregunta "¿Qué va primero?"
    Entonces el modelo leyó "blocked by: APP-2"

  @E14-4
  Escenario: Quien no ve el proyecto no pregunta sobre él
    Cuando "eva" pregunta "¿Cómo vamos?"
    Entonces la pregunta se rechaza porque "el proyecto no existe"
    Y el modelo no recibió nada

  @E14-3
  Escenario: De las tareas que se nombran se leen también los comentarios
    Dado que "ana" comentó "Falta decidir el dominio" en la tarea 1
    Y que "ana" comentó "Solo en pantallas pequeñas" en la tarea 2
    Cuando "luis" pregunta "Resume app-1"
    Entonces el modelo leyó "Falta decidir el dominio"
    Y el modelo no leyó "Solo en pantallas pequeñas"

  @E14-3 @E2-4
  Escenario: Una tarea también se nombra con la clave que el proyecto tuvo antes
    Dado que el proyecto tuvo antes la clave "OLD"
    Y que "ana" comentó "Falta decidir el dominio" en la tarea 1
    Cuando "luis" pregunta "Resume old-1, no covid-19"
    Entonces el modelo leyó "Falta decidir el dominio"
    Y el modelo leyó "Keys the project had before APP, with the same numbers: OLD."

  @E14-4
  Escenario: Una conversación recuerda lo dicho
    Dado que ya se dijo:
      | quién     | qué                   |
      | persona   | ¿Qué falta?           |
      | asistente | El inicio y el icono. |
    Cuando "luis" pregunta "¿Cuál va primero?"
    Entonces el modelo recibió "¿Qué falta?"
    Y el modelo recibió "El inicio y el icono."
    Y el modelo recibió "¿Cuál va primero?"

  @E14-1 @E14-3
  Escenario: Las ideas se proponen y no se crea nada
    Dado que el modelo propone estas ideas:
      | tipo  | título                  | descripción                 |
      | story | Recuperar la contraseña | Como persona, quiero volver |
      | task  |                         | Sin título no vale          |
    Cuando "luis" pregunta "Dame ideas"
    Entonces se proponen las ideas "story Recuperar la contraseña"
    Y el proyecto sigue teniendo 3 tareas

  @E14-4
  Escenario: Tras una respuesta muy larga se puede seguir preguntando
    Dado que el asistente ya contestó algo de 45000 letras
    Cuando "luis" pregunta "¿Y después?"
    Entonces el modelo recibió "¿Y después?"
    Y de la respuesta anterior el modelo recibió 40000 letras

  @E14-1
  Escenario: Se puede pedir que cambie las ideas que dio
    Dado que ya se propuso la idea "Recuperar la contraseña"
    Cuando "luis" pregunta "Hazla más corta"
    Entonces el modelo recibió "Recuperar la contraseña"

  @E14-4
  Escenario: En un proyecto muy grande se dice cuántas tareas quedaron fuera
    Dado que el proyecto tiene además 3000 tareas terminadas
    Cuando "luis" pregunta "¿Cómo vamos?"
    Entonces el modelo leyó "Entrar con correo"
    Y la respuesta dice que quedaron tareas fuera
    Y lo que leyó el modelo cabe en el límite

  @E14-4
  Esquema del escenario: Una pregunta que no se puede hacer
    Cuando "luis" pregunta <pregunta>
    Entonces la pregunta se rechaza porque "<motivo>"
    Y el modelo no recibió nada

    Ejemplos:
      | pregunta            | motivo                   |
      | "   "               | la pregunta está vacía   |
      | algo de 4001 letras | la pregunta es muy larga |

  @E14-4
  Escenario: Un proyecto recién creado aún no está listo
    Dado que el proyecto aún se está preparando
    Cuando "luis" pregunta "¿Cómo vamos?"
    Entonces la pregunta se rechaza porque "el proyecto se está preparando"

  @E14-4
  Escenario: Sin conexión se dice
    Dado que "ana" desconectó la IA
    Cuando "luis" pregunta "¿Cómo vamos?"
    Entonces la pregunta se rechaza porque "la IA no está conectada"

  @E14-4
  Escenario: Sin el plugin no se pregunta
    Dado que la organización deja de usar el plugin de IA
    Cuando "luis" pregunta "¿Cómo vamos?"
    Entonces la pregunta se rechaza porque "el plugin no está"

  @E14-4
  Escenario: Con otra clave en la instalación hay que conectarla de nuevo
    Dado que la instalación cambió de clave para cifrar
    Cuando "luis" pregunta "¿Cómo vamos?"
    Entonces la pregunta se rechaza porque "la clave guardada no se puede leer"

  @E14-4
  Esquema del escenario: Lo que sale mal en el proveedor se distingue
    Dado que el proveedor falla con "<fallo>"
    Cuando "luis" pregunta "¿Cómo vamos?"
    Entonces la pregunta se rechaza porque "<motivo>"

    Ejemplos:
      | fallo       | motivo                       |
      | clave       | el proveedor no la acepta    |
      | saldo       | la cuenta no tiene saldo     |
      | límite      | hay demasiadas preguntas     |
      | negativa    | el modelo no quiso contestar |
      | rechazo     | el proveedor no lo admite    |
      | corte       | la respuesta era muy larga   |
      | sin red     | el proveedor no contesta     |

  @E11-3
  Escenario: Un proyecto que lo tiene apagado no se lee
    Dado que el proyecto tiene apagada la IA
    Cuando "luis" pregunta "¿Cómo vamos?"
    Entonces la pregunta se rechaza porque "el plugin no está"
    Y el modelo no recibió nada
    Y "luis" ve la IA apagada en el proyecto

  @E11-3
  Escenario: En el proyecto se ve la misma conexión que en la organización
    Entonces "luis" ve la IA en el proyecto con el modelo "balanced"
    Y "eva" no ve la IA del proyecto, porque no es suyo
