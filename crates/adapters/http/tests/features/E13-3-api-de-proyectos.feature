# language: es
@E13-3
Característica: Usar los proyectos desde el navegador
  Como usuario
  quiero crear proyectos, verlos y gestionar sus miembros desde el navegador,
  conectado al servidor.

  Las rutas cuelgan de la organización y llevan el identificador del
  proyecto y de la cuenta, no la clave ni el nombre de usuario (D30). El
  adaptador solo autentica: quien decide si se puede es cada caso de uso
  (D27). Los errores llevan un código estable.

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-11-17T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador

  # --- Crear (E2-1) ---

  @E2-1
  Escenario: Un miembro de la organización crea un proyecto Scrum y queda como su admin
    Cuando "luis" crea el proyecto "Aplicación móvil" con la clave "APP" y la plantilla "scrum"
    Entonces el servidor responde 201
    Y la respuesta trae el identificador del proyecto y la clave "APP"
    Y "luis" ve el proyecto "APP" entre los suyos con el papel "admin"

  @E2-1
  Esquema del escenario: El proyecto se crea en el idioma de la interfaz
    Cuando "luis" crea el proyecto "Aplicación móvil" con la clave "APP" y la plantilla "scrum" en el idioma "<idioma>"
    Entonces el servidor responde 201
    Y el proyecto se creó en el idioma "<idioma>"

    Ejemplos:
      | idioma |
      | es     |
      | en     |

  @E2-1
  Escenario: Sin idioma, el proyecto se crea en español
    Cuando "luis" crea el proyecto "Aplicación móvil" con la clave "APP" y la plantilla "scrum"
    Entonces el servidor responde 201
    Y el proyecto se creó en el idioma "es"

  @E2-1
  Escenario: Un idioma que el producto no habla se rechaza
    Cuando "luis" crea el proyecto "Aplicación móvil" con la clave "APP" y la plantilla "scrum" en el idioma "fr"
    Entonces el servidor responde 422 con el error "unknown_language"

  @E2-1
  Escenario: Una clave que ya tiene otro proyecto de la organización es un conflicto
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "sara" crea el proyecto "Otra" con la clave "APP" y la plantilla "scrum"
    Entonces el servidor responde 409 con el error "project_key_taken"

  @E2-1
  Esquema del escenario: Un dato que no cumple las reglas se rechaza con su código
    Cuando "luis" crea el proyecto "<nombre>" con la clave "<clave>" y la plantilla "<plantilla>"
    Entonces el servidor responde 422 con el error "<error>"

    Ejemplos:
      | nombre           | clave       | plantilla | error                         |
      |                  | APP         | scrum     | project_name_missing          |
      | Aplicación móvil | A           | scrum     | project_key_too_short         |
      | Aplicación móvil | APPMOVILNUE | scrum     | project_key_too_long          |
      | Aplicación móvil | AP-P        | scrum     | project_key_invalid_character |
      | Aplicación móvil | 1APP        | scrum     | project_key_starts_with_digit |
      | Aplicación móvil | APP         | kanban    | template_not_available        |

  @E2-1
  Escenario: Sin sesión no se crea nada
    Cuando un navegador sin sesión crea el proyecto "Aplicación móvil" con la clave "APP" en "Ceiba"
    Entonces el servidor responde 401 con el error "invalid_session"

  @E2-1
  Escenario: En una organización ajena o que no existe se responde igual
    Cuando "luis" crea un proyecto en una organización que no existe
    Entonces el servidor responde 403 con el error "not_allowed"

  # --- Ver y abrir (E2-2) ---

  @E2-2
  Escenario: Cada persona ve solo sus proyectos, ordenados por clave
    Dado que "luis" creó el proyecto "Web" con la clave "WEB"
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "sara" creó el proyecto "Datos" con la clave "DAT"
    Cuando "luis" consulta sus proyectos
    Entonces el servidor responde 200
    Y la respuesta trae estos proyectos:
      | clave | nombre           | papel |
      | APP   | Aplicación móvil | admin |
      | WEB   | Web              | admin |
    Y la respuesta no se puede guardar en caché

  @E2-2
  Escenario: Un miembro abre el proyecto y ve su papel en él
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "luis" abre el proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae el proyecto "Aplicación móvil" con la clave "APP", la plantilla "scrum" y el papel "admin"
    Y la respuesta no se puede guardar en caché

  @E2-2
  Escenario: Quien no es miembro no abre el proyecto ni sabe si existe
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "sara" abre el proyecto "APP"
    Entonces el servidor responde 404 con el error "project_not_found"

  @E2-2
  Escenario: Un proyecto que no existe responde igual que uno ajeno
    Cuando "sara" abre un proyecto que no existe
    Entonces el servidor responde 404 con el error "project_not_found"

  # --- Miembros (E3-1, E3-2) ---

  @E3-1
  Escenario: El admin del proyecto añade a alguien de la organización y esa persona lo ve
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "luis" añade a "sara" al proyecto "APP" con el papel "member"
    Entonces el servidor responde 201
    Y "sara" ve el proyecto "APP" entre los suyos con el papel "member"

  @E3-1
  Escenario: Los miembros del proyecto se ven con su papel
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "read_only"
    Cuando "sara" consulta los miembros del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae estos miembros:
      | miembro | papel     |
      | luis    | admin     |
      | sara    | read_only |
    Y la respuesta no se puede guardar en caché

  @E3-1 @E3-3
  Escenario: Quien no es admin del proyecto no añade a nadie
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Cuando "sara" añade a "ana" al proyecto "APP" con el papel "member"
    Entonces el servidor responde 403 con el error "not_allowed"

  @E3-1
  Escenario: No se añade dos veces a la misma persona
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Cuando "luis" añade a "sara" al proyecto "APP" con el papel "admin"
    Entonces el servidor responde 409 con el error "already_project_member"

  @E3-1
  Escenario: No se añade a quien ya no puede trabajar en la organización
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "ana" expulsó a "sara" de "Ceiba"
    Cuando "luis" añade a "sara" al proyecto "APP" con el papel "member"
    Entonces el servidor responde 422 con el error "account_not_in_organization"

  @E3-2
  Escenario: Un papel que no existe se rechaza con su código
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "luis" añade a "sara" al proyecto "APP" con el papel "owner"
    Entonces el servidor responde 422 con el error "unknown_project_role"

  @E3-2
  Escenario: El admin cambia el papel de un miembro
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Cuando "luis" cambia el papel de "sara" en el proyecto "APP" a "admin"
    Entonces el servidor responde 204
    Y "sara" ve el proyecto "APP" entre los suyos con el papel "admin"

  @E3-2
  Escenario: Dar el papel que ya tiene es un conflicto
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Cuando "luis" cambia el papel de "sara" en el proyecto "APP" a "member"
    Entonces el servidor responde 409 con el error "same_project_role"

  @E3-1
  Escenario: El admin quita a un miembro y esa persona deja de verlo
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Cuando "luis" quita a "sara" del proyecto "APP"
    Entonces el servidor responde 204
    Y "sara" abre el proyecto "APP" y el servidor responde 404 con el error "project_not_found"

  @E3-1
  Escenario: Quitar a quien no es miembro del proyecto
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "luis" quita a "sara" del proyecto "APP"
    Entonces el servidor responde 404 con el error "project_member_not_found"

  @E3-3
  Esquema del escenario: No se deja el proyecto sin admin (E3-3)
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Cuando <acción>
    Entonces el servidor responde 409 con el error "last_project_admin"

    Ejemplos:
      | acción                                                         |
      | "luis" quita a "luis" del proyecto "APP"                       |
      | "luis" cambia el papel de "luis" en el proyecto "APP" a "member" |

  # --- Entrar con el código del proyecto (E3-5, D33) ---

  @E3-5
  Escenario: El admin del proyecto ve su código para compartirlo
    Dado que el próximo código de proyecto generado es "H4NP-7WQC-3MXE"
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "luis" consulta el código del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae el código del proyecto "H4NP-7WQC-3MXE"
    Y la respuesta no se puede guardar en caché

  @E3-5 @E3-3
  Escenario: Quien no es admin del proyecto no ve su código
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Cuando "sara" consulta el código del proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"

  @E3-5
  Escenario: El admin regenera el código y recibe el nuevo
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que el próximo código de proyecto generado es "R8KD-5TJV-2GLA"
    Cuando "luis" regenera el código del proyecto "APP"
    Entonces el servidor responde 200
    Y la respuesta trae el código del proyecto "R8KD-5TJV-2GLA"

  @E3-5
  Escenario: Un miembro de la organización entra con el código y queda como miembro
    Dado que el próximo código de proyecto generado es "H4NP-7WQC-3MXE"
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "sara" entra con el código de proyecto "h4np 7wqc 3mxe"
    Entonces el servidor responde 201
    Y la respuesta trae el proyecto "Aplicación móvil" con la clave "APP", la plantilla "scrum" y el papel "member"
    Y "sara" ve el proyecto "APP" entre los suyos con el papel "member"

  @E3-5
  Escenario: Un código que no es de ningún proyecto se rechaza con su código
    Cuando "sara" entra con el código de proyecto "AAAA-BBBB-CCCC"
    Entonces el servidor responde 422 con el error "invalid_project_code"

  @E3-5
  Escenario: Quien ya es miembro no entra otra vez
    Dado que el próximo código de proyecto generado es "H4NP-7WQC-3MXE"
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Cuando "luis" entra con el código de proyecto "H4NP-7WQC-3MXE"
    Entonces el servidor responde 409 con el error "already_project_member"

  @E3-5
  Escenario: A quien el admin quitó del proyecto el código no le deja volver
    Dado que el próximo código de proyecto generado es "H4NP-7WQC-3MXE"
    Y que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "luis" quitó a "sara" del proyecto "APP"
    Cuando "sara" entra con el código de proyecto "H4NP-7WQC-3MXE"
    Entonces el servidor responde 403 con el error "removed_from_project"

  # --- La organización manda (D25) ---

  @E3-3
  Escenario: Quien fue expulsado de la organización ya no abre sus proyectos
    Dado que "luis" creó el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" añadió a "sara" al proyecto "APP" con el papel "member"
    Y que "ana" expulsó a "sara" de "Ceiba"
    Cuando "sara" abre el proyecto "APP"
    Entonces el servidor responde 403 con el error "not_allowed"
