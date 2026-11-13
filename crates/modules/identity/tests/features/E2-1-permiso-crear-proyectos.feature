# language: es
@E2-1
Característica: Quién puede crear proyectos en la organización
  Como miembro de la organización
  quiero crear en ella proyectos,
  y el módulo de proyectos pregunta a la organización si puedo (D24).

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"

  Escenario: El owner puede crear proyectos
    Entonces "ana" puede crear proyectos en la organización

  Escenario: Un admin puede crear proyectos
    Dado que "marta" es admin de la organización
    Entonces "marta" puede crear proyectos en la organización

  Escenario: Un miembro puede crear proyectos
    Entonces "luis" puede crear proyectos en la organización

  Escenario: Un miembro expulsado no puede crear proyectos
    Dado que "ana" expulsó a "luis"
    Entonces "luis" no puede crear proyectos en la organización

  Escenario: Un miembro con la cuenta desactivada no puede crear proyectos
    Dado que la cuenta "luis" está desactivada
    Entonces "luis" no puede crear proyectos en la organización

  Escenario: Quien no pertenece a la organización no puede crear proyectos en ella
    Dado que "pedro" solo pertenece a otra organización
    Entonces "pedro" no puede crear proyectos en la organización
