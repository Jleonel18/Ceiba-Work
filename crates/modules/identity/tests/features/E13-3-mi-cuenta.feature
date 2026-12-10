# language: es
@E13-3
Característica: Saber quién soy
  Como usuario que entra desde el navegador
  quiero que la aplicación sepa con qué cuenta entré
  para mostrarme mi nombre y mi correo.

  Antecedentes:
    Dado un servidor nuevo sin cuentas
    Y que el próximo código del equipo generado es "K7QM-2XRD-9TFA"
    Y que "ana" ya creó la primera cuenta con el correo "ana@ejemplo.com"
    Y que "luis" ya se registró con el código del equipo "K7QM-2XRD-9TFA" y el correo "luis@ejemplo.com"

  Escenario: Cada persona ve su nombre de usuario y su correo
    Cuando "luis" consulta su cuenta
    Entonces ve que su nombre de usuario es "luis" y su correo "luis@ejemplo.com"

  Escenario: La consulta no trae nada de la contraseña
    Cuando "ana" consulta su cuenta
    Entonces la respuesta no contiene la contraseña ni su hash

  Escenario: Una cuenta que no existe no tiene nada que ver
    Cuando alguien sin cuenta consulta su cuenta
    Entonces no ve ninguna cuenta
