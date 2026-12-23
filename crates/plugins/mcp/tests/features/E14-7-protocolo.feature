# language: es
@E14-7
Característica: El protocolo MCP
  Como miembro
  quiero conectar cualquier asistente que hable MCP, con la versión nueva o con las anteriores
  para no depender de uno en concreto.

  Antecedentes:
    Dado que la organización usa el plugin de MCP
    Y un asistente con el token de "ana" con el acceso "write"

  Esquema del escenario: Un cliente de las versiones con saludo acuerda la suya
    Cuando el cliente manda {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "<pide>", "capabilities": {}, "clientInfo": {"name": "x", "version": "1"}}}
    Entonces la respuesta tiene el estado 200 y "/result/protocolVersion" es "<acuerda>"
    Y la respuesta tiene el estado 200 y "/result/serverInfo/name" es "ceiba-work"

    Ejemplos:
      | pide       | acuerda    |
      | 2025-06-18 | 2025-06-18 |
      | 2025-11-25 | 2025-11-25 |
      | 2025-03-26 | 2025-11-25 |
      | 1999-01-01 | 2025-11-25 |

  Escenario: Las notificaciones se aceptan sin respuesta
    Cuando el cliente manda {"jsonrpc": "2.0", "method": "notifications/initialized"}
    Entonces la notificación se acepta

  Escenario: La comprobación de vida responde
    Cuando el cliente manda {"jsonrpc": "2.0", "id": "p", "method": "ping"}
    Entonces la respuesta tiene el estado 200 y "/id" es "p"

  Escenario: Un cliente nuevo pregunta qué hay sin saludar
    Dado un cliente de la versión "2026-07-28"
    Cuando el cliente pide "server/discover"
    Entonces la respuesta tiene el estado 200 y "/result/supportedVersions/0" es "2026-07-28"
    Y la respuesta tiene el estado 200 y "/result/resultType" es "complete"

  Escenario: Un cliente nuevo ve y usa las herramientas
    Dado un cliente de la versión "2026-07-28"
    Cuando el cliente pide "tools/list"
    Entonces la respuesta tiene el estado 200 y "/result/tools/0/name" es "list_projects"
    Y la respuesta tiene el estado 200 y "/result/cacheScope" es "private"

  Escenario: Una versión que no existe dice cuáles hay
    Dado un cliente de la versión "2099-01-01"
    Cuando el cliente pide "tools/list"
    Entonces la respuesta tiene el estado 400 y el error -32022
    Y la respuesta tiene el estado 400 y "/error/data/supported/0" es "2026-07-28"

  Esquema del escenario: Las cabeceras tienen que decir lo mismo que el mensaje
    Dado un cliente de la versión "2026-07-28" que manda la cabecera "<cabecera>" con "<valor>"
    Cuando el cliente llama a la herramienta "list_projects"
    Entonces la respuesta tiene el estado <estado>

    Ejemplos:
      | cabecera             | valor                             | estado |
      | mcp-method           | tools/list                        | 400    |
      | mcp-name             | comment_on_issue                  | 400    |
      | mcp-name             |                                   | 400    |
      | mcp-protocol-version | 2025-11-25                        | 400    |
      | mcp-name             | =?base64?bGlzdF9wcm9qZWN0cw==?=   | 200    |

  Escenario: A un cliente nuevo le falta decir qué sabe hacer
    Cuando el cliente manda con la cabecera de la versión "2026-07-28" {"jsonrpc": "2.0", "id": 1, "method": "tools/list"}
    Entonces la respuesta tiene el estado 400 y el error -32602

  Esquema del escenario: Un método que no existe
    Dado un cliente de la versión "<versión>"
    Cuando el cliente pide "resources/list"
    Entonces la respuesta tiene el estado <estado> y el error -32601

    Ejemplos:
      | versión    | estado |
      | 2026-07-28 | 404    |
      | 2025-11-25 | 200    |

  Escenario: Una herramienta que no existe
    Cuando el cliente manda {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "delete_issue", "arguments": {}}}
    Entonces la respuesta tiene el estado 200 y el error -32602

  Esquema del escenario: Lo que no es un mensaje se rechaza
    Cuando el cliente manda <mensaje>
    Entonces la respuesta tiene el estado 400 y el error -32600

    Ejemplos:
      | mensaje                                       |
      | []                                            |
      | {"jsonrpc": "1.0", "id": 1, "method": "ping"} |
      | {"jsonrpc": "2.0", "id": null, "method": "ping"} |
      | {"jsonrpc": "2.0", "id": 1}                   |
