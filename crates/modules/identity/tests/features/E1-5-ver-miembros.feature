# language: es
@E1-5
Característica: Ver quién pertenece a la organización
  Como miembro de la organización
  quiero ver quién pertenece a ella.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "marta@ejemplo.com"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "luis@ejemplo.com"

  Escenario: Un miembro ve a todos por orden alfabético, con su propio correo y sin el de los demás
    Cuando "luis" consulta quién pertenece a la organización
    Entonces ve estos miembros:
      | nombre | rol     | estado | correo           |
      | ana    | owner   | activa |                  |
      | luis   | miembro | activa | luis@ejemplo.com |
      | marta  | miembro | activa |                  |

  Escenario: El owner ve el correo de todos los miembros
    Cuando "ana" consulta quién pertenece a la organización
    Entonces ve estos miembros:
      | nombre | rol     | estado | correo            |
      | ana    | owner   | activa | ana@ejemplo.com   |
      | luis   | miembro | activa | luis@ejemplo.com  |
      | marta  | miembro | activa | marta@ejemplo.com |

  Escenario: Un admin ve el correo de todos los miembros
    Dado que "marta" es admin de la organización
    Cuando "marta" consulta quién pertenece a la organización
    Entonces ve estos miembros:
      | nombre | rol     | estado | correo            |
      | ana    | owner   | activa | ana@ejemplo.com   |
      | luis   | miembro | activa | luis@ejemplo.com  |
      | marta  | admin   | activa | marta@ejemplo.com |

  Escenario: Las cuentas desactivadas aparecen con su estado
    Dado que la cuenta "luis" está desactivada
    Cuando "ana" consulta quién pertenece a la organización
    Entonces ve estos miembros:
      | nombre | rol     | estado      | correo            |
      | ana    | owner   | activa      | ana@ejemplo.com   |
      | luis   | miembro | desactivada | luis@ejemplo.com  |
      | marta  | miembro | activa      | marta@ejemplo.com |

  Escenario: Solo aparecen los miembros de la organización
    Dado que "pedro" solo pertenece a otra organización
    Cuando "ana" consulta quién pertenece a la organización
    Entonces ve estos miembros:
      | nombre | rol     | estado | correo            |
      | ana    | owner   | activa | ana@ejemplo.com   |
      | luis   | miembro | activa | luis@ejemplo.com  |
      | marta  | miembro | activa | marta@ejemplo.com |

  Escenario: Una cuenta desactivada no puede ver los miembros
    Dado que la cuenta "luis" está desactivada
    Cuando "luis" consulta quién pertenece a la organización
    Entonces la consulta de miembros se rechaza

  Escenario: Quien no pertenece a la organización no puede ver sus miembros
    Dado que "pedro" solo pertenece a otra organización
    Cuando "pedro" consulta quién pertenece a la organización
    Entonces la consulta de miembros se rechaza

  Escenario: Quien no tiene cuenta no puede ver los miembros
    Cuando alguien sin cuenta consulta quién pertenece a la organización
    Entonces la consulta de miembros se rechaza
