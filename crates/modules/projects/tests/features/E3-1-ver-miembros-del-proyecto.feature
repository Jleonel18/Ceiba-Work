# language: es
@E3-1
Característica: Ver los miembros del proyecto
  Como miembro del proyecto
  quiero ver quién pertenece a él y con qué papel,
  para saber a quién añadir, quitar o cambiar de papel.

  Lo puede ver cualquier miembro cuyo acceso cuenta, también quien es de
  solo lectura. Quien no es miembro recibe «no se encuentra», como al
  abrirlo (D24). Solo aparecen las membresías que cuentan: una concedida
  antes de una expulsión o una readmisión no aparece, aunque la limpieza
  todavía no la haya borrado (D25, D30).

  Antecedentes:
    Dado la organización "Acme"
    Y que "ana" es el owner de "Acme"
    Y que "marta" puede crear proyectos en "Acme"
    Y que "luis" pertenece a "Acme"
    Y que "sara" pertenece a "Acme"
    Y que "marta" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"
    Y que "marta" añadió a "luis" al proyecto "APP" como miembro
    Y que "marta" añadió a "sara" al proyecto "APP" como solo lectura

  Escenario: Un miembro ve a todos los miembros del proyecto con su papel
    Cuando "luis" consulta los miembros del proyecto "APP"
    Entonces ve estos miembros:
      | miembro | papel        |
      | marta   | admin        |
      | luis    | miembro      |
      | sara    | solo lectura |

  Escenario: Quien es de solo lectura también los ve
    Cuando "sara" consulta los miembros del proyecto "APP"
    Entonces ve 3 miembros

  Escenario: Quien no es miembro del proyecto no los ve, ni sabe si existe
    Cuando "ana" consulta los miembros del proyecto "APP"
    Entonces la consulta se rechaza porque el proyecto no se encuentra

  Escenario: Quien ya no puede trabajar en la organización no los ve
    Dado que "luis" ya no puede trabajar en "Acme"
    Cuando "luis" consulta los miembros del proyecto "APP"
    Entonces la consulta se rechaza porque no tiene permiso

  Escenario: Un acceso que ya no cuenta no aparece aunque la limpieza no lo haya borrado
    Dado que "sara" fue expulsada de "Acme" y la limpieza todavía no llegó
    Cuando "luis" consulta los miembros del proyecto "APP"
    Entonces ve estos miembros:
      | miembro | papel   |
      | marta   | admin   |
      | luis    | miembro |
