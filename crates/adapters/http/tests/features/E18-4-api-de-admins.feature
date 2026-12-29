# language: es
@E18-4
Característica: La API para nombrar y quitar admins de la organización
  Como owner o admin desde el navegador
  quiero nombrar y quitar admins
  para repartir la gestión de la organización (D101).

  Antecedentes:
    Dado un servidor recién instalado
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya fundó la organización "Ceiba"
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"
    Y que "ana" inició sesión desde el navegador "portátil"
    Y que "marta" inició sesión desde el navegador "teléfono"

  Escenario: El owner nombra admin a un miembro y después le quita el rol
    Cuando el navegador "portátil" cambia el rol de "marta" a "admin"
    Entonces el servidor responde 204
    Cuando el navegador "teléfono" pregunta quién soy
    Entonces la respuesta trae estas organizaciones:
      | nombre | rol   | estado |
      | Ceiba  | admin | activa |
    Cuando el navegador "teléfono" consulta los miembros de la organización
    Entonces la respuesta trae estos miembros:
      | nombre | rol    | estado | correo            |
      | ana    | owner  | activa | ana@ejemplo.com   |
      | luis   | member | activa | luis@ejemplo.com  |
      | marta  | admin  | activa | marta@ejemplo.com |
    Cuando el navegador "portátil" cambia el rol de "marta" a "member"
    Entonces el servidor responde 204
    Cuando el navegador "teléfono" pregunta quién soy
    Entonces la respuesta trae estas organizaciones:
      | nombre | rol    | estado |
      | Ceiba  | member | activa |

  Escenario: Un miembro no puede cambiar roles
    Cuando el navegador "teléfono" cambia el rol de "luis" a "admin"
    Entonces el servidor responde 403 con el error "not_allowed"

  Esquema del escenario: Lo que no se puede cambiar
    Cuando el navegador "portátil" cambia el rol de "<persona>" a "<rol>"
    Entonces el servidor responde <estado> con el error "<error>"

    Ejemplos:
      | persona | rol    | estado | error                     |
      | nadie   | admin  | 404    | account_not_found         |
      | luis    | jefe   | 422    | unknown_organization_role |
      | luis    | Admin  | 422    | unknown_organization_role |
      | luis    | owner  | 422    | owner_by_transfer         |
      | ana     | member | 422    | target_is_owner           |
      | luis    | member | 409    | same_organization_role    |

  Escenario: No se cambia el rol de quien está expulsado
    Cuando el navegador "portátil" expulsa a "luis"
    Y el navegador "portátil" cambia el rol de "luis" a "admin"
    Entonces el servidor responde 409 con el error "member_expelled"

  Escenario: No se nombra admin a una cuenta desactivada
    Dado que la cuenta de "luis" está desactivada en el servidor
    Cuando el navegador "portátil" cambia el rol de "luis" a "admin"
    Entonces el servidor responde 422 con el error "account_deactivated"

  Escenario: Con el owner desactivado un admin no se quita a sí mismo
    Dado que "marta" es admin de la organización
    Y que la cuenta de "ana" está desactivada en el servidor
    Cuando el navegador "teléfono" cambia el rol de "marta" a "member"
    Entonces el servidor responde 409 con el error "owner_deactivated"

  Escenario: Dos admins se quitan a la vez y uno recibe un conflicto
    Dado que "marta" es admin de la organización
    Y que "luis" es admin de la organización
    Y que "luis" inició sesión desde el navegador "tableta"
    Cuando los navegadores "teléfono" y "tableta" se quitan como admin a la vez, "luis" y "marta"
    Entonces una de las dos respuestas es 204
    Y la otra respuesta es 409 con el error "changed_meanwhile"

  Escenario: Un cuerpo sin el rol se rechaza sin llegar al dominio
    Cuando el navegador "portátil" envía un cambio de rol de "luis" sin el rol
    Entonces el servidor responde 400 con el error "malformed_request"
