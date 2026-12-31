---
name: Ceiba Work
description: Gestor de proyectos autoalojado con la sobriedad de un manual de producto de Ulm.
colors:
  orange: "#c24c1c"
  orange-ink: "#9a3a13"
  green: "#3f9a5b"
  signal: "#a3262a"
  ink: "#1b1b1a"
  ink-2: "#5c5c58"
  ink-3: "#646460"
  grey-dot: "#8a8a84"
  rule: "#d4d4ce"
  rule-soft: "#ecece8"
  body: "#e9e9e5"
  panel: "#f7f7f4"
  white: "#ffffff"
  dark: "#1b1b1a"
  dark-2: "#2a2a28"
  dark-ink: "#f2f2ee"
  dark-dim: "#a9a9a2"
typography:
  display:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "40px"
    fontWeight: 600
    lineHeight: 1.05
    letterSpacing: "-0.03em"
  body-lg:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 400
    lineHeight: 1.5
  body:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.5
  body-sm:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
  key:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 700
    letterSpacing: "0.04em"
  label:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    letterSpacing: "0.09em"
rounded:
  sm: "6px"
  md: "8px"
  lg: "10px"
  xl: "12px"
  full: "9999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "20px"
  xl: "24px"
  2xl: "32px"
  3xl: "40px"
  4xl: "48px"
components:
  button-primary:
    backgroundColor: "{colors.orange}"
    textColor: "{colors.white}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "12px 20px"
  button-primary-large:
    backgroundColor: "{colors.orange}"
    textColor: "{colors.white}"
    typography: "{typography.body-lg}"
    rounded: "{rounded.lg}"
    height: "52px"
    width: "100%"
  input:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "0 14px"
    height: "50px"
  input-code:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "0 14px"
    height: "50px"
  input-search:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "0 14px"
    height: "44px"
  button-secondary:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "12px 20px"
  dialog:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.xl}"
  dialog-footer:
    backgroundColor: "{colors.panel}"
    padding: "16px 32px"
  notice:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink-2}"
    rounded: "{rounded.lg}"
    padding: "14px 16px"
  tab:
    textColor: "{colors.ink-2}"
    rounded: "{rounded.sm}"
    padding: "8px 14px"
  tab-active:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "8px 14px"
  filter:
    textColor: "{colors.ink-2}"
    rounded: "{rounded.sm}"
    padding: "8px 10px"
  filter-active:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "8px 10px"
  table:
    backgroundColor: "{colors.white}"
    rounded: "{rounded.xl}"
    padding: "0 24px"
  table-header:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink-3}"
    typography: "{typography.label}"
    height: "44px"
  table-row:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    height: "64px"
  top-bar:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink}"
    padding: "0 32px"
    height: "64px"
  role-dot-admin:
    backgroundColor: "{colors.orange}"
    rounded: "{rounded.full}"
    size: "10px"
  role-dot-member:
    backgroundColor: "{colors.green}"
    rounded: "{rounded.full}"
    size: "10px"
  role-dot-readonly:
    textColor: "{colors.grey-dot}"
    rounded: "{rounded.full}"
    size: "10px"
  brand-mark:
    backgroundColor: "{colors.ink}"
    rounded: "{rounded.full}"
    size: "26px"
---

[English](DESIGN.md) · Español

# Design System: Ceiba Work

## Overview

**Creative North Star: "El Manual de Ulm"**

Ceiba Work se presenta como el manual de un aparato Braun convertido en herramienta de trabajo: menos, pero mejor. La interfaz se explica sola con etiquetas de función pequeñas en mayúsculas espaciadas y con un punto de color por estado, igual que los indicadores de un equipo de audio. Cada control se gana su sitio; no hay adorno que no diga algo.

El material es un gris claro mate como carcasa (cuerpo y panel), superficies de trabajo blancas, tinta casi negra y reglas finas de un píxel. La profundidad es la de un objeto industrial: esquinas suavemente redondeadas (6–12px) y sombras cortas y blandas, nunca dramáticas. Un único naranja quemado hace de botón de encendido: marca la acción principal y el punto de la marca, y nada más compite con él. La densidad es de herramienta, no de folleto: filas de tabla de 64px, rejilla con raíl lateral fijo, cifras tabulares.

