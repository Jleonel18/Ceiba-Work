# language: es
@E5-1 @E13-3
Característica: Ver y configurar el flujo de un proyecto desde el navegador
  Como admin del proyecto
  quiero definir los estados del flujo, cada uno con su grupo, y marcar cuál
  es el estado «hecho» por defecto, desde el navegador.

  Las rutas cuelgan del proyecto: `/organizations/{org}/projects/{project}/workflow`
  (D38). Ver el flujo pide poder ver el proyecto; cambiarlo, ser su admin.
  Cada cambio responde con el flujo como quedó guardado. El flujo lo prepara
  la reacción a `ProjectCreated` (D37); hasta entonces se responde
  `workflow_not_prepared`. Las reglas viven en el dominio; aquí se comprueba
  que cada una tiene su código.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-19T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"

  # --- Ver ---

  Escenario: Un miembro ve el flujo y el tablero del proyecto
    Dado que el flujo del proyecto "APP" ya está preparado
    Cuando "sara" consulta el flujo del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae estos estados:
      | estado    | grupo       | hecho por defecto |
      | Por hacer | to_do       | no                |
      | En curso  | in_progress | no                |
      | Hecho     | done        | sí                |
    Y la respuesta trae un tablero "sprint" con las columnas "Por hacer", "En curso" y "Hecho"
    Y la respuesta no se puede guardar en caché

  Escenario: Hasta que se prepara, el flujo responde que todavía no está
    Cuando "luis" consulta el flujo del proyecto "APP"
    Entonces el servidor responde 409 con el error "workflow_not_prepared"

  Escenario: Quien no es miembro no ve el flujo ni sabe si el proyecto existe
    Dado que el flujo del proyecto "APP" ya está preparado
    Cuando "ana" consulta el flujo del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"

  # --- Cambiar ---

  Escenario: El admin del proyecto añade un estado y recibe el flujo guardado
    Dado que el flujo del proyecto "APP" ya está preparado
    Cuando "luis" añade al flujo del proyecto "APP" el estado "En revisión" en el grupo "in_progress"
    Entonces el servidor responde 201
    Y la respuesta trae los estados "Por hacer", "En curso", "Hecho" y "En revisión"

  Escenario: El admin del proyecto renombra un estado
    Dado que el flujo del proyecto "APP" ya está preparado
    Cuando "luis" renombra el estado "En curso" del proyecto "APP" a "Haciendo"
    Entonces el servidor responde 200
    Y la respuesta trae los estados "Por hacer", "Haciendo" y "Hecho"

  Escenario: El admin del proyecto cambia el grupo de un estado
    Dado que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió al flujo del proyecto "APP" el estado "Publicado" en el grupo "in_progress"
    Cuando "luis" pasa el estado "Publicado" del proyecto "APP" al grupo "done"
    Entonces el servidor responde 200
    Y en la respuesta el estado "Publicado" está en el grupo "done"

  Escenario: El admin del proyecto ordena los estados
    Dado que el flujo del proyecto "APP" ya está preparado
    Cuando "luis" ordena los estados del proyecto "APP" así: "Hecho", "En curso", "Por hacer"
    Entonces el servidor responde 200
    Y la respuesta trae los estados "Hecho", "En curso" y "Por hacer"

  Escenario: El admin del proyecto quita un estado
    Dado que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió al flujo del proyecto "APP" el estado "En revisión" en el grupo "in_progress"
    Cuando "luis" quita el estado "En revisión" del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae los estados "Por hacer", "En curso" y "Hecho"

  Escenario: El admin del proyecto elige otro estado hecho por defecto
    Dado que el flujo del proyecto "APP" ya está preparado
    Y que "luis" añadió al flujo del proyecto "APP" el estado "Publicado" en el grupo "done"
    Cuando "luis" marca el estado "Publicado" del proyecto "APP" como hecho por defecto
    Entonces el servidor responde 200
    Y en la respuesta el estado hecho por defecto es "Publicado"

  Escenario: Quien no es admin del proyecto no cambia el flujo
    Dado que el flujo del proyecto "APP" ya está preparado
    Cuando "sara" añade al flujo del proyecto "APP" el estado "En revisión" en el grupo "in_progress"
    Entonces el servidor responde 403 con el error "not_allowed"

  # --- Códigos de error ---

  Esquema del escenario: Un estado que no cumple las reglas se rechaza con su código
    Dado que el flujo del proyecto "APP" ya está preparado
    Cuando "luis" añade al flujo del proyecto "APP" el estado "<nombre>" en el grupo "<grupo>"
    Entonces el servidor responde <estado> con el error "<error>"

    Ejemplos:
      | nombre                                    | grupo       | estado | error                   |
      |                                           | in_progress | 422    | status_name_missing     |
      | a123456789a123456789a123456789a123456789b | in_progress | 422    | status_name_too_long    |
      | hecho                                     | done        | 409    | status_name_taken       |
      | En revisión                               | blocked     | 422    | unknown_status_category |

  Esquema del escenario: Cada regla del flujo tiene su código
    Dado que el flujo del proyecto "APP" ya está preparado
    Cuando "luis" <cambio>
    Entonces el servidor responde <estado> con el error "<error>"

    Ejemplos:
      | cambio                                                              | estado | error                   |
      | quita el estado "Por hacer" del proyecto "APP"                      | 422    | status_group_left_empty |
      | quita el estado "Hecho" del proyecto "APP"                          | 422    | default_done_status     |
      | marca el estado "En curso" del proyecto "APP" como hecho por defecto | 422    | status_not_done         |
      | marca el estado "Hecho" del proyecto "APP" como hecho por defecto   | 409    | already_default_done    |
      | renombra el estado "Hecho" del proyecto "APP" a "Hecho"             | 409    | same_status_name        |
      | pasa el estado "En curso" del proyecto "APP" al grupo "in_progress" | 409    | same_status_category    |
      | ordena los estados del proyecto "APP" así: "Hecho", "Por hacer"     | 422    | incomplete_status_order |
      | ordena los estados del proyecto "APP" así: "Por hacer", "En curso", "Hecho" | 409 | same_status_order |
      | renombra un estado que no existe del proyecto "APP" a "Otro"        | 404    | status_not_found        |
