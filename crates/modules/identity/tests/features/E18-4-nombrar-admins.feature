# language: es
@E18-4
Característica: Nombrar y quitar admins de la organización
  Como owner o admin de la organización
  quiero nombrar y quitar admins
  para repartir la gestión de la organización sin depender de una sola
  persona (D101).

  El rol del owner no se toca: solo cambia al transferir la propiedad
  (E18-5).

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "marta@ejemplo.com"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "luis@ejemplo.com"

  Escenario: El owner nombra admin a un miembro
    Cuando "ana" nombra admin a "luis"
    Entonces "luis" es admin de la organización
    Y se emite el evento "OrganizationRoleChanged" para la cuenta "luis"
    Y el cambio de rol de "luis" a admin lo hizo "ana"

  Escenario: Un admin nombra admin a un miembro
    Dado que "marta" es admin de la organización
    Cuando "marta" nombra admin a "luis"
    Entonces "luis" es admin de la organización
    Y el cambio de rol de "luis" a admin lo hizo "marta"

  Escenario: Un admin quita a otro admin
    Dado que "marta" es admin de la organización
    Y que "luis" es admin de la organización
    Cuando "marta" quita como admin a "luis"
    Entonces "luis" es miembro de la organización
    Y el cambio de rol de "luis" a miembro lo hizo "marta"

  Escenario: Un admin puede quitar a quien lo nombró
    Dado que "ana" nombró admin a "marta"
    Y que "marta" nombró admin a "luis"
    Cuando "luis" quita como admin a "marta"
    Entonces "marta" es miembro de la organización

  Escenario: El cambio no toca el periodo en la organización
    Cuando "ana" nombra admin a "luis"
    Entonces "luis" puede trabajar en la organización, con la revisión 2 y admitido desde la revisión 1

  Escenario: El efecto es inmediato
    Cuando "ana" nombra admin a "luis"
    Entonces "luis" puede consultar el código del equipo
    Cuando "ana" quita como admin a "luis"
    Entonces "luis" no puede consultar el código del equipo
    Y "luis" no puede expulsar a "marta"

  Escenario: Un miembro no puede nombrar admins
    Cuando "luis" intenta nombrar admin a "marta"
    Entonces el cambio de rol se rechaza porque no tiene permiso
    Y "marta" es miembro de la organización
    Y no se emite el evento "OrganizationRoleChanged"

  Escenario: Un miembro no puede quitar admins
    Dado que "marta" es admin de la organización
    Cuando "luis" intenta quitar como admin a "marta"
    Entonces el cambio de rol se rechaza porque no tiene permiso
    Y "marta" es admin de la organización

  Escenario: Quien no pertenece a la organización no puede cambiar roles
    Dado que "pedro" solo pertenece a otra organización
    Cuando "pedro" intenta nombrar admin a "luis"
    Entonces el cambio de rol se rechaza porque no tiene permiso

  Escenario: Un admin expulsado no puede cambiar roles
    Dado que "marta" es admin de la organización
    Y que "ana" expulsó a "marta"
    Cuando "marta" intenta nombrar admin a "luis"
    Entonces el cambio de rol se rechaza porque no tiene permiso

  Escenario: Nadie cambia el rol del owner
    Dado que "marta" es admin de la organización
    Cuando "marta" intenta quitar como admin a "ana"
    Entonces el cambio de rol se rechaza porque es el owner
    Cuando "marta" intenta nombrar admin a "ana"
    Entonces el cambio de rol se rechaza porque es el owner
    Y no se emite el evento "OrganizationRoleChanged"

  Escenario: El owner tampoco cambia su propio rol
    Cuando "ana" intenta quitar como admin a "ana"
    Entonces el cambio de rol se rechaza porque es el owner

  Escenario: Nadie llega a owner cambiando roles
    Dado que "marta" es admin de la organización
    Cuando "ana" intenta hacer owner a "luis"
    Entonces el cambio de rol se rechaza porque el owner solo cambia al transferir la propiedad
    Cuando "marta" intenta hacer owner a "marta"
    Entonces el cambio de rol se rechaza porque el owner solo cambia al transferir la propiedad
    Y la organización tiene exactamente un owner
    Y no se emite el evento "OrganizationRoleChanged"

  Escenario: No se da el rol que la persona ya tiene
    Dado que "marta" es admin de la organización
    Cuando "ana" intenta nombrar admin a "marta"
    Entonces el cambio de rol se rechaza porque ya tiene ese rol
    Cuando "ana" intenta quitar como admin a "luis"
    Entonces el cambio de rol se rechaza porque ya tiene ese rol
    Y no se emite el evento "OrganizationRoleChanged"

  Escenario: No se cambia el rol de quien está expulsado
    Dado que "ana" expulsó a "luis"
    Cuando "ana" intenta nombrar admin a "luis"
    Entonces el cambio de rol se rechaza porque está expulsado
    Y no se emite el evento "OrganizationRoleChanged"

  Escenario: Una cuenta que no existe o de otra organización recibe la misma respuesta
    Dado que "pedro" solo pertenece a otra organización
    Cuando "ana" intenta nombrar admin a "nadie"
    Entonces el cambio de rol se rechaza porque la cuenta no existe
    Cuando "ana" intenta nombrar admin a "pedro"
    Entonces el cambio de rol se rechaza porque la cuenta no existe

  Escenario: No se nombra admin a quien tiene la cuenta desactivada
    Dado que la cuenta "luis" está desactivada
    Cuando "ana" intenta nombrar admin a "luis"
    Entonces el cambio de rol se rechaza porque la cuenta está desactivada
    Y no se emite el evento "OrganizationRoleChanged"

  Escenario: A un admin con la cuenta desactivada sí se le puede quitar el rol
    Dado que "marta" es admin de la organización
    Y que la cuenta "marta" está desactivada
    Cuando "ana" quita como admin a "marta"
    Entonces "marta" es miembro de la organización

  Escenario: Un admin se quita a sí mismo
    Dado que "marta" es admin de la organización
    Cuando "marta" quita como admin a "marta"
    Entonces "marta" es miembro de la organización
    Y "marta" no puede consultar el código del equipo
    Y el cambio de rol de "marta" a miembro lo hizo "marta"

  Escenario: Con el owner desactivado nadie se quita a sí mismo, pero sí a otros
    Dado que "marta" es admin de la organización
    Y que "luis" es admin de la organización
    Y que la cuenta "ana" está desactivada
    Cuando "marta" intenta quitar como admin a "marta"
    Entonces el cambio de rol se rechaza porque la cuenta del owner está desactivada
    Y "marta" es admin de la organización
    Cuando "marta" quita como admin a "luis"
    Entonces "luis" es miembro de la organización

  # Mientras tanto: el permiso de quien actúa y el miembro cambiado se
  # vuelven a comprobar al guardar, en la misma operación atómica.

  Escenario: Dos admins se quitan a la vez el uno al otro y solo un cambio se guarda
    Dado que "marta" es admin de la organización
    Y que "luis" es admin de la organización
    Cuando "marta" y "luis" se quitan como admin a la vez el uno al otro
    Entonces solo uno de los dos cambios de rol se acepta
    Y el otro cambio de rol se rechaza porque algo cambió mientras tanto
    Y solo uno de "marta" y "luis" es admin de la organización
    Y se emite un solo evento "OrganizationRoleChanged"

  Escenario: A quien quitan como admin mientras expulsa a alguien no se le guarda la expulsión
    Dado que "marta" es admin de la organización
    Cuando "ana" quita como admin a "marta" justo después de que "marta" empiece a expulsar a "luis"
    Entonces la expulsión se rechaza porque algo cambió mientras tanto
    Y "luis" no está expulsado de la organización
    Y no se emite el evento "MemberExpelled"

  Escenario: A quien quitan como admin mientras genera un código no se le guarda el código
    Dado que "marta" es admin de la organización
    Cuando "ana" quita como admin a "marta" justo después de que "marta" empiece a generar un código para restablecer la contraseña de "luis"
    Entonces la generación del código se rechaza porque algo cambió mientras tanto
    Y no se guarda ningún código para restablecer la contraseña de "luis"

  Escenario: A quien quitan como admin mientras regenera el código del equipo no se le guarda
    Dado que "marta" es admin de la organización
    Cuando "ana" quita como admin a "marta" justo después de que "marta" empiece a regenerar el código del equipo
    Entonces la regeneración se rechaza porque el código cambió mientras tanto
    Y el código del equipo de la organización es "K7QM-2XRD-9TFA"

  Escenario: A quien quitan como admin mientras se quita a sí mismo recibe que algo cambió
    Dado que "marta" es admin de la organización
    Cuando "ana" quita como admin a "marta" justo después de que "marta" empiece a quitar como admin a "marta"
    Entonces el cambio de rol se rechaza porque algo cambió mientras tanto
    Y se emite un solo evento "OrganizationRoleChanged"

  Escenario: Si expulsan a la persona mientras la nombran admin, gana la expulsión
    Dado que "marta" es admin de la organización
    Cuando "ana" expulsa a "luis" justo después de que "marta" lea a "luis" para nombrarlo admin
    Entonces el cambio de rol se rechaza porque algo cambió mientras tanto
    Y "luis" está expulsado de la organización
    Y no se emite el evento "OrganizationRoleChanged"
