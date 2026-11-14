# language: es
@E3-1
Característica: Añadir y quitar miembros del proyecto
  Como admin del proyecto
  quiero añadir y quitar miembros del proyecto.

  Solo se añade a quien puede trabajar en la organización; si alguien
  puede lo decide el módulo de identidad, y aquí la organización solo
  responde sí o no (D24). Al quitar a alguien se borra su membresía; su
  historial queda en los eventos (D25). Quien es expulsado de la
  organización sale de todos sus proyectos en ella, y si era el único admin
  de alguno, el owner de la organización queda como admin (D25). Al
  readmitirlo no los recupera: un admin de cada proyecto tiene que volver a
  añadirlo. Un acceso concedido antes de la última admisión en la
  organización ya no vale, aunque la limpieza todavía no lo haya quitado,
  ni cuenta como admin del proyecto. Quien actúa necesita seguir pudiendo
  hacerlo cuando se guarda el cambio, no solo cuando empieza (D25).

  Antecedentes:
    Dado la organización "Acme"
    Y que "ana" es el owner de "Acme"
    Y que "marta" puede crear proyectos en "Acme"
    Y que "luis" pertenece a "Acme"
    Y que "sara" pertenece a "Acme"
    Y que "marta" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"

  # Añadir

  Escenario: El admin del proyecto añade a alguien de la organización
    Cuando "marta" añade a "luis" al proyecto "APP" como miembro
    Entonces "luis" es miembro del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros
    Y se emite el evento "MemberAdded" del proyecto "APP" por "marta" para "luis" como miembro

  Esquema del escenario: Se añade a alguien con cualquiera de los tres papeles
    Cuando "marta" añade a "luis" al proyecto "APP" como <papel>
    Entonces "luis" es <papel> del proyecto "APP"

    Ejemplos:
      | papel        |
      | admin        |
      | miembro      |
      | solo lectura |

  Escenario: Quien es añadido ve el proyecto entre los suyos
    Cuando "marta" añade a "luis" al proyecto "APP" como solo lectura
    Y "luis" consulta sus proyectos en "Acme"
    Entonces ve estos proyectos:
      | clave | nombre           | papel        |
      | APP   | Aplicación móvil | solo lectura |

  Escenario: El evento lleva el momento en que se añadió
    Dado que el reloj marca "2026-11-13T10:00:00Z"
    Cuando "marta" añade a "luis" al proyecto "APP" como miembro
    Entonces el evento "MemberAdded" lleva el momento "2026-11-13T10:00:00Z"

  Esquema del escenario: Solo un admin del proyecto añade miembros
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Cuando "luis" añade a "sara" al proyecto "APP" como miembro
    Entonces la operación se rechaza porque no tiene permiso
    Y "sara" no es miembro del proyecto "APP"
    Y no se emite el evento "MemberAdded" para "sara"

    Ejemplos:
      | papel        |
      | miembro      |
      | solo lectura |

  Escenario: Quien no es miembro del proyecto no añade a nadie, y no sabe si existe
    Cuando "ana" añade a "luis" al proyecto "APP" como miembro
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Y "luis" no es miembro del proyecto "APP"

  Escenario: Quien ya no puede trabajar en la organización no añade a nadie
    Dado que "marta" ya no puede trabajar en "Acme"
    Cuando "marta" añade a "luis" al proyecto "APP" como miembro
    Entonces la operación se rechaza porque no tiene permiso

  Escenario: No se añade a quien no pertenece a la organización
    Dado la organización "Globex"
    Y que "pedro" pertenece a "Globex"
    Cuando "marta" añade a "pedro" al proyecto "APP" como miembro
    Entonces la operación se rechaza porque la cuenta no pertenece a la organización
    Y el proyecto "APP" tiene 1 miembro

  Escenario: No se añade a quien ya no puede trabajar en la organización
    Dado que "luis" ya no puede trabajar en "Acme"
    Cuando "marta" añade a "luis" al proyecto "APP" como miembro
    Entonces la operación se rechaza porque la cuenta no pertenece a la organización

  Escenario: No se añade dos veces a la misma persona
    Dado que "marta" añadió a "luis" al proyecto "APP" como solo lectura
    Cuando "marta" añade a "luis" al proyecto "APP" como admin
    Entonces la operación se rechaza porque ya es miembro del proyecto
    Y "luis" es solo lectura del proyecto "APP"

  # Quitar

  Escenario: El admin del proyecto quita a un miembro
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "marta" quita a "luis" del proyecto "APP"
    Entonces "luis" no es miembro del proyecto "APP"
    Y el proyecto "APP" tiene 1 miembro
    Y se emite el evento "MemberRemoved" del proyecto "APP" por "marta" para "luis"

  Escenario: Quien es quitado ya no ve ni abre el proyecto
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "marta" quita a "luis" del proyecto "APP"
    Y "luis" consulta sus proyectos en "Acme"
    Entonces no ve ningún proyecto
    Cuando "luis" abre en "Acme" el proyecto "APP"
    Entonces la apertura se rechaza porque el proyecto no se encuentra

  Escenario: A quien se quitó se le puede volver a añadir, con otro papel
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "marta" quitó a "luis" del proyecto "APP"
    Cuando "marta" añade a "luis" al proyecto "APP" como solo lectura
    Entonces "luis" es solo lectura del proyecto "APP"

  Escenario: Un admin quita a otro admin
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "marta" quita a "luis" del proyecto "APP"
    Entonces "luis" no es miembro del proyecto "APP"

  Escenario: Un admin se quita a sí mismo si queda otro admin
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "marta" quita a "marta" del proyecto "APP"
    Entonces "marta" no es miembro del proyecto "APP"
    Y "luis" es admin del proyecto "APP"

  Escenario: No se quita al último admin del proyecto
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "marta" quita a "marta" del proyecto "APP"
    Entonces la operación se rechaza porque es el último admin del proyecto
    Y "marta" es admin del proyecto "APP"
    Y no se emite el evento "MemberRemoved"

  Esquema del escenario: Solo un admin del proyecto quita miembros
    Dado que "marta" añadió a "luis" al proyecto "APP" como <papel>
    Y que "marta" añadió a "sara" al proyecto "APP" como miembro
    Cuando "luis" quita a "sara" del proyecto "APP"
    Entonces la operación se rechaza porque no tiene permiso
    Y "sara" es miembro del proyecto "APP"

    Ejemplos:
      | papel        |
      | miembro      |
      | solo lectura |

  Escenario: No se quita a quien no es miembro del proyecto
    Cuando "marta" quita a "luis" del proyecto "APP"
    Entonces la operación se rechaza porque no es miembro del proyecto
    Y no se emite el evento "MemberRemoved"

  Escenario: Dos admins se quitan a la vez el uno al otro y el proyecto conserva un admin
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "marta" y "luis" se quitan a la vez el uno al otro del proyecto "APP"
    Entonces solo una de las dos operaciones se acepta
    Y la otra operación se rechaza porque el proyecto cambió mientras tanto
    Y el proyecto "APP" tiene 1 admin
    Y se emite un solo evento "MemberRemoved"

  # Expulsión de la organización

  Escenario: Quien es expulsado de la organización sale de sus proyectos en ella
    Dado que "marta" creó en "Acme" el proyecto "Web corporativa" con la clave "WEB"
    Y que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que "marta" añadió a "luis" al proyecto "WEB" como solo lectura
    Cuando "ana" expulsa a "luis" de "Acme"
    Entonces "luis" no es miembro del proyecto "APP"
    Y "luis" no es miembro del proyecto "WEB"
    Y se emite el evento "MemberRemoved" del proyecto "APP" por "ana" para "luis"
    Y se emite el evento "MemberRemoved" del proyecto "WEB" por "ana" para "luis"

  Escenario: La expulsión no lo saca de los proyectos de otra organización
    Dado la organización "Globex"
    Y que "luis" puede crear proyectos en "Globex"
    Y que "luis" creó en "Globex" el proyecto "Proyecto de Globex" con la clave "GLX"
    Y que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "ana" expulsa a "luis" de "Acme"
    Entonces "luis" no es miembro del proyecto "APP"
    Y "luis" es admin del proyecto "GLX" de "Globex"

  Escenario: Si el expulsado era el único admin, el owner queda como admin del proyecto
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "ana" expulsa a "marta" de "Acme"
    Entonces "marta" no es miembro del proyecto "APP"
    Y "ana" es admin del proyecto "APP"
    Y "luis" es miembro del proyecto "APP"
    Y se emite el evento "MemberAdded" del proyecto "APP" por "ana" para "ana" como admin

  Escenario: Si el owner ya era miembro del proyecto, pasa a admin
    Dado que "marta" añadió a "ana" al proyecto "APP" como solo lectura
    Cuando "ana" expulsa a "marta" de "Acme"
    Entonces "ana" es admin del proyecto "APP"
    Y el proyecto "APP" tiene 1 miembro
    Y se emite el evento "MemberRoleChanged" del proyecto "APP" por "ana" para "ana" como admin

  Escenario: Si queda otro admin, el owner no entra en el proyecto
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "ana" expulsa a "marta" de "Acme"
    Entonces "ana" no es miembro del proyecto "APP"
    Y "luis" es admin del proyecto "APP"

  Escenario: Los eventos llevan como autor a quien expulsó
    # Aquí "sara" actúa como admin de la organización; quién puede expulsar
    # lo comprueban los escenarios de E1-7 en el módulo de identidad.
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "sara" expulsa a "marta" de "Acme"
    Entonces se emite el evento "MemberRemoved" del proyecto "APP" por "sara" para "marta"
    Y se emite el evento "MemberAdded" del proyecto "APP" por "sara" para "ana" como admin

  Escenario: Si el aviso de la expulsión llega dos veces, solo cuenta una
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando el aviso de que "ana" expulsó a "luis" de "Acme" llega dos veces
    Entonces "luis" no es miembro del proyecto "APP"
    Y se emite un solo evento "MemberRemoved"

  Escenario: Si lo expulsan mientras lo añaden, no queda en el proyecto
    Cuando "ana" expulsa a "luis" de "Acme" mientras "marta" lo añade al proyecto "APP" como miembro
    Entonces "luis" no es miembro del proyecto "APP"

  Escenario: Un aviso de expulsión que llega tarde no quita el acceso que se dio después
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que "ana" expulsó a "luis" de "Acme"
    Y que "ana" readmitió a "luis" en "Acme"
    Y que "marta" añadió a "luis" al proyecto "APP" como solo lectura
    Cuando llega tarde otra vez el aviso de que "ana" expulsó a "luis" de "Acme"
    Entonces "luis" es solo lectura del proyecto "APP"
    Y se emite un solo evento "MemberRemoved"

  Escenario: Si lo readmiten antes de que llegue su expulsión, el acceso de antes ya no vale
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Y que "ana" readmitió a "luis" en "Acme" sin que llegue todavía el aviso
    Cuando "luis" consulta sus proyectos en "Acme"
    Entonces no ve ningún proyecto
    Cuando "luis" añade a "sara" al proyecto "APP" como miembro
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Cuando llega el aviso de que "ana" readmitió a "luis" en "Acme"
    Entonces "luis" no es miembro del proyecto "APP"
    Y "marta" es admin del proyecto "APP"

  Escenario: La limpieza quita los accesos de antes y conserva los que se dieron después de la readmisión
    Dado que "marta" creó en "Acme" el proyecto "Web corporativa" con la clave "WEB"
    Y que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Y que "ana" readmitió a "luis" en "Acme" sin que llegue todavía el aviso
    Y que "marta" añadió a "luis" al proyecto "WEB" como solo lectura
    Cuando llega el aviso de que "ana" expulsó a "luis" de "Acme"
    Entonces "luis" no es miembro del proyecto "APP"
    Y "luis" es solo lectura del proyecto "WEB"

  Escenario: Se puede volver a añadir a quien conserva un acceso de antes de la readmisión
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Y que "ana" readmitió a "luis" en "Acme" sin que llegue todavía el aviso
    Cuando "marta" añade a "luis" al proyecto "APP" como miembro
    Entonces "luis" es miembro del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros

  Escenario: No se quita al último admin que vale aunque quede un admin de antes de una readmisión
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Y que "ana" readmitió a "luis" en "Acme" sin que llegue todavía el aviso
    Cuando "marta" quita a "marta" del proyecto "APP"
    Entonces la operación se rechaza porque es el último admin del proyecto
    Y "marta" es admin del proyecto "APP"

  Escenario: Si expulsan al único admin que vale, el owner entra aunque quede un admin de antes de una readmisión
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme" sin que llegue todavía el aviso
    Y que "ana" readmitió a "luis" en "Acme" sin que llegue todavía el aviso
    Cuando "ana" expulsa a "marta" de "Acme"
    Entonces "ana" es admin del proyecto "APP"

  Escenario: Si expulsan al admin mientras añade a alguien, el alta no se guarda
    Cuando "ana" expulsa a "marta" de "Acme" justo después de que "marta" empiece a añadir a "luis" al proyecto "APP" como admin
    Entonces la operación se rechaza porque no tiene permiso
    Y "luis" no es miembro del proyecto "APP"
    Y no se emite el evento "MemberAdded" para "luis"

  Escenario: Al readmitirlo en la organización no recupera sus proyectos
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Y que "ana" expulsó a "luis" de "Acme"
    Y que "ana" readmitió a "luis" en "Acme"
    Cuando "luis" consulta sus proyectos en "Acme"
    Entonces no ve ningún proyecto
