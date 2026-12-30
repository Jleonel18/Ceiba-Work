# language: es
@E3-4
Característica: Administrar cualquier proyecto de la organización
  Como owner o admin de la organización
  quiero poder administrar cualquier proyecto de mi organización
  para rescatar los que se queden sin admin (D104).

  Quien administra la organización ve todos sus proyectos y entra como admin
  en el que elija: queda como miembro suyo, a la vista de los demás. Mientras
  no entra, el proyecto le sigue respondiendo «no se encuentra».

  Antecedentes:
    Dado la organización "Acme"
    Y que "ana" es el owner de "Acme"
    Y que "marta" pertenece a "Acme"
    Y que "marta" es admin de la organización "Acme"
    Y que "luis" puede crear proyectos en "Acme"
    Y que "sara" pertenece a "Acme"
    Y que "luis" creó en "Acme" el proyecto "Web" con la clave "WEB"
    Y que "luis" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"

  # Ver los proyectos

  Escenario: El owner ve todos los proyectos, también los que no son suyos
    Dado que "luis" añadió a "sara" al proyecto "APP" como miembro
    Y que "luis" añadió a "ana" al proyecto "WEB" como solo lectura
    Cuando "ana" consulta los proyectos de la organización "Acme"
    Entonces ve estos proyectos de la organización:
      | clave | nombre           | miembros | admins | papel        |
      | APP   | Aplicación móvil | 2        | luis   |              |
      | WEB   | Web              | 2        | luis   | solo lectura |

  Escenario: Un admin de la organización también los ve
    Cuando "marta" consulta los proyectos de la organización "Acme"
    Entonces ve estos proyectos de la organización:
      | clave | nombre           | miembros | admins | papel |
      | APP   | Aplicación móvil | 1        | luis   |       |
      | WEB   | Web              | 1        | luis   |       |

  Escenario: Los de otra organización no se ven
    Dado la organización "Globex"
    Y que "pedro" puede crear proyectos en "Globex"
    Y que "pedro" creó en "Globex" el proyecto "Interno" con la clave "INT"
    Cuando "ana" consulta los proyectos de la organización "Acme"
    Entonces ve estos proyectos de la organización:
      | clave | nombre           | miembros | admins | papel |
      | APP   | Aplicación móvil | 1        | luis   |       |
      | WEB   | Web              | 1        | luis   |       |

  Escenario: Los que no tienen un admin que pueda actuar van primero
    Dado que "sara" puede crear proyectos en "Acme"
    Y que "sara" creó en "Acme" el proyecto "Zona" con la clave "ZONA"
    Y que "sara" ya no puede trabajar en "Acme"
    Cuando "ana" consulta los proyectos de la organización "Acme"
    Entonces ve estos proyectos de la organización:
      | clave | nombre           | miembros | admins | papel |
      | ZONA  | Zona             | 0        |        |       |
      | APP   | Aplicación móvil | 1        | luis   |       |
      | WEB   | Web              | 1        | luis   |       |

  Esquema del escenario: Quien no administra la organización no los ve
    Dado la organización "Globex"
    Y que "pedro" es el owner de "Globex"
    Cuando "<persona>" consulta los proyectos de la organización "Acme"
    Entonces la consulta de la organización se rechaza porque no tiene permiso

    Ejemplos:
      | persona |
      | luis    |
      | sara    |
      | pedro   |

  # Entrar como admin

  Esquema del escenario: El owner y los admins entran como admin del proyecto
    Cuando "<persona>" pasa a administrar en "Acme" el proyecto "APP"
    Entonces la operación se acepta
    Y "<persona>" es admin del proyecto "APP"
    Y "luis" es admin del proyecto "APP"
    Y se emite el evento "MemberAdded" del proyecto "APP" por "<persona>" para "<persona>" como admin

    Ejemplos:
      | persona |
      | ana     |
      | marta   |

  Escenario: Quien ya era miembro pasa a admin
    Dado que "luis" añadió a "marta" al proyecto "APP" como solo lectura
    Cuando "marta" pasa a administrar en "Acme" el proyecto "APP"
    Entonces la operación se acepta
    Y "marta" es admin del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros
    Y se emite el evento "MemberRoleChanged" del proyecto "APP" por "marta" para "marta" como admin

  Escenario: Quien ya es admin del proyecto no cambia nada
    Dado que "luis" añadió a "marta" al proyecto "APP" como admin
    Cuando "marta" pasa a administrar en "Acme" el proyecto "APP"
    Entonces la operación se rechaza porque ya es admin del proyecto
    Y no se emite el evento "MemberRoleChanged"

  Escenario: Entra aunque un admin del proyecto la quitara antes
    Dado que "luis" añadió a "marta" al proyecto "APP" como miembro
    Y que "luis" quitó a "marta" del proyecto "APP"
    Cuando "marta" pasa a administrar en "Acme" el proyecto "APP"
    Entonces la operación se acepta
    Y "marta" es admin del proyecto "APP"

  Escenario: Lo que tenía antes de una readmisión se sustituye
    Dado que "luis" añadió a "marta" al proyecto "APP" como miembro
    Y que "ana" expulsó a "marta" de "Acme" sin que llegue todavía el aviso
    Y que "ana" readmitió a "marta" en "Acme" sin que llegue todavía el aviso
    Y que "marta" es admin de la organización "Acme"
    Cuando "marta" pasa a administrar en "Acme" el proyecto "APP"
    Entonces la operación se acepta
    Y "marta" es admin del proyecto "APP"
    Y el proyecto "APP" tiene 2 miembros
    Y se emite el evento "MemberRemoved" del proyecto "APP" por "marta" para "marta"

  Escenario: Rescata un proyecto cuyo único admin ya no puede actuar
    Dado que "luis" añadió a "sara" al proyecto "APP" como miembro
    Y que "luis" ya no puede trabajar en "Acme"
    Cuando "marta" pasa a administrar en "Acme" el proyecto "APP"
    Entonces la operación se acepta
    Cuando "marta" cambia el papel de "sara" en el proyecto "APP" a admin
    Entonces la operación se acepta
    Y "sara" es admin del proyecto "APP"

  Escenario: Pedirlo dos veces a la vez solo cuenta una
    Cuando "marta" pasa a administrar dos veces a la vez en "Acme" el proyecto "APP"
    Entonces solo una de las dos operaciones se acepta
    Y la otra operación se rechaza porque ya es admin del proyecto
    Y se emite un solo evento "MemberAdded"

  # Quién no puede

  Escenario: Un miembro de la organización no puede, ni siendo del proyecto
    Dado que "luis" añadió a "sara" al proyecto "APP" como miembro
    Cuando "sara" pasa a administrar en "Acme" el proyecto "APP"
    Entonces la operación se rechaza porque no tiene permiso
    Y "sara" es miembro del proyecto "APP"

  Escenario: Un proyecto de otra organización no se encuentra
    Dado la organización "Globex"
    Y que "pedro" puede crear proyectos en "Globex"
    Y que "pedro" creó en "Globex" el proyecto "Interno" con la clave "INT"
    Cuando "ana" pasa a administrar en "Acme" el proyecto "INT"
    Entonces la operación se rechaza porque el proyecto no se encuentra
    Y "ana" no es miembro del proyecto "INT"

  Escenario: Mientras no entra, el proyecto no se encuentra
    Cuando "ana" abre en "Acme" el proyecto "APP"
    Entonces la apertura se rechaza porque el proyecto no se encuentra

  # Cuando deja de administrar la organización

  Escenario: Quien deja de ser admin conserva los proyectos en los que entró
    Dado que "marta" pasó a administrar en "Acme" el proyecto "APP"
    Y que "marta" dejó de ser admin de la organización "Acme"
    Cuando "marta" abre en "Acme" el proyecto "APP"
    Entonces abre el proyecto "APP" con el nombre "Aplicación móvil"
    Y su papel en el proyecto es admin

  Escenario: Si además sale del proyecto, ya no puede volver a administrarlo
    Dado que "marta" pasó a administrar en "Acme" el proyecto "APP"
    Y que "marta" dejó de ser admin de la organización "Acme"
    Y que "marta" quitó a "marta" del proyecto "APP"
    Cuando "marta" pasa a administrar en "Acme" el proyecto "APP"
    Entonces la operación se rechaza porque no tiene permiso
    Y "marta" no es miembro del proyecto "APP"

  Escenario: A quien expulsan justo después de entrar no le sirve de nada
    Dado que "marta" pasó a administrar en "Acme" el proyecto "APP"
    Y que "ana" expulsó a "marta" de "Acme" sin que llegue todavía el aviso
    Cuando "marta" abre en "Acme" el proyecto "APP"
    Entonces la apertura se rechaza porque no tiene permiso

  Escenario: A quien expulsan mientras entra no se le guarda
    Cuando expulsan a "marta" de "Acme" mientras pasa a administrar el proyecto "APP"
    Entonces la operación se rechaza porque no tiene permiso
    Y "marta" no es miembro del proyecto "APP"
