# language: es
@E3-1
Característica: Lo que el módulo de proyectos pregunta a la organización
  Como admin del proyecto
  quiero añadir y quitar miembros del proyecto,
  y el módulo de proyectos guarda su propia copia de quién puede trabajar
  en cada organización, que actualiza preguntando aquí cada vez que la
  organización cambia (D25). La revisión de la membresía ordena las
  respuestas: una respuesta con una revisión menor es más vieja. La
  revisión de admisión dice desde cuándo dura el periodo actual en la
  organización: al entrar, y otra vez al ser readmitido; un acceso a un
  proyecto concedido antes de ella ya no vale. Si un
  proyecto se queda sin admin porque expulsaron al único que tenía, también
  pregunta quién es el owner para dejarlo como admin.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"

  Escenario: Quien fundó la organización es su owner
    Entonces el owner de la organización es "ana"

  Escenario: Un admin no es el owner
    Dado que "marta" es admin de la organización
    Entonces el owner de la organización es "ana"

  Escenario: Una organización que no existe no tiene owner
    Entonces una organización que no existe no tiene owner

  Escenario: Un miembro activo puede trabajar en la organización
    Entonces "luis" puede trabajar en la organización, con la revisión 1 y admitido desde la revisión 1

  Escenario: Al expulsarlo ya no puede, y su revisión sube
    Dado que "ana" expulsó a "luis"
    Entonces "luis" no puede trabajar en la organización, con la revisión 2 y admitido desde la revisión 1

  Escenario: Al readmitirlo vuelve a poder, admitido desde la revisión nueva
    Dado que "ana" expulsó a "luis"
    Y que "ana" readmitió a "luis"
    Entonces "luis" puede trabajar en la organización, con la revisión 3 y admitido desde la revisión 3

  Escenario: Cambiar de papel no cambia la admisión
    Dado que "luis" es admin de la organización
    Entonces "luis" puede trabajar en la organización, con la revisión 2 y admitido desde la revisión 1

  Escenario: Al desactivar su cuenta ya no puede, y su revisión sube
    Dado que la cuenta "luis" está desactivada
    Entonces "luis" no puede trabajar en la organización, con la revisión 2 y admitido desde la revisión 1

  Escenario: Quien no pertenece a la organización no tiene situación en ella
    Dado que "pedro" solo pertenece a otra organización
    Entonces "pedro" no tiene situación en la organización
