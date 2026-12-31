# language: es
@E18-8
Característica: Cambiar el nombre de la organización desde la interfaz web
  Como owner o admin de la organización
  quiero cambiar su nombre desde la pestaña «Organización»,
  para que diga lo que es ahora (D108).

  Antecedentes:
    Dado la organización "Taller" con el código del equipo "ABCD-EFGH-JKLM"
    Y que en "Taller" están estas personas:
      | usuario  | papel   | correo             | expulsado |
      | lucia.m  | owner   | lucia@taller.mx    | no        |
      | andres.v | admin   | andres@taller.mx   | no        |
      | pedro.r  | miembro | pedro@taller.mx    | no        |

  Escenario: La ventana se abre con el nombre actual y al guardar cambia
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Entonces la ventana del nombre tiene escrito "Taller"
    Cuando escribe el nombre nuevo "  Taller Norte "
    Y guarda el nombre de la organización
    Entonces el modal se cierra
    Y ve el aviso de que la organización cambió de nombre
    Y la organización abierta se llama "Taller Norte"
    Y en el servidor la organización se llama "Taller Norte"

  Escenario: Un miembro no puede abrir la ventana
    Dado que "pedro.r" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Entonces el modal se cierra

  Escenario: Cancelar no cambia nada
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y escribe el nombre nuevo "Taller Norte"
    Y pulsa «Cancelar»
    Entonces el modal se cierra
    Y no se envía ninguna petición para cambiar el nombre
    Y la organización abierta se llama "Taller"

  Escenario: Guardar el mismo nombre cierra la ventana sin pedir nada
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y guarda el nombre de la organización
    Entonces el modal se cierra
    Y no se envía ninguna petición para cambiar el nombre

  Escenario: Un nombre vacío se avisa sin pedir nada
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y escribe el nombre nuevo "   "
    Y guarda el nombre de la organización
    Entonces la ventana del nombre avisa de que falta
    Y no se envía ninguna petición para cambiar el nombre
    Cuando escribe el nombre nuevo "Taller Norte"
    Entonces la ventana del nombre no avisa de nada

  Escenario: Un nombre demasiado largo se avisa en la ventana
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor responde al cambio de nombre con el error "organization_name_too_long"
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y escribe el nombre nuevo "Taller Norte"
    Y guarda el nombre de la organización
    Entonces la ventana del nombre avisa de que es demasiado largo
    Y la ventana del nombre tiene escrito "Taller Norte"

  Escenario: Mientras se envía no se cierra, no cambia ni se envía otra vez
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y escribe el nombre nuevo "Taller Norte"
    Y guarda el nombre de la organización
    Y guarda el nombre de la organización
    Y escribe el nombre nuevo "Otro"
    Y pulsa «Cancelar»
    Entonces la ventana del nombre tiene escrito "Taller Norte"
    Cuando llega la respuesta
    Entonces el modal se cierra
    Y se envía una sola petición para cambiar el nombre

  Escenario: A un admin se le dice cómo se llama ahora y puede guardar el suyo
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y escribe el nombre nuevo "Taller Sur"
    Y en el servidor la organización "Taller" pasa a llamarse "Taller Norte"
    Y guarda el nombre de la organización
    Entonces la ventana del nombre avisa de que ahora se llama "Taller Norte"
    Y la ventana del nombre tiene escrito "Taller Sur"
    Y la organización abierta se llama "Taller Norte"
    Cuando guarda el nombre de la organización
    Entonces el modal se cierra
    Y en el servidor la organización se llama "Taller Sur"

  Escenario: Si no se puede leer cómo se llama ahora, se avisa igual
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y escribe el nombre nuevo "Taller Sur"
    Y en el servidor la organización "Taller" pasa a llamarse "Taller Norte"
    Y el servidor falla una vez al decir quién soy
    Y guarda el nombre de la organización
    Entonces la ventana del nombre avisa de que alguien lo cambió

  Escenario: El nombre del owner queda aunque un admin lo cambiara antes
    Dado que "lucia.m" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y escribe el nombre nuevo "Taller Sur"
    Y en el servidor la organización "Taller" pasa a llamarse "Taller Norte"
    Y guarda el nombre de la organización
    Entonces el modal se cierra
    Y en el servidor la organización se llama "Taller Sur"
    Y la organización abierta se llama "Taller Sur"

  Escenario: Si se pierde la respuesta, guardar otra vez no da error
    Dado que "andres.v" ya inició sesión en el navegador
    Y que la respuesta al cambio de nombre se pierde
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y escribe el nombre nuevo "Taller Norte"
    Y guarda el nombre de la organización
    Entonces la ventana del nombre avisa de que algo falló
    Cuando guarda el nombre de la organización
    Entonces el modal se cierra
    Y ve el aviso de que la organización cambió de nombre

  Escenario: Si le quitan el papel con la ventana abierta, se cierra y se avisa
    Dado que "andres.v" ya inició sesión en el navegador
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y escribe el nombre nuevo "Taller Norte"
    Y le quitan el papel de admin a "andres.v" en el servidor
    Y guarda el nombre de la organización
    Entonces el modal se cierra
    Y ve el aviso de que su papel ya no se lo permite
    Y la organización abierta se llama "Taller"

  Escenario: Si la respuesta llega en otra página, el nombre cambia igual
    Dado que "lucia.m" ya inició sesión en el navegador
    Y que el servidor tarda en responder
    Cuando abre la pestaña Organización
    Y pulsa «Cambiar nombre»
    Y escribe el nombre nuevo "Taller Norte"
    Y guarda el nombre de la organización
    Y abre Mi cuenta
    Y llega la respuesta
    Entonces la organización abierta se llama "Taller Norte"
