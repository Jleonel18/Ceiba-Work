# language: es
@E3-1
Característica: Quién es el owner de la organización
  Como admin del proyecto
  quiero añadir y quitar miembros del proyecto,
  y si un proyecto se queda sin admin porque expulsaron al único que tenía,
  el módulo de proyectos pregunta a la organización quién es su owner para
  dejarlo como admin (D25).

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"

  Escenario: Quien fundó la organización es su owner
    Entonces el owner de la organización es "ana"

  Escenario: Un admin no es el owner
    Dado que "marta" es admin de la organización
    Entonces el owner de la organización es "ana"

  Escenario: Una organización que no existe no tiene owner
    Entonces una organización que no existe no tiene owner
