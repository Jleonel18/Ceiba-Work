# language: es
@E13-3
Característica: Saber a qué organizaciones pertenezco
  Como usuario que entra desde el navegador
  quiero saber a qué organizaciones pertenezco y con qué rol
  para que la aplicación me lleve a la mía.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"

  Escenario: El owner ve su organización con su rol
    Cuando "ana" consulta sus organizaciones
    Entonces ve estas organizaciones:
      | nombre | rol   | estado |
      | Ceiba  | owner | activa |

  Escenario: Un miembro ve su organización con su rol
    Cuando "luis" consulta sus organizaciones
    Entonces ve estas organizaciones:
      | nombre | rol     | estado |
      | Ceiba  | miembro | activa |

  Escenario: Un admin ve su organización con su rol
    Dado que "luis" es admin de la organización
    Cuando "luis" consulta sus organizaciones
    Entonces ve estas organizaciones:
      | nombre | rol   | estado |
      | Ceiba  | admin | activa |

  Escenario: Quien pertenece a varias organizaciones las ve por orden alfabético
    Dado que "luis" también es miembro de otra organización
    Cuando "luis" consulta sus organizaciones
    Entonces ve estas organizaciones:
      | nombre | rol     | estado |
      | Ceiba  | miembro | activa |
      | Otra   | miembro | activa |

  Escenario: Quien fue expulsado ve la organización como expulsado, para saber por qué no puede entrar
    Dado que "ana" expulsó a "luis"
    Cuando "luis" consulta sus organizaciones
    Entonces ve estas organizaciones:
      | nombre | rol     | estado    |
      | Ceiba  | miembro | expulsado |

  Escenario: Quien fue readmitido vuelve a verla activa
    Dado que "ana" expulsó a "luis"
    Y que "ana" readmitió a "luis"
    Cuando "luis" consulta sus organizaciones
    Entonces ve estas organizaciones:
      | nombre | rol     | estado |
      | Ceiba  | miembro | activa |

  Escenario: Nadie ve las organizaciones de otra persona
    Dado que "marta" solo pertenece a otra organización
    Cuando "marta" consulta sus organizaciones
    Entonces ve estas organizaciones:
      | nombre | rol   | estado |
      | Otra   | owner | activa |

  Escenario: La consulta no revela el código del equipo
    Cuando "luis" consulta sus organizaciones
    Entonces la respuesta no contiene el código del equipo "K7QM-2XRD-9TFA"
