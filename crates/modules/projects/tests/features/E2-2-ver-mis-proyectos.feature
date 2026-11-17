# language: es
@E2-2
Característica: Ver mis proyectos y cambiar de uno a otro
  Como usuario
  quiero ver mis proyectos y cambiar de uno a otro.

  Se ven los proyectos de una organización de los que uno es miembro. Si
  alguien puede trabajar en la organización lo decide el módulo de
  identidad; aquí la organización solo responde sí o no (D24).

  Antecedentes:
    Dado la organización "Acme"
    Y que "ana" puede crear proyectos en "Acme"
    Y que "luis" puede crear proyectos en "Acme"
    Y que "ana" creó en "Acme" el proyecto "Web corporativa" con la clave "WEB"
    Y que "ana" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"
    Y que "luis" creó en "Acme" el proyecto "API pública" con la clave "API"

  Escenario: Veo los proyectos de los que soy miembro, ordenados por clave
    Cuando "ana" consulta sus proyectos en "Acme"
    Entonces ve estos proyectos:
      | clave | nombre           | papel |
      | APP   | Aplicación móvil | admin |
      | WEB   | Web corporativa  | admin |

  Escenario: No veo los proyectos de los que no soy miembro
    Cuando "luis" consulta sus proyectos en "Acme"
    Entonces ve estos proyectos:
      | clave | nombre      | papel |
      | API   | API pública | admin |

  Escenario: Quien no es miembro de ningún proyecto no ve ninguno
    Dado que "marta" puede crear proyectos en "Acme"
    Cuando "marta" consulta sus proyectos en "Acme"
    Entonces no ve ningún proyecto

  Escenario: Los proyectos de otra organización no aparecen
    Dado la organización "Globex"
    Y que "ana" puede crear proyectos en "Globex"
    Y que "ana" creó en "Globex" el proyecto "Proyecto de Globex" con la clave "GLX"
    Cuando "ana" consulta sus proyectos en "Acme"
    Entonces ve estos proyectos:
      | clave | nombre           | papel |
      | APP   | Aplicación móvil | admin |
      | WEB   | Web corporativa  | admin |

  Escenario: Quien ya no puede trabajar en la organización no ve sus proyectos
    Dado que "ana" ya no puede trabajar en "Acme"
    Cuando "ana" consulta sus proyectos en "Acme"
    Entonces la consulta se rechaza porque no tiene permiso

  Escenario: Cambio a otro de mis proyectos
    Cuando "ana" abre en "Acme" el proyecto "WEB"
    Entonces abre el proyecto "WEB" con el nombre "Web corporativa"
    Y su papel en el proyecto es admin

  Escenario: Abro un proyecto escribiendo su clave en minúsculas
    Cuando "ana" abre en "Acme" el proyecto "web"
    Entonces abre el proyecto "WEB" con el nombre "Web corporativa"

  Escenario: Abro el proyecto de la organización en la que estoy
    Dado la organización "Globex"
    Y que "ana" puede crear proyectos en "Globex"
    Y que "ana" creó en "Globex" el proyecto "Aplicación de Globex" con la clave "APP"
    Cuando "ana" abre en "Globex" el proyecto "APP"
    Entonces abre el proyecto "APP" con el nombre "Aplicación de Globex"

  # La API abre el proyecto por su identificador, no por su clave (D30).

  Escenario: Abro un proyecto por su identificador
    Cuando "ana" abre en "Acme" por su identificador el proyecto "WEB" de "Acme"
    Entonces abre el proyecto "WEB" con el nombre "Web corporativa"
    Y su papel en el proyecto es admin

  Escenario: El identificador de un proyecto de otra organización no abre nada
    Dado la organización "Globex"
    Y que "ana" puede crear proyectos en "Globex"
    Y que "ana" creó en "Globex" el proyecto "Aplicación de Globex" con la clave "APP"
    Cuando "ana" abre en "Acme" por su identificador el proyecto "APP" de "Globex"
    Entonces la apertura se rechaza porque el proyecto no se encuentra

  Escenario: Por su identificador tampoco se abre un proyecto que no es mío
    Cuando "luis" abre en "Acme" por su identificador el proyecto "APP" de "Acme"
    Entonces la apertura se rechaza porque el proyecto no se encuentra

  Esquema del escenario: No se abre un proyecto que no es mío, y no se distingue de uno que no existe
    Cuando "luis" abre en "Acme" el proyecto "<clave>"
    Entonces la apertura se rechaza porque el proyecto no se encuentra

    Ejemplos:
      | clave |
      | APP   |
      | NOPE  |
      | 1     |

  Escenario: Quien ya no puede trabajar en la organización no abre sus proyectos
    Dado que "ana" ya no puede trabajar en "Acme"
    Cuando "ana" abre en "Acme" el proyecto "APP"
    Entonces la apertura se rechaza porque no tiene permiso
