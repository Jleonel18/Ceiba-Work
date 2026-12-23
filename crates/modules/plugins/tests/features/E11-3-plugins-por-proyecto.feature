# language: es
@E11-3
Característica: Activar los plugins en cada proyecto
  Como admin del proyecto
  quiero decidir cuáles de los plugins de la organización usa mi proyecto
  para que no lleve lo que no necesita.

  La organización elige sus plugins (E11-4) y funcionan en todos sus
  proyectos. El admin de un proyecto puede apagarlos en el suyo (D80).

  Antecedentes:
    Dada la organización "Taller Norte" con owner "lucia"
    Y que "marco" es admin del proyecto "Tienda" y "eva" solo miembro
    Y que "lucia" eligió el uso "team" con los plugins "notifications, email, github"

  Escenario: Un proyecto usa todos los de su organización mientras nadie diga lo contrario
    Cuando "marco" mira los plugins del proyecto "Tienda"
    Entonces ve encendidos "notifications, github" y ninguno apagado
    Y el plugin "github" funciona en el proyecto "Tienda"

  Escenario: Apagar uno solo cambia ese proyecto
    Dado que "marco" es admin del proyecto "Web" y "eva" solo miembro
    Cuando "marco" apaga "github" en el proyecto "Tienda"
    Entonces ve encendidos "notifications" y apagados "github"
    Y queda anotado que "marco" apagó "github" en el proyecto "Tienda"
    Y el plugin "github" no funciona en el proyecto "Tienda"
    Y el plugin "notifications" funciona en el proyecto "Tienda"
    Y el plugin "github" funciona en el proyecto "Web"

  Escenario: Volver a encenderlo
    Dado que "marco" apagó "github" en el proyecto "Tienda"
    Cuando "marco" enciende "github" en el proyecto "Tienda"
    Entonces ve encendidos "notifications, github" y ninguno apagado
    Y el plugin "github" funciona en el proyecto "Tienda"
    Y se han anotado 2 cambios de plugins de proyecto

  Escenario: Repetirlo no anota nada
    Dado que "marco" apagó "github" en el proyecto "Tienda"
    Cuando "marco" apaga "github" en el proyecto "Tienda"
    Entonces ve encendidos "notifications" y apagados "github"
    Y se han anotado 1 cambios de plugins de proyecto

  Escenario: Encenderlo en el proyecto no lo pone en la organización
    Cuando "marco" enciende "ai" en el proyecto "Tienda"
    Entonces se rechaza porque la organización no usa el plugin
    Y el plugin "ai" no funciona en el proyecto "Tienda"

  Escenario: Si la organización lo quita y lo vuelve a poner, el proyecto conserva lo suyo
    Dado que "marco" apagó "github" en el proyecto "Tienda"
    Cuando "lucia" elige el uso "team" sin plugins
    Y "marco" mira los plugins del proyecto "Tienda"
    Entonces el proyecto no tiene plugins que encender o apagar
    Cuando "lucia" elige el uso "team" con los plugins "github"
    Y "marco" mira los plugins del proyecto "Tienda"
    Entonces no ve ninguno encendido y ve apagados "github"

  Escenario: Los correos no son de un proyecto: cada persona decide los suyos
    Cuando "marco" apaga "email" en el proyecto "Tienda"
    Entonces se rechaza porque "email" no se enciende por proyecto

  Escenario: Un miembro no los cambia
    Cuando "eva" apaga "github" en el proyecto "Tienda"
    Entonces se rechaza porque no tiene permiso
    Y el plugin "github" funciona en el proyecto "Tienda"

  Escenario: A quien no es del proyecto no se le dice que existe
    Cuando "lucia" apaga "github" en el proyecto "Tienda"
    Entonces se rechaza porque el proyecto no existe
