# language: es
@E3-5 @E13-3
Característica: Unirse a un proyecto con su código desde la interfaz web
  Como miembro de la organización
  quiero entrar en un proyecto de ella con el código del proyecto
  y quedar como miembro.

  El código se escribe en un modal que se abre desde Mis proyectos, tenga o
  no proyectos (D32, D33). Se acepta en minúsculas o sin guiones: lo normaliza el servidor, y
  la interfaz lo envía tal como se escribió. Un código que no existe, que es
  de otra organización o que ya no vale recibe el mismo aviso, para no
  revelar proyectos (invalid_project_code).

  Antecedentes:
    Dado la organización "Taller Norte"
    Y que "pedro" pertenece a "Taller Norte"
    Y que "pedro" no participa en ningún proyecto
    Y que en "Taller Norte" existe el proyecto "CEI" · "Ceiba Web" con el código "H4NP-7WQC-3MXE"
    Y que "pedro" ya inició sesión en el navegador
    Y que tiene abierto Mis proyectos

  Escenario: Abrir y cerrar el modal sin cambios
    Cuando pulsa «Unirme con un código»
    Entonces ve el modal para unirse a un proyecto con su código
    Cuando pulsa «Cancelar»
    Entonces el modal se cierra
    Y no se envía ninguna petición para unirse

  Esquema del escenario: Entrar con el código
    Cuando pulsa «Unirme con un código»
    Y escribe el código del proyecto "<código>"
    Y pulsa «Unirme»
    Entonces el modal se cierra
    Y ve estos proyectos:
      | clave | nombre    | tu papel |
      | CEI   | Ceiba Web | Miembro  |

    Ejemplos:
      | código         |
      | H4NP-7WQC-3MXE |
      | h4np-7wqc-3mxe |
      | H4NP7WQC3MXE   |

  Escenario: No se envía un código vacío
    Cuando pulsa «Unirme con un código»
    Y pulsa «Unirme»
    Entonces no se envía ninguna petición para unirse
    Y el campo del código queda señalado como obligatorio

  Esquema del escenario: Avisos al no poder entrar
    Dado que el servidor responde al unirse con el error "<código de error>"
    Cuando pulsa «Unirme con un código»
    Y escribe el código del proyecto "H4NP-7WQC-3MXE"
    Y pulsa «Unirme»
    Entonces ve el aviso <aviso> dentro del modal
    Y el modal sigue abierto con el código escrito

    Ejemplos:
      | código de error        | aviso                                  |
      | invalid_project_code   | de que el código no es correcto        |
      | already_project_member | de que ya es miembro del proyecto      |
      | removed_from_project   | de que un admin lo quitó del proyecto  |
