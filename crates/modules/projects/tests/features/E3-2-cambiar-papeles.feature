# language: es
@E3-2
Característica: Dar a cada persona un papel en el proyecto
  Como admin del proyecto
  quiero dar a cada persona un papel (admin, miembro o solo lectura).

  El papel se elige al añadir a alguien (E3-1) y un admin del proyecto lo
  cambia después. Cambiarlo pasa por las mismas reglas que añadir y quitar
  (D25): el proyecto conserva siempre un admin que cuente, de dos cambios
  a la vez solo se guarda uno, y quien actúa necesita seguir pudiendo
  hacerlo cuando se guarda el cambio. Solo se cambia el papel de quien es
  miembro y cuyo acceso sigue valiendo: a quien fue expulsado de la
  organización, o readmitido después, hay que volver a añadirlo.

  Antecedentes:
    Dado la organización "Acme"
    Y que "ana" es el owner de "Acme"
    Y que "marta" puede crear proyectos en "Acme"
    Y que "luis" pertenece a "Acme"
    Y que "sara" pertenece a "Acme"
    Y que "marta" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"

  # Cambiar el papel

  Escenario: El admin del proyecto cambia el papel de un miembro
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "marta" cambia el papel de "luis" en el proyecto "APP" a solo lectura
    Entonces "luis" es solo lectura del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros
    Y se emite el evento "MemberRoleChanged" del proyecto "APP" por "marta" para "luis" como solo lectura

  Esquema del escenario: Se pasa de cualquier papel a cualquier otro
    Dado que "marta" añadió a "luis" al proyecto "APP" como <antes>
    Cuando "marta" cambia el papel de "luis" en el proyecto "APP" a <después>
    Entonces "luis" es <después> del proyecto "APP"

    Ejemplos:
      | antes        | después      |
      | miembro      | admin        |
      | miembro      | solo lectura |
      | solo lectura | admin        |
      | solo lectura | miembro      |
      | admin        | miembro      |
      | admin        | solo lectura |

  Escenario: Quien cambia de papel lo ve en sus proyectos
    Dado que "marta" añadió a "luis" al proyecto "APP" como solo lectura
    Cuando "marta" cambia el papel de "luis" en el proyecto "APP" a admin
    Y "luis" consulta sus proyectos en "Acme"
    Entonces ve estos proyectos:
      | clave | nombre           | papel |
      | APP   | Aplicación móvil | admin |

  Escenario: El evento lleva el momento en que cambió el papel
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que el reloj marca "2026-11-15T10:00:00Z"
    Cuando "marta" cambia el papel de "luis" en el proyecto "APP" a admin
    Entonces el evento "MemberRoleChanged" lleva el momento "2026-11-15T10:00:00Z"

  Escenario: Quien pasa a admin ya puede gestionar los miembros
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que "marta" cambió el papel de "luis" en el proyecto "APP" a admin
    Cuando "luis" añade a "sara" al proyecto "APP" como miembro
    Entonces "sara" es miembro del proyecto "APP"

  Escenario: Quien deja de ser admin ya no gestiona los miembros
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "marta" cambió el papel de "luis" en el proyecto "APP" a miembro
    Cuando "luis" añade a "sara" al proyecto "APP" como miembro
    Entonces la operación se rechaza porque no tiene permiso
    Y "sara" no es miembro del proyecto "APP"

  # Quién puede cambiarlo

  Esquema del escenario: Solo un admin del proyecto cambia papeles
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Y que "marta" añadió a "sara" al proyecto "APP" como miembro
    Cuando "luis" cambia el papel de "sara" en el proyecto "APP" a solo lectura
    Entonces la operación se rechaza porque no tiene permiso
    Y "sara" es miembro del proyecto "APP"
    Y no se emite el evento "MemberRoleChanged"

    Ejemplos:
      | papel        |
      | miembro      |
      | solo lectura |

  Esquema del escenario: Nadie se sube el papel a sí mismo
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Cuando "luis" cambia el papel de "luis" en el proyecto "APP" a admin
    Entonces la operación se rechaza porque no tiene permiso
    Y "luis" es <papel> del proyecto "APP"

    Ejemplos:
      | papel        |
      | miembro      |
      | solo lectura |

  Escenario: Quien no es miembro del proyecto no cambia papeles, y no sabe si existe
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "ana" cambia el papel de "luis" en el proyecto "APP" a admin
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Y "luis" es miembro del proyecto "APP"

  Escenario: Quien ya no puede trabajar en la organización no cambia papeles
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que "marta" ya no puede trabajar en "Acme"
    Cuando "marta" cambia el papel de "luis" en el proyecto "APP" a admin
    Entonces la operación se rechaza porque no tiene permiso
    Y "luis" es miembro del proyecto "APP"

  # A quién se le puede cambiar

  Escenario: No se cambia el papel de quien no es miembro del proyecto
    Cuando "marta" cambia el papel de "luis" en el proyecto "APP" a admin
    Entonces la operación se rechaza porque no es miembro del proyecto
    Y "luis" no es miembro del proyecto "APP"
    Y no se emite el evento "MemberRoleChanged"

  Escenario: Dar el papel que ya tiene no cambia nada
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "marta" cambia el papel de "luis" en el proyecto "APP" a miembro
    Entonces la operación se rechaza porque ya tiene ese papel
    Y "luis" es miembro del proyecto "APP"
    Y no se emite el evento "MemberRoleChanged"

  Escenario: No se cambia el papel de quien fue expulsado de la organización
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Cuando "marta" cambia el papel de "luis" en el proyecto "APP" a admin
    Entonces la operación se rechaza porque no es miembro del proyecto
    Y no se emite el evento "MemberRoleChanged"

  Escenario: No se cambia el papel de un acceso de antes de la readmisión
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Y que "ana" readmitió a "luis" en "Acme" sin que llegue todavía el aviso
    Cuando "marta" cambia el papel de "luis" en el proyecto "APP" a admin
    Entonces la operación se rechaza porque no es miembro del proyecto
    Y no se emite el evento "MemberRoleChanged"

  # Siempre queda un admin

  Escenario: Un admin se baja el papel a sí mismo si queda otro admin
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "marta" cambia el papel de "marta" en el proyecto "APP" a miembro
    Entonces "marta" es miembro del proyecto "APP"
    Y "luis" es admin del proyecto "APP"
    Y se emite el evento "MemberRoleChanged" del proyecto "APP" por "marta" para "marta" como miembro

  Esquema del escenario: No se baja el papel al último admin del proyecto
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "marta" cambia el papel de "marta" en el proyecto "APP" a <papel>
    Entonces la operación se rechaza porque es el último admin del proyecto
    Y "marta" es admin del proyecto "APP"
    Y no se emite el evento "MemberRoleChanged"

    Ejemplos:
      | papel        |
      | miembro      |
      | solo lectura |

  Escenario: No se baja al último admin que vale aunque quede un admin de antes de una readmisión
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Y que "ana" readmitió a "luis" en "Acme" sin que llegue todavía el aviso
    Cuando "marta" cambia el papel de "marta" en el proyecto "APP" a miembro
    Entonces la operación se rechaza porque es el último admin del proyecto
    Y "marta" es admin del proyecto "APP"

  # Cambios a la vez

  Escenario: Dos admins se bajan el papel a la vez el uno al otro y el proyecto conserva un admin
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "marta" y "luis" se bajan a la vez el uno al otro a miembro en el proyecto "APP"
    Entonces solo una de las dos operaciones se acepta
    Y la otra operación se rechaza porque el proyecto cambió mientras tanto
    Y el proyecto "APP" tiene 1 admin
    Y se emite un solo evento "MemberRoleChanged"

  Escenario: Un admin baja el papel a otro mientras este lo quita, y el proyecto conserva un admin
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "marta" baja a "luis" a miembro a la vez que "luis" quita a "marta" del proyecto "APP"
    Entonces solo una de las dos operaciones se acepta
    Y la otra operación se rechaza porque el proyecto cambió mientras tanto
    Y el proyecto "APP" tiene 1 admin

  Escenario: Dos admins dan a la vez papeles distintos a la misma persona y solo vale uno
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "marta" añadió a "sara" al proyecto "APP" como miembro
    Cuando "marta" da a "sara" el papel admin a la vez que "luis" le da el papel solo lectura en el proyecto "APP"
    Entonces solo una de las dos operaciones se acepta
    Y la otra operación se rechaza porque el proyecto cambió mientras tanto
    Y se emite un solo evento "MemberRoleChanged"

  # Expulsión de la organización mientras tanto

  Escenario: Si expulsan al admin mientras cambia un papel, el cambio no se guarda
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "ana" expulsa a "marta" de "Acme" justo después de que "marta" empiece a cambiar el papel de "luis" en el proyecto "APP" a admin
    Entonces la operación se rechaza porque no tiene permiso
    Y "luis" es miembro del proyecto "APP"
    Y no se emite el evento "MemberRoleChanged"

  Escenario: Si expulsan a alguien mientras le cambian el papel, no queda en el proyecto
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "ana" expulsa a "luis" de "Acme" mientras "marta" le cambia el papel en el proyecto "APP" a admin
    Entonces "luis" no es miembro del proyecto "APP"
    Y "marta" es admin del proyecto "APP"
