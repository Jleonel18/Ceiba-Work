# language: es
@E18-8
Característica: Cambiar el nombre de la organización
  Como owner o admin de la organización
  quiero cambiar su nombre,
  para que diga lo que es ahora.

  Quien cambia el nombre dice también cuál veía. Si entretanto cambió, a un
  admin se le avisa y no se guarda nada; el del owner, que tiene más
  autoridad, queda siempre (D108).

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "marta" es admin de la organización

  Esquema del escenario: El owner y los admins cambian el nombre
    Cuando "<persona>" cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces el nombre se cambia
    Y la organización se llama "Taller Norte"
    Y se anuncia que "<persona>" cambió el nombre de "Ceiba" a "Taller Norte"

    Ejemplos:
      | persona |
      | ana     |
      | marta   |

  Escenario: Se guarda sin los espacios de alrededor
    Cuando "ana" cambia el nombre de "Ceiba" a "  Taller Norte  "
    Entonces la organización se llama "Taller Norte"

  Escenario: Lo demás de la organización sigue igual
    Cuando "ana" cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces el código del equipo de la organización es "K7QM-2XRD-9TFA"
    Y la organización tiene 3 miembros

  Escenario: Guardar el nombre que ya tiene no cambia nada
    Cuando "ana" cambia el nombre de "Ceiba" a " Ceiba "
    Entonces el nombre se cambia
    Y no se emite el evento "OrganizationRenamed"

  Escenario: Un nombre puede repetirse en el servidor
    Dado que "luis" creó la organización "Taller Norte"
    Cuando "ana" cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces la organización se llama "Taller Norte"

  Escenario: El nombre es obligatorio
    Cuando "ana" cambia el nombre de "Ceiba" a "   "
    Entonces el nombre no se cambia porque falta
    Y la organización se llama "Ceiba"

  Escenario: El nombre tiene hasta 80 caracteres
    Cuando "ana" cambia el nombre de "Ceiba" a uno de 81 caracteres
    Entonces el nombre no se cambia porque es muy largo
    Y la organización se llama "Ceiba"

  # --- Quién puede ---

  Escenario: Un miembro no puede cambiar el nombre
    Cuando "luis" cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces el nombre no se cambia porque no tiene permiso
    Y la organización se llama "Ceiba"
    Y no se emite el evento "OrganizationRenamed"

  Escenario: Un admin expulsado no puede cambiar el nombre
    Dado que "ana" expulsó a "marta"
    Cuando "marta" cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces el nombre no se cambia porque no tiene permiso

  Escenario: Un admin con la cuenta desactivada no puede cambiar el nombre
    Dado que la cuenta "marta" está desactivada
    Cuando "marta" cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces el nombre no se cambia porque no tiene permiso

  Escenario: Quien no pertenece a la organización no puede cambiar su nombre
    Dado que "pedro" solo pertenece a otra organización
    Cuando "pedro" cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces el nombre no se cambia porque no tiene permiso

  Esquema del escenario: A quien pierde la autoridad a mitad del cambio no se le guarda
    Cuando a "marta" <qué le pasa> mientras cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces el nombre no se cambia porque no tiene permiso
    Y la organización se llama "Ceiba"
    Y no se emite el evento "OrganizationRenamed"

    Ejemplos:
      | qué le pasa               |
      | la expulsan               |
      | le quitan el rol          |
      | se le desactiva la cuenta |

  # --- Dos personas a la vez ---

  Esquema del escenario: Entre el owner y un admin queda el nombre del owner
    Cuando "<primero>" y "<segundo>" cambian a la vez el nombre de "Ceiba"
    Entonces la organización se llama como la llamó "ana"

    Ejemplos:
      | primero | segundo |
      | ana     | marta   |
      | marta   | ana     |

  Escenario: Al admin que llega después del owner se le avisa
    Cuando "ana" cambia el nombre de "Ceiba" a "Taller Norte"
    Y "marta" cambia el nombre de "Ceiba" a "Taller Sur"
    Entonces el nombre no se cambia porque cambió mientras tanto
    Y la organización se llama "Taller Norte"

  Escenario: El owner que llega después del admin deja el suyo
    Cuando "marta" cambia el nombre de "Ceiba" a "Taller Sur"
    Y "ana" cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces el nombre se cambia
    Y la organización se llama "Taller Norte"

  Escenario: Entre dos admins solo se guarda uno
    Dado que "luis" es admin de la organización
    Cuando "marta" y "luis" cambian a la vez el nombre de "Ceiba"
    Entonces uno lo cambia y al otro se le dice que cambió mientras tanto
    Y se emite un solo evento "OrganizationRenamed"

  Escenario: Al admin que llega después de otro admin se le avisa
    Dado que "luis" es admin de la organización
    Cuando "luis" cambia el nombre de "Ceiba" a "Taller Norte"
    Y "marta" cambia el nombre de "Ceiba" a "Taller Sur"
    Entonces el nombre no se cambia porque cambió mientras tanto
    Y la organización se llama "Taller Norte"

  Escenario: Un admin que ya vio el nombre del owner puede cambiarlo
    Cuando "ana" cambia el nombre de "Ceiba" a "Taller Norte"
    Y "marta" cambia el nombre de "Taller Norte" a "Taller Sur"
    Entonces el nombre se cambia
    Y la organización se llama "Taller Sur"

  Escenario: Repetir un cambio cuya respuesta se perdió no da error
    Cuando "marta" cambia el nombre de "Ceiba" a "Taller Norte"
    Y "marta" cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces el nombre se cambia
    Y se emite un solo evento "OrganizationRenamed"

  Escenario: Regenerar el código del equipo a la vez no estorba
    Dado que el próximo código del equipo generado es "P3HW-8NCE-4JUB"
    Cuando "ana" regenera el código del equipo mientras "marta" cambia el nombre de "Ceiba" a "Taller Norte"
    Entonces el nombre se cambia
    Y la organización se llama "Taller Norte"
    Y el código del equipo de la organización es "P3HW-8NCE-4JUB"
