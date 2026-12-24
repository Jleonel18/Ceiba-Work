# language: es
@E2-7 @E13-3
Característica: Crear proyectos desde cada plantilla por la API
  Como miembro de la organización
  quiero crear un proyecto desde las plantillas Kanban y seguimiento de
  errores, además de Scrum, para empezar con los estados que necesita ese
  trabajo.

  En el cuerpo son `scrum`, `kanban` y `bugs`; cualquier otra palabra es
  `template_not_available` (D30, D83).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el reloj del servidor marca "2026-12-24T15:00:00Z"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "luis" y "sara" se registraron en "Ceiba" con el código del equipo
    Y que "ana", "luis" y "sara" iniciaron sesión, cada uno en su navegador

  Esquema del escenario: El proyecto se abre con su plantilla y con sus columnas
    Cuando "luis" crea el proyecto "Soporte" con la clave "SOP" y la plantilla "<plantilla>"
    Entonces el servidor responde 201
    Cuando "luis" abre el proyecto "SOP"
    Entonces la respuesta trae el proyecto "Soporte" con la clave "SOP", la plantilla "<plantilla>" y el papel "admin"
    Dado que el flujo del proyecto "SOP" ya está preparado
    Cuando "luis" consulta el flujo del proyecto "SOP"
    Entonces el servidor responde 200
    Y la respuesta trae los estados <estados>

    Ejemplos:
      | plantilla | estados                                                                              |
      | scrum     | "Por hacer", "En curso" y "Hecho"                                                    |
      | kanban    | "Pendiente", "Listo para empezar", "En curso", "En revisión" y "Hecho"               |
      | bugs      | "Nuevo", "Confirmado", "En curso", "Por verificar", "Resuelto" y "Descartado"        |
