# language: es
@E18-9
Característica: Salir de una organización por mi cuenta
  Como miembro de la organización
  quiero salir de ella por mi cuenta, conservando mi cuenta y el historial
  de lo que hice;
  si soy su owner, antes tengo que transferir la propiedad.

  Salir no es una expulsión: quien sale puede volver cuando quiera con el
  código del equipo, siempre como miembro. Si el owner o un admin no lo
  quieren de vuelta, le impiden volver, y desde entonces es un expulsado más
  (E1-7).

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Y que "marta" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "marta@ejemplo.com"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "luis@ejemplo.com"
    Y que "marta" es admin de la organización

  Regla: Sale cualquiera menos el owner

    Esquema del escenario: Un miembro o un admin sale
      Cuando "<persona>" sale de la organización
      Entonces "<persona>" ya no está en la organización
      Y "<persona>" no está expulsado de la organización
      Y se emite un solo evento "MemberLeft" para la cuenta "<persona>"
      Y "<persona>" no puede trabajar en los proyectos de la organización
      Y "<persona>" no puede consultar el código del equipo

      Ejemplos:
        | persona |
        | luis    |
        | marta   |

    Escenario: El owner no sale sin transferir la propiedad
      Cuando "ana" intenta salir de la organización
      Entonces la salida se rechaza porque es el owner
      Y el owner de la organización es "ana"
      Y no se emite el evento "MemberLeft"

    Escenario: Quien transfirió la propiedad ya puede salir
      Dado que "ana" ofreció la propiedad a "marta"
      Y que "marta" aceptó la propiedad que le ofrecieron
      Cuando "ana" sale de la organización
      Entonces "ana" ya no está en la organización
      Y el owner de la organización es "marta"

    Escenario: Nadie sale dos veces
      Dado que "luis" salió de la organización
      Cuando "luis" intenta salir de la organización
      Entonces la salida se rechaza porque no tiene permiso
      Y se emite un solo evento "MemberLeft" para la cuenta "luis"

    Escenario: Un expulsado no sale de donde ya no está
      Dado que "ana" expulsó a "luis"
      Cuando "luis" intenta salir de la organización
      Entonces la salida se rechaza porque no tiene permiso
      Y "luis" está expulsado de la organización

    Escenario: Una cuenta desactivada no sale
      Dado que la cuenta "luis" está desactivada
      Cuando "luis" intenta salir de la organización
      Entonces la salida se rechaza porque no tiene permiso

  Regla: Quien sale conserva su cuenta y sus demás organizaciones

    Escenario: La organización de la que salió deja de estar entre las suyas
      Dado que "luis" también es miembro de otra organización
      Cuando "luis" sale de la organización
      Y "luis" consulta sus organizaciones
      Entonces ve estas organizaciones:
        | nombre | rol     | estado |
        | Otra   | miembro | activa |
      Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"

    Escenario: Quien sale de la única que tenía se queda sin ninguna
      Cuando "luis" sale de la organización
      Y "luis" consulta sus organizaciones
      Entonces ve estas organizaciones:
        | nombre | rol | estado |
      Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"

  Regla: Se vuelve con el código del equipo, siempre como miembro

    Escenario: Quien salió vuelve con el código
      Dado que "luis" salió de la organización
      Cuando "luis" vuelve con el código "K7QM-2XRD-9TFA"
      Entonces "luis" vuelve a estar en la organización
      Y "luis" es miembro de la organización
      Y se emiten 2 eventos "MemberJoinedOrganization" para la cuenta "luis"

    Escenario: Quien era admin vuelve como miembro
      Dado que "marta" salió de la organización
      Cuando "marta" vuelve con el código "K7QM-2XRD-9TFA"
      Entonces "marta" es miembro de la organización
      Y "marta" no puede consultar el código del equipo

    Escenario: Al volver empieza un periodo nuevo, así que lo que tenía antes no cuenta
      Dado que "luis" salió de la organización
      Cuando "luis" vuelve con el código "K7QM-2XRD-9TFA"
      Entonces "luis" puede trabajar en la organización, con la revisión 3 y admitido desde la revisión 3

    Escenario: Con el código anterior no se vuelve
      Dado que "luis" salió de la organización
      Y que el próximo código del equipo generado es "AAAA-BBBB-CCCC"
      Y que "ana" regeneró el código del equipo
      Cuando "luis" intenta volver con el código "K7QM-2XRD-9TFA"
      Entonces no se une porque el código del equipo no es correcto
      Y "luis" ya no está en la organización

    Escenario: Dos veces a la vez se vuelve una sola
      Dado que "luis" salió de la organización
      Cuando "luis" se une dos veces a la vez con el código "K7QM-2XRD-9TFA"
      Entonces solo una de las dos veces se une
      Y la otra se rechaza porque ya es miembro

    Escenario: Se puede salir, volver y salir otra vez
      Dado que "luis" salió de la organización
      Y que "luis" volvió con el código "K7QM-2XRD-9TFA"
      Cuando "luis" sale de la organización
      Entonces "luis" ya no está en la organización
      Y se emiten 2 eventos "MemberLeft" para la cuenta "luis"

  Regla: El owner y los admins ven quién salió, sin su correo, y nadie más

    Esquema del escenario: El owner y un admin los ven aparte
      Dado que "luis" salió de la organización
      Cuando "<quien>" consulta quién pertenece a la organización
      Entonces ve estos miembros:
        | usuario | rol     | estado | correo            |
        | ana     | owner   | activa | ana@ejemplo.com   |
        | luis    | miembro | salió  |                   |
        | marta   | admin   | activa | marta@ejemplo.com |

      Ejemplos:
        | quien |
        | ana   |
        | marta |

    Escenario: Un miembro no los ve
      Dado que "marta" salió de la organización
      Cuando "luis" consulta quién pertenece a la organización
      Entonces ve estos miembros:
        | usuario | rol     | estado | correo           |
        | ana     | owner   | activa |                  |
        | luis    | miembro | activa | luis@ejemplo.com |

    Escenario: Quien salió no consulta quién pertenece
      Dado que "luis" salió de la organización
      Cuando "luis" consulta quién pertenece a la organización
      Entonces la consulta de miembros se rechaza

  Regla: A quien salió se le puede impedir volver

    Escenario: Impedirle volver lo deja expulsado
      Dado que "luis" salió de la organización
      Cuando "marta" expulsa a "luis"
      Entonces "luis" está expulsado de la organización
      Y se emite un solo evento "MemberExpelled" para la cuenta "luis"

    Escenario: A quien se le impidió volver no le sirve el código
      Dado que "luis" salió de la organización
      Y que "ana" expulsó a "luis"
      Cuando "luis" intenta volver con el código "K7QM-2XRD-9TFA"
      Entonces no se une porque lo expulsaron de esa organización

    Escenario: A quien se le impidió volver se le puede readmitir
      Dado que "luis" salió de la organización
      Y que "ana" expulsó a "luis"
      Cuando "ana" readmite a "luis"
      Entonces "luis" vuelve a estar en la organización
      Y "luis" es miembro de la organización

    Escenario: Un miembro no se lo impide a nadie
      Dado que "marta" salió de la organización
      Cuando "luis" intenta expulsar a "marta"
      Entonces la expulsión se rechaza porque no tiene permiso
      Y "marta" no está expulsada de la organización

    Escenario: A quien salió no se le readmite: vuelve con el código
      Dado que "luis" salió de la organización
      Cuando "ana" intenta readmitir a "luis"
      Entonces la readmisión se rechaza porque no está expulsado

  Regla: Para lo demás, quien salió ya no es nadie en la organización

    Escenario: No se le nombra admin
      Dado que "luis" salió de la organización
      Cuando "ana" intenta nombrar admin a "luis"
      Entonces el cambio de rol se rechaza porque la cuenta no existe

    Escenario: No se le ofrece la propiedad
      Dado que "luis" salió de la organización
      Cuando "ana" intenta ofrecer la propiedad a "luis"
      Entonces la transferencia se rechaza porque la cuenta no existe

    Escenario: No se le genera un código para restablecer la contraseña
      Dado que "luis" salió de la organización
      Cuando "ana" intenta generar un código para restablecer la contraseña de "luis"
      Entonces la generación del código se rechaza porque la cuenta no existe

    Escenario: La propiedad que le ofrecieron deja de valer
      Dado que "ana" ofreció la propiedad a "marta"
      Y que "marta" salió de la organización
      Entonces "ana" no ve ninguna transferencia
      Y "marta" no puede consultar la transferencia
      Y el owner de la organización es "ana"

    Escenario: Tampoco vale si vuelve
      Dado que "ana" ofreció la propiedad a "luis"
      Y que "luis" salió de la organización
      Y que "luis" volvió con el código "K7QM-2XRD-9TFA"
      Cuando "luis" intenta aceptar la propiedad
      Entonces la transferencia se rechaza porque no hay ninguna pendiente

  Regla: Quien ya no está no restablece contraseñas con un código de antes

    Escenario: El código que tenía pendiente deja de servir
      Dado que "ana" generó un código para restablecer la contraseña de "luis"
      Y que "luis" salió de la organización
      Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
      Entonces el código se rechaza porque no sirve
      Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"

    Escenario: Ni aunque salga justo después de que se compruebe
      Dado que "ana" generó un código para restablecer la contraseña de "luis"
      Cuando "luis" sale justo después de que se compruebe su código para elegir la contraseña "Clave-Nueva-1"
      Entonces el código se rechaza porque no sirve
      Y "luis" puede iniciar sesión con la contraseña "Clave-de-Prueba"

    Escenario: El código que generó un admin antes de salir deja de servir
      Dado que "marta" generó un código para restablecer la contraseña de "luis"
      Y que "marta" salió de la organización
      Cuando "luis" intenta usar el código para elegir la contraseña "Clave-Nueva-1"
      Entonces el código se rechaza porque no sirve

  Regla: De dos cosas a la vez solo se guarda una

    Escenario: Lo expulsan mientras sale
      Cuando "ana" expulsa a "luis" mientras sale de la organización
      Entonces la salida se rechaza porque algo cambió mientras tanto
      Y "luis" está expulsado de la organización
      Y no se emite el evento "MemberLeft"

    Escenario: Sale mientras lo expulsan
      Cuando "luis" sale de la organización mientras "ana" lo expulsa
      Entonces la expulsión se rechaza porque algo cambió mientras tanto
      Y "luis" no está expulsado de la organización
      Y no se emite el evento "MemberExpelled"

    Escenario: Acepta la propiedad mientras sale
      Dado que "ana" ofreció la propiedad a "marta"
      Cuando "marta" acepta la propiedad mientras sale de la organización
      Entonces la salida se rechaza porque algo cambió mientras tanto
      Y el owner de la organización es "marta"

    Escenario: Sale dos veces a la vez
      Cuando "luis" sale de la organización dos veces a la vez
      Entonces solo una de las dos salidas se acepta
      Y se emite un solo evento "MemberLeft" para la cuenta "luis"

    Escenario: Le impiden volver mientras vuelve
      Dado que "luis" salió de la organización
      Cuando "ana" le impide volver a "luis" mientras usa el código "K7QM-2XRD-9TFA"
      Entonces no se une porque lo expulsaron de esa organización
      Y "luis" está expulsado de la organización
