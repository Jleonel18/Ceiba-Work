# language: es
@E1-7
Característica: Expulsar y readmitir a un miembro
  Como owner o admin de la organización
  quiero expulsar a un miembro y poder readmitirlo,
  sin borrar su historial.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "marta@ejemplo.com"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "luis@ejemplo.com"

  Escenario: El owner expulsa a un miembro
    Cuando "ana" expulsa a "luis"
    Entonces se emite el evento "MemberExpelled" para la cuenta "luis"
    Y "luis" está expulsado de la organización

  Escenario: Un admin expulsa a un miembro
    Dado que "marta" es admin de la organización
    Cuando "marta" expulsa a "luis"
    Entonces "luis" está expulsado de la organización

  Escenario: Un admin expulsa a otro admin
    Dado que "marta" es admin de la organización
    Y que "luis" es admin de la organización
    Cuando "marta" expulsa a "luis"
    Entonces "luis" está expulsado de la organización

  Escenario: Un miembro no puede expulsar
    Cuando "luis" intenta expulsar a "marta"
    Entonces la expulsión se rechaza porque no tiene permiso
    Y "marta" no está expulsada de la organización
    Y no se emite el evento "MemberExpelled"

  Escenario: Nadie expulsa al owner
    Dado que "marta" es admin de la organización
    Cuando "marta" intenta expulsar a "ana"
    Entonces la expulsión se rechaza porque es el owner
    Y no se emite el evento "MemberExpelled"

  Escenario: Nadie se expulsa a sí mismo
    Dado que "marta" es admin de la organización
    Cuando "marta" intenta expulsar a "marta"
    Entonces la expulsión se rechaza porque es su propia cuenta

  Escenario: No se expulsa a quien no pertenece a la organización, sin revelar que existe
    Dado que "pedro" solo pertenece a otra organización
    Cuando "ana" intenta expulsar a "pedro"
    Entonces la expulsión se rechaza porque la cuenta no existe

  Escenario: No se expulsa dos veces a la misma persona
    Dado que "ana" expulsó a "luis"
    Cuando "ana" intenta expulsar a "luis"
    Entonces la expulsión se rechaza porque ya está expulsado
    Y se emite un solo evento "MemberExpelled" para la cuenta "luis"

  Escenario: Quien es expulsado ya no puede hacer nada en la organización
    Dado que "marta" es admin de la organización
    Y que "ana" expulsó a "marta"
    Cuando "marta" consulta quién pertenece a la organización
    Entonces la consulta de miembros se rechaza
    Y "marta" no puede consultar el código del equipo
    Y "marta" no puede expulsar a "luis"

  Escenario: El owner y los admins ven a los expulsados; los demás miembros no
    Dado que "ana" expulsó a "luis"
    Cuando "ana" consulta quién pertenece a la organización
    Entonces ve estos miembros:
      | nombre | rol     | estado    | correo            |
      | ana    | owner   | activa    | ana@ejemplo.com   |
      | luis   | miembro | expulsada | luis@ejemplo.com  |
      | marta  | miembro | activa    | marta@ejemplo.com |
    Cuando "marta" consulta quién pertenece a la organización
    Entonces ve estos miembros:
      | nombre | rol     | estado | correo            |
      | ana    | owner   | activa |                   |
      | marta  | miembro | activa | marta@ejemplo.com |

  Escenario: La expulsión conserva la cuenta y su historial
    Dado que "ana" expulsó a "luis"
    Entonces "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"
    Y se emite el evento "MemberJoinedOrganization" para la cuenta "luis"

  Escenario: Quien fue expulsado no vuelve a entrar registrándose otra vez con el código
    Dado que "ana" expulsó a "luis"
    Cuando una persona se registra con el código del equipo "K7QM-2XRD-9TFA", el nombre de usuario "luis", el correo "luis@ejemplo.com" y la contraseña "Clave-de-Prueba"
    Entonces el registro se rechaza porque el nombre de usuario ya está en uso
    Y "luis" está expulsado de la organización

  Escenario: No se genera un código de restablecimiento para quien fue expulsado
    Dado que "ana" expulsó a "luis"
    Cuando "ana" intenta generar un código para restablecer la contraseña de "luis"
    Entonces la generación del código se rechaza porque la cuenta no existe

  Escenario: El owner readmite a quien expulsó
    Dado que "ana" expulsó a "luis"
    Cuando "ana" readmite a "luis"
    Entonces se emite el evento "MemberReadmitted" para la cuenta "luis"
    Y "luis" no está expulsado de la organización
    Y "luis" es miembro de la organización

  Escenario: Un admin readmite a un miembro expulsado
    Dado que "marta" es admin de la organización
    Y que "ana" expulsó a "luis"
    Cuando "marta" readmite a "luis"
    Entonces "luis" no está expulsado de la organización

  Escenario: Quien era admin vuelve como miembro
    Dado que "marta" es admin de la organización
    Y que "ana" expulsó a "marta"
    Cuando "ana" readmite a "marta"
    Entonces "marta" es miembro de la organización

  Escenario: Al readmitirlo vuelve a poder ver los miembros
    Dado que "ana" expulsó a "luis"
    Y que "ana" readmitió a "luis"
    Cuando "luis" consulta quién pertenece a la organización
    Entonces ve estos miembros:
      | nombre | rol     | estado | correo           |
      | ana    | owner   | activa |                  |
      | luis   | miembro | activa | luis@ejemplo.com |
      | marta  | miembro | activa |                  |

  Escenario: Solo se readmite a quien está expulsado
    Cuando "ana" intenta readmitir a "luis"
    Entonces la readmisión se rechaza porque no está expulsado
    Y no se emite el evento "MemberReadmitted"

  Escenario: Nadie se readmite a sí mismo
    Dado que "marta" es admin de la organización
    Cuando "marta" intenta readmitir a "marta"
    Entonces la readmisión se rechaza porque es su propia cuenta
    Y no se emite el evento "MemberReadmitted"

  Escenario: Un miembro no puede readmitir
    Dado que "ana" expulsó a "luis"
    Cuando "marta" intenta readmitir a "luis"
    Entonces la readmisión se rechaza porque no tiene permiso
    Y "luis" está expulsado de la organización

  Escenario: No se readmite a quien no pertenece a la organización
    Dado que "pedro" solo pertenece a otra organización
    Cuando "ana" intenta readmitir a "pedro"
    Entonces la readmisión se rechaza porque la cuenta no existe

  # Mientras tanto: el permiso de quien actúa se vuelve a comprobar al guardar,
  # en la misma operación atómica.

  Escenario: A quien expulsan mientras expulsa a alguien no se le guarda la expulsión
    Dado que "marta" es admin de la organización
    Cuando "ana" expulsa a "marta" justo después de que "marta" empiece a expulsar a "luis"
    Entonces la expulsión se rechaza porque algo cambió mientras tanto
    Y "marta" está expulsada de la organización
    Y "luis" no está expulsado de la organización
    Y no se emite el evento "MemberExpelled" para la cuenta "luis"

  Escenario: A quien le desactivan la cuenta mientras expulsa a alguien no se le guarda la expulsión
    Dado que "marta" es admin de la organización
    Cuando la cuenta "marta" se desactiva justo después de que "marta" empiece a expulsar a "luis"
    Entonces la expulsión se rechaza porque algo cambió mientras tanto
    Y "luis" no está expulsado de la organización
    Y no se emite el evento "MemberExpelled"

  Escenario: A quien expulsan mientras readmite a alguien no se le guarda la readmisión
    Dado que "marta" es admin de la organización
    Y que "ana" expulsó a "luis"
    Cuando "ana" expulsa a "marta" justo después de que "marta" empiece a readmitir a "luis"
    Entonces la readmisión se rechaza porque algo cambió mientras tanto
    Y "marta" está expulsada de la organización
    Y "luis" está expulsado de la organización
    Y no se emite el evento "MemberReadmitted"

  Escenario: Dos admins se expulsan a la vez el uno al otro y solo una expulsión se guarda
    Dado que "marta" es admin de la organización
    Y que "luis" es admin de la organización
    Cuando "marta" y "luis" se expulsan a la vez el uno al otro
    Entonces solo una de las dos expulsiones se acepta
    Y la otra expulsión se rechaza porque algo cambió mientras tanto
    Y solo uno de "marta" y "luis" está expulsado de la organización
    Y se emite un solo evento "MemberExpelled"
