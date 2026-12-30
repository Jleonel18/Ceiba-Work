# language: es
@E1-10
Característica: Los proyectos de quien desactiva su cuenta
  Como organización
  quiero que ningún proyecto se quede sin un admin que pueda actuar cuando
  alguien desactiva su cuenta, y que esa persona recupere lo suyo al volver
  (D103).

  Nadie sale de sus proyectos: su acceso deja de contar mientras la cuenta
  está desactivada y vuelve a contar al reactivarla.

  Antecedentes:
    Dado la organización "Acme"
    Y que "ana" es el owner de "Acme"
    Y que "marta" puede crear proyectos en "Acme"
    Y que "luis" pertenece a "Acme"
    Y que "marta" creó en "Acme" el proyecto "Aplicación móvil" con la clave "APP"

  Escenario: Si era el único admin, el owner también queda como admin
    Cuando "marta" desactiva su cuenta, que está en "Acme"
    Entonces "ana" es admin del proyecto "APP"
    Y el proyecto "APP" todavía guarda a "marta" como admin
    Y se emite el evento "MemberAdded" del proyecto "APP" por "marta" para "ana" como admin
    Y no se emite el evento "MemberRemoved"

  Escenario: Si el owner ya era miembro, pasa a admin
    Dado que "marta" añadió a "ana" al proyecto "APP" como solo lectura
    Cuando "marta" desactiva su cuenta, que está en "Acme"
    Entonces "ana" es admin del proyecto "APP"
    Y se emite el evento "MemberRoleChanged" del proyecto "APP" por "marta" para "ana" como admin

  Escenario: Si queda otro admin, el owner no entra
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "marta" desactiva su cuenta, que está en "Acme"
    Entonces "ana" no es miembro del proyecto "APP"

  Escenario: Si el otro admin también desactivó su cuenta, el owner entra
    Dado que "marta" añadió a "luis" al proyecto "APP" como admin
    Cuando "luis" desactiva su cuenta, que está en "Acme"
    Y "marta" desactiva su cuenta, que está en "Acme"
    Entonces "ana" es admin del proyecto "APP"

  Escenario: Si quien se desactiva no era admin, el owner no entra
    Dado que "marta" añadió a "luis" al proyecto "APP" como miembro
    Cuando "luis" desactiva su cuenta, que está en "Acme"
    Entonces "ana" no es miembro del proyecto "APP"
    Y "marta" es admin del proyecto "APP"

  Escenario: Al volver recupera su papel, y el owner sigue como admin
    Cuando "marta" desactiva su cuenta, que está en "Acme"
    Y "marta" reactiva su cuenta, que está en "Acme"
    Entonces "marta" es admin del proyecto "APP"
    Y "ana" es admin del proyecto "APP"

  Escenario: Si el aviso llega dos veces, solo cuenta una
    Cuando "marta" desactiva su cuenta, que está en "Acme"
    Y llega otra vez el aviso de la cuenta de "marta" en "Acme"
    Entonces "ana" es admin del proyecto "APP"
    Y se emite un solo evento "MemberAdded"

  Escenario: Si vuelve antes de que llegue el aviso, no cambia nada
    Cuando "marta" desactiva y reactiva su cuenta, que está en "Acme", antes de que llegue el aviso
    Y llega otra vez el aviso de la cuenta de "marta" en "Acme"
    Entonces "ana" no es miembro del proyecto "APP"
    Y "marta" es admin del proyecto "APP"
