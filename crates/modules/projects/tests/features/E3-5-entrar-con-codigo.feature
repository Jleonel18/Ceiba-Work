# language: es
@E3-5
Característica: Entrar en un proyecto con su código
  Como miembro de la organización
  quiero entrar en un proyecto de ella con el código del proyecto y quedar
  como miembro; el admin del proyecto puede ver el código para compartirlo
  y regenerarlo.

  Cada proyecto tiene su código desde que se crea, con el mismo formato que
  el código del equipo: 12 caracteres en tres grupos, único en el servidor
  (D33). Solo entra quien puede trabajar en la organización del proyecto, y
  entra siempre como miembro. Un código que no existe, que es de un
  proyecto de otra organización o que ya no vale recibe la misma respuesta,
  para no revelar qué proyectos existen. A quien un admin quitó del
  proyecto (E3-1) el código no le devuelve la entrada: solo un admin puede
  volver a añadirlo. Quien sale del proyecto por una expulsión de la
  organización (D25) y es readmitido sí puede volver a entrar con el código,
  porque no lo quitó un admin del proyecto.

  Antecedentes:
    Dado la organización "Acme"
    Y que "ana" es el owner de "Acme"
    Y que "marta" puede crear proyectos en "Acme"
    Y que "luis" pertenece a "Acme"
    Y que "sara" pertenece a "Acme"
    Y que el próximo código del proyecto generado es "H4NP-7WQC-3MXE"
    Y que "marta" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"

  # El código del proyecto

  Escenario: Crear un proyecto genera su código
    Cuando "marta" consulta el código del proyecto "APP"
    Entonces obtiene el código del proyecto "H4NP-7WQC-3MXE"

  Escenario: Un admin añadido también ve el código
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "luis" consulta el código del proyecto "APP"
    Entonces obtiene el código del proyecto "H4NP-7WQC-3MXE"

  Esquema del escenario: Solo un admin del proyecto ve el código
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Cuando "luis" consulta el código del proyecto "APP"
    Entonces la consulta se rechaza porque no tiene permiso

    Ejemplos:
      | papel        |
      | miembro      |
      | solo lectura |

  Escenario: Quien no es miembro del proyecto no ve el código, y no sabe si existe
    Cuando "ana" consulta el código del proyecto "APP"
    Entonces la consulta se rechaza porque el proyecto no se encuentra

  Escenario: Cada proyecto tiene un código distinto
    Dado que el próximo código del proyecto generado es "R8KD-5TJV-2GLA"
    Y que "marta" creó en "Acme" el proyecto "Web corporativa" con la clave "WEB"
    Cuando "marta" consulta el código del proyecto "WEB"
    Entonces obtiene el código del proyecto "R8KD-5TJV-2GLA"

  # Entrar con el código

  Escenario: Un miembro de la organización entra con el código y queda como miembro
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces entra en el proyecto "APP" con el nombre "Aplicación móvil"
    Y "luis" es miembro del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros
    Y se emite el evento "MemberAdded" del proyecto "APP" por "luis" para "luis" como miembro

  Escenario: Quien entra con el código ve el proyecto entre los suyos
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Y "luis" consulta sus proyectos en "Acme"
    Entonces ve estos proyectos:
      | clave | nombre           | papel   |
      | APP   | Aplicación móvil | miembro |

  Escenario: El owner de la organización también entra como miembro
    Cuando "ana" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces "ana" es miembro del proyecto "APP"

  Escenario: El evento lleva el momento en que entró
    Dado que el reloj marca "2026-11-18T10:00:00Z"
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces el evento "MemberAdded" lleva el momento "2026-11-18T10:00:00Z"

  Esquema del escenario: El código se acepta aunque se escriba en minúsculas o sin guiones
    Cuando "luis" entra en "Acme" con el código del proyecto "<código>"
    Entonces "luis" es miembro del proyecto "APP"

    Ejemplos:
      | código         |
      | h4np-7wqc-3mxe |
      | H4NP7WQC3MXE   |
      | h4np 7wqc 3mxe |

  Esquema del escenario: Se rechaza un código que no existe
    Cuando "luis" entra en "Acme" con el código del proyecto "<código>"
    Entonces la entrada se rechaza porque el código del proyecto no es correcto
    Y "luis" no es miembro del proyecto "APP"
    Y no se emite el evento "MemberAdded" para "luis"

    Ejemplos:
      | código          |
      | AAAA-BBBB-CCCC  |
      | H4NP-7WQC       |
      | no-es-un-codigo |

  Escenario: El código de un proyecto de otra organización recibe la misma respuesta
    Dado la organización "Globex"
    Y que "pedro" puede crear proyectos en "Globex"
    Y que "luis" pertenece a "Globex"
    Y que el próximo código del proyecto generado es "R8KD-5TJV-2GLA"
    Y que "pedro" creó en "Globex" el proyecto "Proyecto de Globex" con la clave "GLX"
    Cuando "luis" entra en "Acme" con el código del proyecto "R8KD-5TJV-2GLA"
    Entonces la entrada se rechaza porque el código del proyecto no es correcto
    Y "luis" no es miembro del proyecto "GLX" de "Globex"

  Escenario: Quien no pertenece a la organización no entra
    Dado la organización "Globex"
    Y que "pedro" pertenece a "Globex"
    Cuando "pedro" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces la entrada se rechaza porque no tiene permiso
    Y el proyecto "APP" tiene 1 miembro

  Escenario: Quien ya no puede trabajar en la organización no entra
    Dado que "luis" ya no puede trabajar en "Acme"
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces la entrada se rechaza porque no tiene permiso
    Y "luis" no es miembro del proyecto "APP"

  Esquema del escenario: Quien ya es miembro no cambia de papel al usar el código
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces la entrada se rechaza porque ya es miembro del proyecto
    Y "luis" es <papel> del proyecto "APP"
    Y se emite un solo evento "MemberAdded" para "luis"

    Ejemplos:
      | papel        |
      | admin        |
      | miembro      |
      | solo lectura |

  # Quien fue quitado del proyecto

  Escenario: A quien un admin quitó del proyecto el código no le devuelve la entrada
    Dado que "luis" entró en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Y que "marta" quitó a "luis" del proyecto "APP"
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces la entrada se rechaza porque lo quitaron del proyecto
    Y "luis" no es miembro del proyecto "APP"

  Escenario: Tampoco con un código regenerado después de quitarlo
    Dado que "luis" entró en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Y que "marta" quitó a "luis" del proyecto "APP"
    Y que el próximo código del proyecto generado es "R8KD-5TJV-2GLA"
    Y que "marta" regeneró el código del proyecto "APP"
    Cuando "luis" entra en "Acme" con el código del proyecto "R8KD-5TJV-2GLA"
    Entonces la entrada se rechaza porque lo quitaron del proyecto

  Escenario: Un admin sí puede volver a añadir a quien quitó
    Dado que "luis" entró en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Y que "marta" quitó a "luis" del proyecto "APP"
    Cuando "marta" añade a "luis" al proyecto "APP" como solo lectura
    Entonces "luis" es solo lectura del proyecto "APP"

  Escenario: A quien se volvió a añadir y se quitó otra vez tampoco le sirve el código
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que "marta" quitó a "luis" del proyecto "APP"
    Y que "marta" añadió a "luis" al proyecto "APP" como solo lectura
    Y que "marta" quitó a "luis" del proyecto "APP"
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces la entrada se rechaza porque lo quitaron del proyecto

  Escenario: Un admin que se quita a sí mismo puede volver a entrar con el código
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "marta" quitó a "marta" del proyecto "APP"
    Cuando "marta" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces "marta" es miembro del proyecto "APP"

  Escenario: Quien salió por una expulsión y fue readmitido puede volver a entrar con el código
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme"
    Y que "ana" readmitió a "luis" en "Acme"
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces "luis" es miembro del proyecto "APP"

  Escenario: Quien conserva un acceso de antes de la readmisión entra con el código
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Y que "ana" readmitió a "luis" en "Acme" sin que llegue todavía el aviso
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces "luis" es miembro del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros
    Y se emite el evento "MemberRemoved" del proyecto "APP" por "luis" para "luis"

  # Regenerar el código

  Escenario: El admin del proyecto regenera el código
    Dado que el próximo código del proyecto generado es "R8KD-5TJV-2GLA"
    Cuando "marta" regenera el código del proyecto "APP"
    Entonces obtiene el código del proyecto nuevo "R8KD-5TJV-2GLA"
    Y el código del proyecto "APP" es "R8KD-5TJV-2GLA"
    Y se emite el evento "ProjectCodeRegenerated" del proyecto "APP" por "marta"

  Escenario: Con el código anterior ya no entra nadie
    Dado que el próximo código del proyecto generado es "R8KD-5TJV-2GLA"
    Y que "marta" regeneró el código del proyecto "APP"
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces la entrada se rechaza porque el código del proyecto no es correcto

  Escenario: Con el código nuevo entra quien lo recibe
    Dado que el próximo código del proyecto generado es "R8KD-5TJV-2GLA"
    Y que "marta" regeneró el código del proyecto "APP"
    Cuando "luis" entra en "Acme" con el código del proyecto "R8KD-5TJV-2GLA"
    Entonces "luis" es miembro del proyecto "APP"

  Escenario: Quienes ya eran miembros siguen en el proyecto
    Dado que "luis" entró en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Y que el próximo código del proyecto generado es "R8KD-5TJV-2GLA"
    Cuando "marta" regenera el código del proyecto "APP"
    Entonces "luis" es miembro del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros

  Esquema del escenario: Solo un admin del proyecto regenera el código
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Cuando "luis" regenera el código del proyecto "APP"
    Entonces la operación se rechaza porque no tiene permiso
    Y el código del proyecto "APP" es "H4NP-7WQC-3MXE"
    Y no se emite el evento "ProjectCodeRegenerated"

    Ejemplos:
      | papel        |
      | miembro      |
      | solo lectura |

  Escenario: Quien no es miembro del proyecto no lo regenera, y no sabe si existe
    Cuando "ana" regenera el código del proyecto "APP"
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Y el código del proyecto "APP" es "H4NP-7WQC-3MXE"

  Escenario: Un admin que ya no puede trabajar en la organización no lo regenera
    Dado que "marta" ya no puede trabajar en "Acme"
    Cuando "marta" regenera el código del proyecto "APP"
    Entonces la operación se rechaza porque no tiene permiso
    Y el código del proyecto "APP" es "H4NP-7WQC-3MXE"

  # Cambios a la vez

  Escenario: Dos admins regeneran el código a la vez y solo uno lo consigue
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que el próximo código del proyecto generado es "R8KD-5TJV-2GLA"
    Cuando "marta" y "luis" regeneran a la vez el código del proyecto "APP"
    Entonces solo una de las dos operaciones se acepta
    Y la otra operación se rechaza porque el proyecto cambió mientras tanto
    Y se emite un solo evento "ProjectCodeRegenerated"

  Escenario: Una entrada con el código anterior que termina después de regenerarlo se rechaza
    Dado que el próximo código del proyecto generado es "R8KD-5TJV-2GLA"
    Cuando "marta" regenera el código del proyecto "APP" mientras "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces la entrada se rechaza porque el código del proyecto no es correcto
    Y "luis" no es miembro del proyecto "APP"

  Escenario: Si lo expulsan mientras entra con el código, no queda en el proyecto
    Cuando "ana" expulsa a "luis" de "Acme" mientras "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces "luis" no es miembro del proyecto "APP"

  Escenario: Dos personas entran a la vez con el código y las dos quedan dentro
    Cuando "luis" y "sara" entran a la vez en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces las dos operaciones se aceptan
    Y "luis" es miembro del proyecto "APP"
    Y "sara" es miembro del proyecto "APP"
    Y el proyecto "APP" tiene 3 miembros

  Escenario: Si un admin lo añade mientras entra con el código, queda con un solo papel
    Cuando "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE" mientras "marta" lo añade al proyecto "APP" como admin
    Entonces solo una de las dos operaciones se acepta
    Y el proyecto "APP" tiene 2 miembros
    Y se emite un solo evento "MemberAdded" para "luis"
