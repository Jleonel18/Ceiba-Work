# language: es
@E1-11
Característica: Entrar desde un dispositivo conocido aunque alguien bloquee la cuenta
  Como usuario
  quiero seguir entrando desde los dispositivos donde ya entré
  aunque alguien falle a propósito con mi nombre para hacerme esperar.

  Al entrar bien, el dispositivo recibe una marca de dispositivo conocido.
  Los intentos que llegan con esa marca tienen su propia cuenta de fallos,
  con las mismas reglas, así que los intentos anónimos no los hacen esperar.
  La marca no sirve para entrar: siempre hace falta la contraseña.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que el reloj marca "2026-11-16T15:00:00Z"
    Y que "ana" ya creó la primera cuenta
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA"

  Escenario: Entrar bien da al dispositivo una marca de dispositivo conocido
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el "portátil" queda como dispositivo conocido de "ana"
    Y se emite el evento "KnownDeviceAdded" para la cuenta "ana"
    Y la marca del "portátil" no se guarda en texto plano

  Escenario: Entrar con la contraseña equivocada no da ninguna marca
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Otra"
    Entonces el "portátil" no es un dispositivo conocido de "ana"

  Escenario: El owner entra desde su dispositivo conocido aunque alguien bloquee su nombre
    Dado que "ana" inició sesión desde "portátil"
    Y que alguien falló 5 veces seguidas al iniciar sesión como "ana" desde un dispositivo desconocido
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces recibe una sesión que vence el "2026-12-16T15:00:00Z"

  Escenario: Entrar desde un dispositivo conocido no quita la espera de los desconocidos
    Dado que "ana" inició sesión desde "portátil"
    Y que alguien falló 5 veces seguidas al iniciar sesión como "ana" desde un dispositivo desconocido
    Y que "ana" inició sesión desde "portátil"
    Cuando "ana" inicia sesión desde "teléfono" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos hasta el "2026-11-16T15:01:00Z"

  Escenario: Desde un dispositivo desconocido la espera sigue
    Dado que "ana" inició sesión desde "portátil"
    Y que alguien falló 5 veces seguidas al iniciar sesión como "ana" desde un dispositivo desconocido
    Cuando "ana" inicia sesión desde "teléfono" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos hasta el "2026-11-16T15:01:00Z"

  Escenario: Un dispositivo conocido tiene su propio límite de intentos
    Dado que "ana" inició sesión desde "portátil"
    Cuando "ana" falla 5 veces seguidas al iniciar sesión desde "portátil"
    Y "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos hasta el "2026-11-16T15:01:00Z"
    Cuando "ana" inicia sesión desde "teléfono" con la contraseña "Clave-de-Prueba"
    Entonces recibe una sesión que vence el "2026-12-16T15:00:00Z"

  Escenario: La marca de un dispositivo solo vale para su cuenta
    Dado que "ana" inició sesión desde "portátil"
    Y que alguien falló 5 veces seguidas al iniciar sesión como "luis" desde un dispositivo desconocido
    Cuando "luis" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos hasta el "2026-11-16T15:01:00Z"

  Escenario: Una marca inventada cuenta como dispositivo desconocido
    Dado que alguien falló 5 veces seguidas al iniciar sesión como "ana" desde un dispositivo desconocido
    Cuando "ana" inicia sesión con la marca de dispositivo "marca-inventada" y la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos hasta el "2026-11-16T15:01:00Z"

  Escenario: La marca no sirve para entrar sin la contraseña
    Dado que "ana" inició sesión desde "portátil"
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Otra"
    Entonces el inicio de sesión se rechaza porque el usuario o la contraseña no son correctos

  Escenario: Volver a entrar desde un dispositivo conocido no crea otra marca
    Dado que "ana" inició sesión desde "portátil"
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces "ana" tiene 1 dispositivo conocido

  Escenario: Un dispositivo que no se usa en un año deja de ser conocido
    Dado que "ana" inició sesión desde "portátil"
    Y que pasan 366 días
    Y que alguien falló 5 veces seguidas al iniciar sesión como "ana" desde un dispositivo desconocido
    Cuando "ana" inicia sesión desde "portátil" con la contraseña "Clave-de-Prueba"
    Entonces el inicio de sesión se rechaza porque hay demasiados intentos

  Escenario: Cada cuenta guarda como mucho 20 dispositivos conocidos; entra el nuevo y sale el más antiguo
    Dado que "ana" inició sesión desde 20 dispositivos distintos, uno cada día
    Cuando "ana" inicia sesión desde "dispositivo-21" con la contraseña "Clave-de-Prueba"
    Entonces "ana" tiene 20 dispositivos conocidos
    Y el "dispositivo-1" ya no es un dispositivo conocido de "ana"

  Escenario: Cambiar la contraseña olvida los dispositivos conocidos, menos el desde el que se cambia
    Dado que "ana" inició sesión desde "portátil"
    Y que "ana" inició sesión desde "teléfono"
    Cuando "ana" cambia su contraseña desde "portátil" de "Clave-de-Prueba" a "Otra-Clave-Nueva"
    Entonces el "portátil" queda como dispositivo conocido de "ana"
    Y el "teléfono" no es un dispositivo conocido de "ana"

  Escenario: Elegir una contraseña nueva con un código olvida todos los dispositivos conocidos
    Dado que "luis" inició sesión desde "teléfono"
    Y que "ana" generó un código para restablecer la contraseña de "luis"
    Y que "luis" usó el código para elegir la contraseña "Otra-Clave-Nueva"
    Entonces "luis" tiene 0 dispositivos conocidos

  Escenario: Veinte intentos fallidos a la vez desde un dispositivo conocido se cuentan uno por uno
    Dado que "ana" inició sesión desde "portátil"
    Cuando "ana" falla 20 veces a la vez al iniciar sesión desde "portátil"
    Entonces 5 de esos intentos se rechazan porque el usuario o la contraseña no son correctos
    Y 15 de esos intentos se rechazan porque hay demasiados intentos
