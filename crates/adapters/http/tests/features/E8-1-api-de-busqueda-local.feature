# language: es
@E8-1 @E8-2 @E13-3
Característica: La búsqueda y los filtros en modo local
  Como quien trabaja en su equipo
  quiero buscar y guardar filtros igual que con un servidor.

  Escenario: En modo local se busca igual
    Dado una API en modo local recién instalada
    Y que la aplicación abrió el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Y que la aplicación creó el proyecto "Prueba local" con la clave "LOC"
    Cuando la aplicación busca en el proyecto "LOC" la consulta «tipo = error»
    Entonces el servidor responde 200
    Y la búsqueda no trae ninguna tarea

  Escenario: En modo local los filtros funcionan igual
    Dado una API en modo local recién instalada
    Y que la aplicación abrió el espacio de trabajo local como "ana" con la organización "Mi trabajo"
    Y que la aplicación creó el proyecto "Prueba local" con la clave "LOC"
    Cuando la aplicación guarda en el proyecto "LOC" un filtro con el cuerpo {"name":"Errores","query":"tipo = error"}
    Entonces el servidor responde 201
    Y la aplicación lista en el proyecto "LOC" los filtros "Errores"
