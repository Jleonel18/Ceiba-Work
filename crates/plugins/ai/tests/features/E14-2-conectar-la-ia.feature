# language: es
@E14-2
Característica: Conectar la IA con la clave de la organización
  Como dueño o administrador de la organización
  quiero conectar un proveedor de inteligencia artificial con nuestra clave
  para usarla dentro de nuestros proyectos.

  Antecedentes:
    Dado que la organización usa el plugin de IA
    Y que "ana" es "dueña" de la organización
    Y que "luis" es "miembro" de la organización
    Y que el proveedor acepta la clave "sk-buena"

  Escenario: La clave se comprueba y se guarda cifrada
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Entonces la IA queda conectada con el modelo "best"
    Y la clave "sk-buena" no se guarda a la vista
    Y se emite el evento "AiConnected"

  Escenario: Quien no administra la organización no la conecta
    Cuando "luis" conecta la IA con la clave "sk-buena" y el modelo "best"
    Entonces la conexión se rechaza porque "no está permitido"
    Y la IA no está conectada

  Escenario: Alguien de fuera no sabe ni si está conectada
    Cuando "eva" mira la conexión de la IA
    Entonces la consulta se rechaza porque "no está permitido"

  Esquema del escenario: Una clave que no sirve no se guarda
    Cuando "ana" conecta la IA con la clave "<clave>" y el modelo "best"
    Entonces la conexión se rechaza porque "<motivo>"
    Y la IA no está conectada

    Ejemplos:
      | clave      | motivo                       |
      |            | la clave no es válida        |
      | sk mala    | la clave no es válida        |
      | sk-mala    | el proveedor no la acepta    |

  Escenario: Si el proveedor no contesta no se guarda nada
    Dado que el proveedor no contesta
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Entonces la conexión se rechaza porque "el proveedor no contesta"
    Y la IA no está conectada

  Escenario: Cambiar de modelo no pide otra vez la clave
    Dado que "ana" conectó la IA con la clave "sk-buena" y el modelo "best"
    Cuando "ana" cambia el modelo a "fast"
    Entonces la IA queda conectada con el modelo "fast"
    Y se emite el evento "AiConnected"

  Escenario: Sin conexión no hay modelo que cambiar
    Cuando "ana" cambia el modelo a "fast"
    Entonces la conexión se rechaza porque "la clave no es válida"

  Escenario: Desconectar borra la clave
    Dado que "ana" conectó la IA con la clave "sk-buena" y el modelo "best"
    Cuando "ana" desconecta la IA
    Entonces la IA no está conectada
    Y se emite el evento "AiDisconnected"

  Escenario: Un miembro no la desconecta
    Dado que "ana" conectó la IA con la clave "sk-buena" y el modelo "best"
    Cuando "luis" desconecta la IA
    Entonces la desconexión se rechaza porque "no está permitido"
    Y la IA queda conectada con el modelo "best"

  Escenario: Sin clave de la instalación no se puede guardar
    Dado que la instalación no tiene clave para cifrar
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "best"
    Entonces la conexión se rechaza porque "la instalación no tiene clave"

  Escenario: Sin el plugin no se conecta, pero sí se desconecta
    Dado que "ana" conectó la IA con la clave "sk-buena" y el modelo "best"
    Y que la organización deja de usar el plugin de IA
    Cuando "ana" conecta la IA con la clave "sk-buena" y el modelo "fast"
    Entonces la conexión se rechaza porque "el plugin no está"
    Cuando "ana" desconecta la IA
    Entonces la IA no está conectada