La pantalla de entrada admite un campo oscuro casi negro como mitad visual: una ceiba dibujada como rejilla de altavoz (un campo de puntos generado en código, no una imagen rasterizada) con el sol como único punto naranja. Esa ilustración puede sustituirse por una fotografía; la decisión está abierta, así que el campo oscuro es un recurso de la entrada, no del resto del producto. El mundo rechaza de forma explícita el gestor de proyectos por defecto (barra lateral oscura, acento morado, Inter en todo) y el estilo crema y terracota de las herramientas de IA.

**Key Characteristics:**

- Gris mate de carcasa, superficies blancas, tinta casi negra.
- Un naranja con una sola tarea: la acción principal y el punto de encendido de la marca.
- Etiquetas de función en mayúsculas pequeñas y espaciadas, como serigrafía de un aparato.
- Puntos de color como indicadores de estado y de papel, siempre acompañados de texto.
- Una sola familia tipográfica (Schibsted Grotesk) para todo.
- Reglas finas y sombras blandas y cortas; nada flota.

## Colors

Una paleta de aparato: neutros cálidos casi sin croma, un naranja de encendido y un verde de «en marcha».

### Primary

- **Naranja de encendido** (orange): el botón de acción principal de cada pantalla («Entrar», «Crear proyecto»), el punto interior de la marca, el sol de la ilustración de entrada y el punto de papel «admin del proyecto». El texto blanco sobre él alcanza 4.83:1.
- **Naranja tostado** (orange-ink): el canto inferior de un píxel bajo el botón principal, que le da grosor de tecla física.

### Secondary

- **Verde en marcha** (green): estado vivo o correcto (servidor conectado, sesión que dura 30 días) y el punto de papel «miembro». Nunca como acción.
- **Rojo de señal** (signal): errores, y nada más: el punto de un aviso de error, el texto del error bajo un campo y el borde del campo que no vale. Alcanza 7,3:1 sobre blanco y 6,8:1 sobre el panel. Es más oscuro y más frío que el naranja para no confundirse con la acción principal.

### Neutral

