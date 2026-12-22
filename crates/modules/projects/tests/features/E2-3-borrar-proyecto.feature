# language: es
@E2-3
Característica: Borrar un proyecto
  Como admin del proyecto
  quiero borrar un proyecto.

  Un proyecto borrado deja de existir para todos a la vez: ni se ve en la
  lista, ni se abre, ni se entra con su código. Sus claves quedan libres.
  Los eventos conservan el historial (D68).

  Antecedentes:
    Dado la organización "Acme"
    Y que "marta" puede crear proyectos en "Acme"
    Y que "luis" pertenece a "Acme"
    Y que "sara" pertenece a "Acme"
    Y que el próximo código del proyecto generado es "H4NP-7WQC-3MXE"
    Y que "marta" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"

  Escenario: El admin borra el proyecto y desaparece para todos
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "marta" borra el proyecto "APP"
    Entonces la operación se acepta
    Y se emite un solo evento "ProjectDeleted"
    Cuando "luis" consulta sus proyectos en "Acme"
    Entonces no ve ningún proyecto
    Cuando "marta" abre en "Acme" el proyecto "APP"
    Entonces la apertura se rechaza porque el proyecto no se encuentra

  Escenario: Los demás proyectos siguen igual
    Dado que "marta" creó en "Acme" el proyecto "Web" con la clave "WEB"
    Cuando "marta" borra el proyecto "APP"
    Y "marta" consulta sus proyectos en "Acme"
    Entonces ve estos proyectos:
      | clave | nombre | papel |
      | WEB   | Web    | admin |

  Escenario: Su código ya no sirve para entrar
    Cuando "marta" borra el proyecto "APP"
    Y "luis" entra en "Acme" con el código del proyecto "H4NP-7WQC-3MXE"
    Entonces la entrada se rechaza porque el código del proyecto no es correcto

  Esquema del escenario: Sus claves, la actual y las antiguas, quedan libres
    Dado que "marta" cambió el proyecto "APP" a "Tienda" con la clave "TIENDA" y la descripción ""
    Cuando "marta" borra el proyecto "TIENDA"
    Y "marta" crea en "Acme" el proyecto "Nueva" con la clave "<clave>" y la plantilla Scrum
    Entonces el proyecto "<clave>" se llama "Nueva" y no tiene descripción

    Ejemplos:
      | clave  |
      | TIENDA |
      | APP    |

  Esquema del escenario: Solo un admin del proyecto lo borra
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Cuando "luis" borra el proyecto "APP"
    Entonces la operación se rechaza porque no tiene permiso
    Y no se emite el evento "ProjectDeleted"

    Ejemplos:
      | papel        |
      | miembro      |
      | solo lectura |

  Escenario: Quien no es miembro no sabe si el proyecto existe
    Cuando "sara" borra el proyecto "APP"
    Entonces la operación se rechaza porque el proyecto no se encuentra

  Escenario: Dos admins lo borran a la vez y se borra una sola vez
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "marta" y "luis" borran a la vez el proyecto "APP"
    Entonces solo una de las dos operaciones se acepta
    Y la otra operación se rechaza porque el proyecto cambió mientras tanto
    Y se emite un solo evento "ProjectDeleted"
