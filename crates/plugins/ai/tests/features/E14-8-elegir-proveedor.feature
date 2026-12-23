# language: es
@E14-8
Característica: Elegir el proveedor de la IA
  Como dueño o administrador de la organización
  quiero conectar la clave que ya tengo, de Claude, OpenAI, Gemini o DeepSeek
  para usar el que mejor me convenga por precio o capacidad.

  Antecedentes:
    Dado que la organización usa el plugin de IA
    Y que "ana" es "dueña" de la organización
    Y que el proveedor acepta la clave "sk-claude"
    Y que "openai" acepta la clave "sk-openai"
    Y que "gemini" acepta la clave "sk-gemini"
    Y que "deepseek" acepta la clave "sk-deepseek"

  Esquema del escenario: Se conecta con el proveedor elegido
    Cuando "ana" conecta "<proveedor>" con la clave "<clave>" y el modelo "fast"
    Entonces la IA queda conectada con "<proveedor>" y el modelo "fast"
    Y la clave "<clave>" no se guarda a la vista
    Y se emite el evento "AiConnected"

    Ejemplos:
      | proveedor | clave       |
      | claude    | sk-claude   |
      | openai    | sk-openai   |
      | gemini    | sk-gemini   |
      | deepseek  | sk-deepseek |

  Escenario: La clave se comprueba en el proveedor elegido
    Cuando "ana" conecta "deepseek" con la clave "sk-openai" y el modelo "best"
    Entonces la conexión se rechaza porque "el proveedor no la acepta"
    Y la IA no está conectada

  Escenario: Cambiar de proveedor pide su clave
    Dado que "ana" conectó la IA con la clave "sk-claude" y el modelo "best"
    Cuando "ana" cambia a "openai" sin escribir otra clave
    Entonces la conexión se rechaza porque "la clave no es válida"
    Y la IA queda conectada con "claude" y el modelo "best"
    Y la clave de "claude" no llegó a ningún otro proveedor
    Cuando "ana" conecta "openai" con la clave "sk-openai" y el modelo "best"
    Entonces la IA queda conectada con "openai" y el modelo "best"

  Escenario: Contesta el proveedor conectado
    Dado que "ana" ve el proyecto "TIENDA" · "Tienda en línea"
    Y que "ana" conectó "gemini" con la clave "sk-gemini" y el modelo "balanced"
    Y que el modelo contesta "Falta el pago."
    Cuando "ana" pregunta "¿Qué falta?"
    Entonces la respuesta es "Falta el pago."
    Y contestó "gemini" con el modelo "balanced" y la clave "sk-gemini"
