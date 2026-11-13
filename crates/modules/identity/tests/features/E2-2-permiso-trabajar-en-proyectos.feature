# language: es
@E2-2
Característica: Quién puede trabajar en los proyectos de la organización
  Como usuario
  quiero ver mis proyectos y cambiar de uno a otro,
  y el módulo de proyectos pregunta a la organización si puedo (D24).

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"

  Escenario: El owner puede trabajar en sus proyectos
    Entonces "ana" puede trabajar en los proyectos de la organización

  Escenario: Un admin puede trabajar en sus proyectos
    Dado que "marta" es admin de la organización
    Entonces "marta" puede trabajar en los proyectos de la organización

  Escenario: Un miembro puede trabajar en sus proyectos
    Entonces "luis" puede trabajar en los proyectos de la organización

  Escenario: Un miembro expulsado ya no puede trabajar en sus proyectos
    Dado que "ana" expulsó a "luis"
    Entonces "luis" no puede trabajar en los proyectos de la organización

  Escenario: Un miembro con la cuenta desactivada no puede trabajar en sus proyectos
    Dado que la cuenta "luis" está desactivada
    Entonces "luis" no puede trabajar en los proyectos de la organización

  Escenario: Quien no pertenece a la organización no puede trabajar en sus proyectos
    Dado que "pedro" solo pertenece a otra organización
    Entonces "pedro" no puede trabajar en los proyectos de la organización