- **Tinta** (ink): texto principal, títulos, borde de campo con foco, contorno de foco de teclado, fondo de la marca.
- **Tinta media** (ink-2): texto secundario, subtítulos, pestañas y filtros en reposo, celdas de dato secundario.
- **Tinta de etiqueta** (ink-3): etiquetas de función, placeholders, contadores, pie de servidor. Cumple 4.88:1 sobre el cuerpo y 5.54:1 sobre el panel.
- **Gris de punto** (grey-dot): el anillo hueco del papel «solo lectura». Como gráfico no textual alcanza 3,5:1 sobre blanco (#8a8a84), por encima del 3:1 que pide un gráfico que no es texto.
- **Regla** (rule): bordes de campos, reglas separadoras, contorno de la tabla y de pestañas y filtros activos, borde discontinuo de avisos.
- **Regla suave** (rule-soft): separadores entre filas de tabla.
- **Cuerpo** (body): fondo de las pantallas de trabajo; la carcasa.
- **Panel** (panel): barra superior, cabecera de tabla, mitad del formulario de entrada.
- **Blanco** (white): superficies de trabajo (tabla, campos, pestaña y filtro activos).
- **Campo oscuro** (dark, dark-2, dark-ink, dark-dim): solo en la mitad visual de la entrada: fondo casi negro, puntos apagados de la rejilla, texto claro y texto atenuado.

### Named Rules

**La Regla del Botón de Encendido.** El naranja tiene un solo trabajo: la acción principal de la pantalla y el punto de encendido de la marca (incluido el sol de la ilustración). Como punto de papel marca al admin del proyecto, que es la persona que puede actuar sobre él. Una pantalla tiene como mucho una acción principal naranja. Ni enlaces, ni fondos, ni titulares, ni decoración en naranja.

**La Regla del Indicador.** El estado y el papel se dicen con un punto de 10px (8px en notas en línea) más una palabra: naranja relleno = admin del proyecto, verde relleno = miembro, anillo gris hueco = solo lectura; verde también = en marcha. El punto nunca va solo: el texto lleva el significado y el color lo acelera. Donde aparecen los puntos de papel, una leyenda los explica.

## Typography

**Display Font:** Schibsted Grotesk (con system-ui, sans-serif)
**Body Font:** Schibsted Grotesk (con system-ui, sans-serif)

**Character:** Una sola grotesca, firme y algo técnica, en cuatro pesos (400, 500, 600, 700). La jerarquía sale del tamaño, el peso y el espaciado, no de cambiar de familia; las etiquetas en mayúsculas pequeñas hacen de serigrafía.

### Hierarchy

- **Display** (600, 40px, 1.05, -0.03em): el título de cada pantalla («Iniciar sesión», «Proyectos») y el titular de la ilustración de entrada. Uno por pantalla.
- **Body large** (400, 16px, 1.5): subtítulo bajo el display, texto que se escribe en los campos de la entrada, texto del botón principal grande.
- **Body** (400–600, 15px, 1.5): texto de trabajo, celdas de tabla (nombre en 600), pestañas y filtros (500), botones (600).
- **Section** (600, 22px, -0.02em): el título de una sección dentro de una pantalla de trabajo («Sesiones», «Miembros»).
- **Body small** (400, 13–14px): ayudas, leyendas, pie de servidor, notas.
- **Key** (700, 15px, 0.04em): claves de proyecto en tablas (por ejemplo `CEI`).
- **Label** (600, 11px, 0.09em, MAYÚSCULAS): etiquetas de función: rótulos de campo, cabeceras de columna, encabezado del raíl de filtros, nombre de la organización sobre el usuario.
- **Marca** (700, 16–18px, -0.01em): el nombre «Ceiba Work» junto a su punto.

### Named Rules

**La Regla de la Serigrafía.** Las mayúsculas espaciadas de 11px nombran una función (un campo, una columna, un grupo de controles); no anuncian un titular ni se ponen encima de él como antetítulo.

**La Regla de una Familia.** Schibsted Grotesk para todo. El peso de cada fuente cuenta frente al presupuesto de la interfaz; una segunda familia tiene que justificar su peso.

## Layout

Las pantallas de trabajo tienen una barra superior de 64px (panel, regla inferior) dividida en marca (240px), pestañas y usuario, con 32px de margen lateral. Debajo, una rejilla de raíl fijo de 240px más contenido flexible, con 48px entre columnas y 40px de aire superior. El raíl lleva filtros y su leyenda; el contenido abre con el título display y las acciones alineadas abajo a la derecha, y debajo la tabla.

La entrada es una partición 50/50: a la izquierda el campo oscuro con la ilustración, la marca arriba a 40/48px y el titular abajo; a la derecha el formulario centrado con un ancho máximo de 420px, el enlace de registro arriba a la derecha y el pie de servidor e idioma abajo.

El ritmo de espaciado se mueve en pasos de 4px con preferencia por 8, 12, 20, 24, 32, 40 y 48. Las tablas usan columnas de ancho fijo para los datos cortos y una columna flexible para el nombre. Los mockups están dibujados a 1440×900 y se adaptan a pantallas estrechas (D36).

**Móvil** (por debajo de 900px): la entrada pierde la mitad oscura y lleva la marca arriba del formulario; la barra superior deja solo el punto de la marca, las pestañas y el avatar, y el selector de idioma pasa al menú de la persona; las tablas esconden las columnas secundarias (correo, fechas) y el papel en la organización pasa bajo el nombre; la tabla de miembros del proyecto apila cada fila (nombre y acción arriba, el selector de papel debajo); el raíl va después del contenido; el botón principal de una sección ocupa todo el ancho. Nada se desplaza de lado.

## Elevation & Depth

Sistema híbrido de tonos y sombras cortas. La profundidad principal es tonal: cuerpo gris, panel más claro, superficie blanca. Las sombras son blandas, de poco recorrido y casi siempre combinadas con un contorno de regla de un píxel; ningún elemento flota en reposo más allá de la tabla.

### Shadow Vocabulary

- **Contorno de pieza** (`box-shadow: 0 0 0 1px #d4d4ce`): filtro activo y parte del resto de piezas blancas; un borde dibujado como sombra.
- **Pieza seleccionada** (`box-shadow: 0 1px 2px rgba(0,0,0,.08), 0 0 0 1px #d4d4ce`): pestaña activa de la barra superior.
- **Bandeja** (`box-shadow: 0 0 0 1px #d4d4ce, 0 8px 24px -16px rgba(0,0,0,.25)`): la tabla, la superficie de trabajo principal.
- **Tecla de encendido** (`box-shadow: 0 1px 0 #9a3a13, 0 4px 10px -4px rgba(194,76,28,.6)`): el botón principal; canto tostado de un píxel y un halo naranja corto debajo.
- **Halo de foco** (`box-shadow: 0 0 0 3px rgba(194,76,28,.18)`): campo de texto con foco, junto al borde en tinta.
- **Modal** (`box-shadow: 0 0 0 1px #d4d4ce, 0 28px 56px -28px rgba(27,27,26,.45), 0 2px 6px rgba(27,27,26,.06)`): la única pieza que flota de verdad, sobre un velo de tinta al 42 %.

### Named Rules

**La Regla de la Bandeja.** La superficie de trabajo (la tabla) es la única pieza en reposo con sombra de distancia; el resto se distingue por tono y contorno. Un modal abierto queda por encima de todo con su propia sombra.

## Shapes

Esquinas suavemente redondeadas en cuatro pasos según el tamaño de la pieza: 6px para piezas pequeñas (pestañas, filtros, botón del ojo), 8px para campos y botones, 10px para el botón grande de entrada y los avisos, 12px para la tabla. Los indicadores, la marca y el avatar son círculos perfectos. Los bordes son reglas de un píxel; el borde discontinuo se reserva para avisos y estados vacíos. Los iconos son trazos SVG en línea de 1.6–2px de grosor, 14–18px, en el color del texto.

## Components

### Buttons

Una tecla física: sólida, de canto marcado, sin brillo.

- **Shape:** esquinas suaves (8px; 10px en el botón de ancho completo de la entrada).
- **Primary:** fondo naranja, texto blanco 600, 12px 20px de relleno, icono de trazo blanco opcional a la izquierda (acción) o a la derecha (avance). En la entrada ocupa todo el ancho con 52px de alto.
- **Secondary:** fondo blanco, texto en tinta 600, contorno de regla con un canto inferior de un píxel; hover en panel. Para «Cancelar» y acciones de apoyo («Unirme con un código»).
- **Hover / Focus:** el principal se oscurece a `#b14417`; foco de teclado con contorno de 2px en tinta separado 3px.
- **Enviando:** el botón principal se aclara (`#cf7651`), queda `aria-disabled`, cambia su texto a la acción en curso («Uniendo…», «Creando…») con un giro de trazo de 14px, y los campos pasan a solo lectura. El giro se detiene con `prefers-reduced-motion`.
- **Enlace de acción:** texto en tinta 600 sin subrayado («Abrir», «Volver a él»), alineado a la derecha de la fila.

### Chips / Filters

- **Style:** filas de filtro a lo ancho del raíl, texto ink-2 500 con contador ink-3 a la derecha, 8px 10px de relleno, esquinas de 6px.
- **State:** el activo pasa a superficie blanca, texto en tinta y contorno de regla.

### Cards / Containers

- **Corner Style:** 12px para la tabla.
- **Background:** blanco sobre el cuerpo gris.
- **Shadow Strategy:** sombra de bandeja (ver Elevation & Depth).
- **Border:** contorno de regla dibujado como sombra; filas separadas por regla suave.
- **Internal Padding:** 24px laterales; filas de 64px, cabecera de 44px en panel con etiquetas de función.
- **Fila seleccionada:** fondo tintado muy claro.
- **Aviso:** caja de borde discontinuo en regla, esquinas de 10px, 16px 24px de relleno, texto ink-2 con el dato en tinta.

### Inputs / Fields

- **Style:** superficie blanca, borde de regla de 1px, esquinas de 8px, 50px de alto (44px en búsqueda), icono de trazo a la izquierda en ink-3, texto en 16px (15px en búsqueda). Rótulo con etiqueta de función 8px por encima.
- **Focus:** el borde pasa a tinta con halo de foco de 3px.
- **Contraseña:** botón de ojo de 32px, esquinas de 6px, foco con contorno en tinta.
- **Error:** borde en rojo de señal y, debajo, el mensaje en rojo de señal 500 de 13px con un punto de 8px. El mensaje nombra el problema y cómo arreglarlo. Se muestra al enviar, no mientras se escribe.
- **Ayuda:** texto ink-2 de 13px bajo el campo, donde va el error cuando lo hay.
- **Solo lectura:** fondo de panel y texto ink-2.
- **Código:** 18px 600, en mayúsculas y con 0.14em de espaciado, para códigos de equipo y de proyecto. La clave del proyecto usa un campo de 200px en 700 y mayúsculas.
- **Contador:** cifras tabulares ink-3 a la derecha del rótulo («12 / 80»); pasa a rojo de señal al superar el límite.

### Dialogs

Un modal solo para una tarea corta que interrumpe a propósito: unirse a un proyecto, crear un proyecto.

- **Shape:** superficie blanca con esquinas de 12px y sombra de modal, sobre un velo de tinta al 42 %. Ancho fijo según la tarea (480px para un campo, 560px para un formulario).
- **Cabecera:** título de 24px 600 (-0.02em) con una frase de ayuda ink-2 debajo, y a la derecha un botón ✕ de 32px (trazo de 1.8px).
- **Cuerpo:** 24px 32px de relleno, 22px entre campos.
- **Pie:** franja de panel con regla superior; «Cancelar» (secundario) y la acción principal naranja, alineados a la derecha.
- **Aviso:** caja de panel con contorno de regla y esquinas de 10px: punto de 10px y frase en tinta 600 seguida de la explicación en ink-2. Rojo de señal si es un error, verde si no lo es («Ya eres miembro»).
- **Movimiento:** entra subiendo 8px en 220ms con curva de salida exponencial; sin movimiento con `prefers-reduced-motion`.
- **Teclado:** se abre con `showModal()`, el foco va al primer campo, Escape cierra y el foco vuelve al botón que lo abrió.
- **Opción única:** un grupo de radio se muestra como pieza blanca con contorno en tinta y punto de radio dibujado (plantilla Scrum).

### Navigation

- **Barra superior:** panel de 64px con regla inferior; marca a la izquierda, pestañas en el centro, organización (etiqueta) y usuario (600) con avatar circular de 34px a la derecha.
- **Pestañas:** texto ink-2 500, 8px 14px, esquinas de 6px; la activa es una pieza blanca con sombra de pieza seleccionada y texto en tinta.

### Menús

- **Menú de la persona:** el avatar de la barra es un botón (con su organización, su nombre y una flecha) que abre un menú: cabecera con nombre y correo, «Mi cuenta», las organizaciones cuando son dos o más (nombre, rol en una etiqueta y una marca en la abierta; los nombres largos se cortan y una lista larga se desplaza), «Unirse a otra organización», «Crear una organización» (donde el servidor lo permite), el idioma (solo en móvil) y «Cerrar sesión». Superficie blanca, esquinas de 10px, contorno de regla y sombra corta; filas de 40px con icono de trazo en ink-2; hover en panel.
- **Menú de fila:** el mismo menú, abierto desde el botón «más» de una fila (32px, tres puntos dibujados), con las acciones de esa persona. Se cierra con Escape o al pulsar fuera.
- **Acción de texto de fila:** texto en tinta 600, sin subrayado, con subrayado naranja al pasar («Cerrar», «Quitar», «Salir», «Readmitir»).

### Códigos para compartir

- **Caja de código** (código del equipo, código del proyecto): pieza blanca con contorno de regla en el raíl; el código en 18px 700 sin cortar, una frase de ayuda en 13px y los botones secundarios pequeños «Copiar» y «Regenerar»; «Copiado» con punto verde tras copiar.
- **Código que se ve una vez** (código de un solo uso): dentro de su modal, caja de panel con el código en 18px 600 en grupos de 8 y su vencimiento debajo.

### Secciones y formularios de trabajo

- **Sección:** título Section con una frase ink-2 debajo y su acción a la derecha; 40px entre secciones.
- **Formulario de sección** (cambiar la contraseña): pieza blanca con contorno de regla, 28px 32px de relleno y como mucho 560px de ancho; los campos son los de los modales.
- **Selector de papel:** `select` nativo de 40px con el punto del papel elegido a la izquierda; se guarda al elegirlo y vuelve al anterior si se rechaza.
- **Opciones con punto:** en un modal, cada papel es una pieza blanca con radio dibujado, punto y palabra, y su descripción debajo; la elegida lleva contorno en tinta.
- **Tabla apilada:** en móvil, cada fila de la tabla de miembros del proyecto se apila en dos líneas.

### Indicadores de papel y estado (signature)

Punto de 10px junto a la palabra del papel, separado 8px: naranja relleno (admin del proyecto), verde relleno (miembro), anillo gris hueco de 2px (solo lectura). Las notas de estado usan un punto verde de 8px. El raíl de filtros cierra con una leyenda que explica cada punto con lo que la persona puede hacer.

### Marca

Un círculo de tinta (26px; 30px en claro sobre el campo oscuro) con un punto naranja centrado, como el piloto de encendido de un aparato, seguido de «Ceiba Work» en 700.

### Ilustración de entrada

Campo de puntos tipo rejilla de altavoz en una cuadrícula regular (paso de 13px, radio de 1.3px), generado en código como SVG: puntos apagados para el fondo, puntos claros y medios para dibujar la ceiba (tronco corto y macizo con raíces tabulares, ramas gruesas y abiertas y una copa redondeada por capas que se sale por los dos lados, como las ceibas viejas de las plazas) y un único punto naranja como sol. Es provisional: puede sustituirse por fotografía.

- **Movimiento:** los puntos del árbol crecen bajo el puntero (hasta un radio de 6.4px, sin llegar a tocarse) y los de su recorrido pasan a blanco y se quedan 450ms, dejando un rastro corto que se encoge en 900ms. Solo reacciona el árbol: ni el suelo, ni el fondo, ni el sol, y el rastro nunca es naranja (La Regla del Botón de Encendido). Sin movimiento con `prefers-reduced-motion`.

## Do's and Don'ts

### Do:

- **Do** reserva el naranja (#c24c1c) para la única acción principal de la pantalla, el punto de la marca y el punto de admin del proyecto.
- **Do** acompaña cada punto de color con su palabra, y pon una leyenda donde aparezcan los puntos de papel.
- **Do** nombra campos, columnas y grupos con etiquetas de función de 11px, 600, 0.09em, en mayúsculas.
- **Do** separa capas por tono (cuerpo #e9e9e5, panel #f7f7f4, blanco) y reglas de 1px antes que por sombras.
- **Do** usa cifras tabulares solo donde hay cifras alineadas: contadores, fechas de tabla, recuentos de filtros. En el texto corrido ensanchan los puntos y las comas («lucia . m»).
- **Do** dibuja los iconos como trazos SVG en línea en el color del texto.

### Don't:

- **Don't** uses una barra lateral oscura, un acento morado ni Inter como fuente única: es el gestor de proyectos por defecto que este mundo rechaza.
- **Don't** caigas en la casa crema y terracota de las herramientas de IA.
- **Don't** uses el naranja para enlaces, fondos de sección, titulares o estados de error; los errores van en rojo de señal.
- **Don't** uses el rojo de señal para nada que no sea un error.
- **Don't** pongas un antetítulo en mayúsculas encima de un titular; las etiquetas nombran funciones.
- **Don't** saques el campo oscuro de la pantalla de entrada.
- **Don't** muestres un punto de estado sin su texto.
