# language: es
@E1-5
Característica: Ver quién tiene cuenta en el servidor
  Como usuario
  quiero ver quién tiene cuenta en el servidor.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "marta@ejemplo.com"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "luis@ejemplo.com"

  Escenario: Un usuario ve todas las cuentas por orden alfabético, con su propio correo y sin el de los demás
    Cuando "luis" consulta quién tiene cuenta
    Entonces ve estas cuentas:
      | nombre | rol   | estado | correo           |
      | ana    | admin | activa |                  |
      | luis   | user  | activa | luis@ejemplo.com |
      | marta  | user  | activa |                  |

  Escenario: El admin del servidor ve el correo de todas las cuentas
    Cuando "ana" consulta quién tiene cuenta
    Entonces ve estas cuentas:
      | nombre | rol   | estado | correo            |
      | ana    | admin | activa | ana@ejemplo.com   |
      | luis   | user  | activa | luis@ejemplo.com  |
      | marta  | user  | activa | marta@ejemplo.com |

  Escenario: Quien no tiene una cuenta activa no puede ver las cuentas
    Cuando alguien sin cuenta consulta quién tiene cuenta
    Entonces la consulta de cuentas se rechaza
