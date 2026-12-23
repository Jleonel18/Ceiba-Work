# language: es
@E12-2
Característica: Ver en cada tarea su trabajo de GitHub
  Como miembro
  quiero ver las ramas, los commits y los PR vinculados a una tarea por su clave
  para saber cómo va sin salir del tablero.

  Antecedentes:
    Dado que la organización usa el plugin de GitHub
    Y que "ana" es admin del proyecto "TIE"
    Y que "luis" es miembro del proyecto "TIE"
    Y que en GitHub existe el repositorio "acme/Tienda", que abre el token "gh-bueno"
    Y que "ana" conectó "acme/tienda" con el token "gh-bueno"

  Escenario: Una rama, un commit y un PR que nombran la tarea
    Dado que en GitHub hay una rama "feature/TIE-12-pagar"
    Y que en GitHub hay un commit "TIE-12 Acepta tarjetas" en la rama principal
    Y que en GitHub hay un PR 7 "Pagar con tarjeta (TIE-12)" abierto
    Cuando se sincroniza
    Entonces "luis" ve en la tarea 12:
      | tipo   | texto                      |
      | PR     | Pagar con tarjeta (TIE-12) |
      | rama   | feature/TIE-12-pagar       |
      | commit | TIE-12 Acepta tarjetas     |

  Escenario: Un PR se vincula también por su rama y por sus commits
    Dado que en GitHub hay un PR 7 "Pagar con tarjeta" abierto desde la rama "tie-12-pagar"
    Y que el PR 7 tiene un commit "Corrige TIE-13"
    Cuando se sincroniza
    Entonces "luis" ve en la tarea 12:
      | tipo | texto             |
      | PR   | Pagar con tarjeta |
    Y "luis" ve en la tarea 13:
      | tipo   | texto             |
      | PR     | Pagar con tarjeta |
      | commit | Corrige TIE-13    |

  Escenario: El PR dice cómo van sus comprobaciones y su revisión
    Dado que en GitHub hay un PR 7 "TIE-12 Pagar" abierto
    Y que el PR 7 tiene las comprobaciones "failure" y la revisión "approved"
    Cuando se sincroniza
    Entonces "luis" ve el PR 7 en la tarea 12 "open" con las comprobaciones "failure" y la revisión "approved"
    Cuando el PR 7 se fusiona
    Y se sincroniza
    Entonces "luis" ve el PR 7 en la tarea 12 "merged" con las comprobaciones "failure" y la revisión "approved"

  Esquema del escenario: Qué nombra una tarea
    Dado que en GitHub hay un commit "<mensaje>" en la rama principal
    Cuando se sincroniza
    Entonces "luis" <ve> algo en la tarea 12

    Ejemplos:
      | mensaje              | ve    |
      | arregla tie-12       | ve    |
      | (TIE-12): arregla    | ve    |
      | TIE-1, TIE-12 y más  | ve    |
      | TIE-123              | no ve |
      | TIE-12b              | no ve |
      | XTIE-12              | no ve |
      | TIE12                | no ve |
      | TIE-012              | no ve |
      | WEB-12               | no ve |

  Escenario: Una clave que el proyecto tuvo antes sigue sirviendo
    Dado que el proyecto tuvo antes la clave "SHOP"
    Y que en GitHub hay un commit "SHOP-12 Acepta tarjetas" en la rama principal
    Cuando se sincroniza
    Entonces "luis" ve algo en la tarea 12

  Escenario: Una rama borrada deja de verse y un PR que ya no nombra la tarea también
    Dado que en GitHub hay una rama "feature/TIE-12-pagar"
    Y que en GitHub hay un PR 7 "TIE-12 Pagar" abierto
    Cuando se sincroniza
    Y en GitHub se borra la rama "feature/TIE-12-pagar"
    Y en GitHub el PR 7 pasa a llamarse "Pagar"
    Y se sincroniza
    Entonces "luis" no ve algo en la tarea 12

  Escenario: Desconectar el repositorio quita lo suyo de las tareas
    Dado que en GitHub hay una rama "feature/TIE-12-pagar"
    Cuando se sincroniza
    Y "ana" desconecta "acme/Tienda"
    Entonces "luis" no ve algo en la tarea 12

  Escenario: Quien no puede ver el proyecto no ve nada
    Dado que en GitHub hay una rama "feature/TIE-12-pagar"
    Cuando se sincroniza
    Entonces para "eva" la tarea 12 no existe

  Escenario: Sin el plugin la tarea no dice nada de GitHub
    Dado que en GitHub hay una rama "feature/TIE-12-pagar"
    Cuando se sincroniza
    Y la organización deja de usar el plugin de GitHub
    Entonces "luis" no ve nada de GitHub en la tarea 12
