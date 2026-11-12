# Decisiones de diseño

Registro de lo que se decidió antes de empezar a programar, con el motivo y lo que se descartó. Sirve para que quien llegue al proyecto entienda por qué las cosas son así. Para cambiar una decisión, sigue [CONTRIBUTING.md](../CONTRIBUTING.md).

Fecha de esta ronda: 10 de noviembre de 2026.

## D1 · Rust en todo el sistema

- **Decisión:** núcleo, servidor, escritorio e interfaz se escriben en Rust.
- **Por qué:** el objetivo principal es una aplicación liviana y rápida; un solo lenguaje permite compartir el dominio entre servidor, escritorio y web.
- **Descartado:** un backend en Rust con interfaz en JavaScript, que duplicaría modelos y validaciones.

## D2 · Micro-kernel con núcleo modular hexagonal

- **Decisión:** un kernel mínimo aloja plugins; el núcleo de negocio se divide en módulos (`identity`, `projects`, `issues`, `workflow`, `planning`, `search`, `notifications`, `insights`, `automation`) y cada uno sigue arquitectura hexagonal.
- **Por qué:** las historias E16-1 a E16-3 piden añadir integraciones sin tocar el núcleo, y el sistema debe funcionar con distintas bases de datos y formas de uso. Los puertos aíslan el dominio de esos cambios.
- **Consecuencia:** un módulo no importa el dominio de otro; se comunican por eventos o por puertos de consulta.

## D3 · Plugins compilados ahora, WASM de terceros después

- **Decisión:** GitHub, IA y correo son crates compilados dentro del binario. «Instalar» y «desinstalar» (E11-1, E11-2) son activar el plugin y purgar sus datos. El contrato del plugin es serializable para poder cargar plugins externos en WASM más adelante.
- **Por qué:** un cargador dinámico engorda el binario y retrasa el núcleo, y todavía no hay plugins de terceros.
- **Descartado por ahora:** carga dinámica desde el primer día.

## D4 · Una sola interfaz: WASM en web y Tauri 2 en escritorio

- **Decisión:** la interfaz se escribe una vez, compilada a WASM. En escritorio corre dentro de Tauri 2; en web, en el navegador. Leptos es la propuesta para la interfaz, aún sin confirmar.
- **Por qué:** Tauri usa el webview del sistema operativo en vez de empaquetar un navegador, así que el instalador es pequeño. Una sola interfaz evita mantener dos.
- **Metas de peso:** instalador ≤ 15 MB, binario del servidor ≤ 25 MB, arranque < 1 s. Se miden cuando exista la primera ventana.

## D5 · SQLite en modo local, PostgreSQL en el servidor

- **Decisión:** el modo local de escritorio guarda en un archivo SQLite. El servidor usa PostgreSQL, tanto autoalojado como en la nube. Ambos comparten el mismo esquema lógico.
- **Por qué:** SQLite no necesita instalación y da transacciones e integridad referencial; PostgreSQL soporta el uso concurrente de un equipo. Dos motores SQL permiten un solo traductor de búsquedas.
- **Descartado:** archivos JSON para el modo local (la historia E13-1 original), por las dudas sobre integridad y por obligar a un segundo motor de búsqueda en memoria.
- **Abierto:** otros motores se añadirían como adaptadores nuevos.

## D6 · El navegador es solo cliente del servidor

- **Decisión:** el modo local existe solo en escritorio. La versión web siempre se conecta a un servidor.
- **Por qué:** el navegador no ofrece un almacenamiento local fiable para datos de trabajo, y simplifica la seguridad.

## D7 · Dos niveles de rol

- **Decisión:** a nivel de servidor hay `Admin` y `User`; a nivel de proyecto hay `Admin`, `Member` y `ReadOnly`. El admin del servidor puede administrar cualquier proyecto.
- **Por qué:** las historias usaban «admin» con dos significados y roles que no existían (líder, product owner, scrum master). El acceso del admin del servidor resuelve los proyectos que se quedan sin admin (E3-3).

## D8 · Inicio de sesión por nombre de usuario; correo obligatorio

- **Decisión:** la identidad es el `username`, que es con lo que se inicia sesión. Cada cuenta nueva necesita además un correo, único en el servidor; se guarda sin espacios y en minúsculas, así que la misma dirección con otras mayúsculas cuenta como repetida.
- **Por qué:** al principio el correo era opcional, porque E15-3 pide poder trabajar sin él. Se cambió a obligatorio para funcionar como el resto de aplicaciones: tener un medio para contactar a cada persona y, más adelante, poder recuperar la contraseña. E15-3 se entiende ahora como no recibir avisos por correo, no como no tenerlo.
- **Consecuencia:** el correo no sirve para iniciar sesión. Los correos son datos personales: el admin del servidor ve todos y cada persona solo el suyo (E1-5). Las cuentas creadas antes del cambio no tienen correo (la columna admite `NULL`); pedírselo queda pendiente. Mientras no haya envío de correos, quien olvida su contraseña la restablece con un código de un solo uso que le hace llegar el admin del servidor (E1-6).
- **Pendiente:** recuperar la contraseña por correo, cuando exista el servicio de correo (E15-1), y pedir el correo a las cuentas que no lo tienen.

## D9 · Parecido a Jira, con reglas ajustables por proyecto

- **Decisión:** un flujo de estados por proyecto con transiciones libres. Las columnas del tablero agrupan uno o más estados. El admin del proyecto decide: sprints en paralelo, qué pasa con las subtareas al borrar una tarea, si se publica una versión con tareas abiertas y cómo se mide el avance de las épicas.
- **Por qué:** el producto debe sentirse como Jira, pero con valores por defecto simples para equipos pequeños.
- **Valores por defecto:** un sprint activo a la vez, una columna por estado, borrar la tarea borra sus subtareas con aviso, y al publicar una versión se pregunta qué hacer con lo abierto.

## D10 · Alias de claves y estado «hecho» por defecto

- **Decisión:** al cambiar la clave de un proyecto, la anterior queda como alias permanente. Cada proyecto marca uno de sus estados de categoría hecho como el estado por defecto.
- **Por qué:** los vínculos de GitHub, los commits inteligentes y los filtros referencian tareas por clave (E12-2, E12-5), y `#done` necesita saber a qué estado mover cuando hay varios en la categoría hecho.

## D11 · Motor de automatización en el núcleo

- **Decisión:** las reglas «cuando pasa X, si se cumple Y, hacer Z» las ejecuta un módulo del núcleo. Los plugins solo aportan disparadores y acciones nuevos.
- **Por qué:** la historia E12-6 las pedía dentro de GitHub, pero así cualquier plugin futuro reutiliza el mismo motor y las reglas se gestionan en un solo lugar.

## D12 · Un único registro de eventos de cambio

- **Decisión:** todo cambio de estado emite un evento de dominio que se guarda en `CHANGE_EVENT`, solo de añadido.
- **Por qué:** de ese registro salen el historial de la tarea (E4-7), la actividad del proyecto (E10-2), los informes (E10-1), los avisos (E9-1), el tiempo real (E13-2) y la automatización. Sin él, el burndown no se puede calcular.

## D13 · IA con API key propia; servicio de Ceiba en el futuro

- **Decisión:** el plugin de IA define un puerto de proveedor. Hoy solo existe el adaptador con API key del admin del servidor. El servicio de IA gestionado por Ceiba será otro adaptador (E14-6).
- **Por qué:** ese servicio es el modelo de negocio previsto, pero no debe condicionar el núcleo ni exigir cobros dentro de una aplicación autoalojada.

## D14 · Cuentas de servicio para agentes y aplicaciones externas

- **Decisión:** un agente de IA externo o una aplicación de la suite Ceiba entra con el token de una cuenta de servicio, que tiene membresías y rol como cualquier cuenta.
- **Por qué:** así los permisos existentes limitan qué proyectos ve (E14-5) sin un sistema de permisos paralelo.

## D15 · Flujo de ramas con `main` y `develop`

- **Decisión:** las ramas de trabajo salen de `develop` y vuelven por pull request; `main` solo recibe entregas.
- **Por qué:** es un proyecto en grupo que trabaja con Scrum; `develop` integra el sprint sin desestabilizar lo publicado. El detalle está en [CONTRIBUTING.md](../CONTRIBUTING.md).

## D16 · Desarrollo guiado por comportamiento (BDD)

- **Decisión:** cada historia se desarrolla con BDD, empezando por el backend. Primero se escriben sus escenarios en Gherkin, en español y etiquetados con el ID de la historia; después las definiciones de pasos, que deben fallar; por último el código que los hace pasar. Los escenarios se ejecutan con `cucumber` contra los casos de uso, con adaptadores en memoria.
- **Por qué:** las historias no traían criterios de aceptación. Los escenarios los fijan en un formato que el equipo revisa antes de que exista código y que después se ejecuta como prueba.
- **Consecuencia:** una historia no está terminada mientras falle alguno de sus escenarios. `cucumber` es una dependencia solo de pruebas y no entra en los binarios.
- **Alcance:** los escenarios Gherkin describen el comportamiento visto desde los casos de uso. El contrato técnico de un puerto se prueba con una batería en Rust (decisión D18), no con Gherkin.

## D17 · Identificadores y tiempo en el kernel

- **Decisión:** el kernel ofrece `Id` (UUID versión 7, con el crate `uuid`), `Timestamp` (instante en UTC con precisión de milisegundos, con el crate `time`) y dos puertos compartidos por todos los módulos: `Clock` e `IdGenerator`. Los casos de uso piden la hora y los identificadores a esos puertos; nunca al sistema operativo.
- **Por qué:** un instante en UTC significa lo mismo en una PC y en un servidor con otra zona horaria, así que un proyecto local se sube sin convertir fechas; la zona horaria solo se aplica al mostrar la fecha en la interfaz. Con los puertos, las pruebas fijan la hora y los identificadores. Los módulos usan los tipos del kernel y no dependen de `uuid` ni de `time` directamente.
- **Consecuencia:** los adaptadores SQL guardan los instantes siempre en UTC (`timestamptz` en PostgreSQL, texto RFC 3339 terminado en `Z` en SQLite). Todo evento de dominio lleva su momento.
- **Descartado:** un `Timestamp` propio sin biblioteca de fechas, que obligaba a escribir a mano la lectura y escritura de fechas; y crear el identificador dentro del caso de uso sin puerto, que no dejaba fijarlo en las pruebas.
- **Pendiente:** el actor de los eventos, que se decide cuando el kernel tenga el tipo de actor.

## D18 · Adaptadores SQL: contrato compartido y eventos en la misma transacción

- **Decisión:** los adaptadores de persistencia viven en `crates/adapters/storage-sql`, con `sqlx` sobre `tokio`, un motor por feature de Cargo (`sqlite`, `postgres`) y migraciones por dialecto incrustadas en el binario. Cada puerto de repositorio tiene una batería de contrato en el módulo `testing` de su crate, que deben pasar el adaptador en memoria, el de SQLite y el de PostgreSQL.
- **Eventos:** el repositorio guarda el agregado junto con los eventos que produjo, en una sola transacción (`save(cuenta, eventos)`). No hay una unidad de trabajo general: un caso de uso cambia un agregado, y los demás módulos se enteran por eventos. Los eventos se guardan en `change_event` (D12) con su contenido en JSON, que se genera con `serde_json` solo dentro del adaptador.
- **Por qué:** así un fallo no deja un cambio sin su evento ni un evento sin su cambio, que es de lo que dependen historial, avisos, informes y automatización. La batería compartida garantiza que los tres adaptadores se comportan igual, también cuando dos operaciones llegan a la vez.
- **Consecuencia:** dominio y casos de uso siguen sin `sqlx`, `tokio` ni `serde`. Las pruebas de PostgreSQL necesitan un servidor (`docker compose up -d` y la variable `CEIBA_TEST_POSTGRES_URL`); sin ella se omiten con un aviso.
- **Descartado:** una unidad de trabajo que abra transacciones desde el caso de uso, por su complejidad y porque invita a transacciones que cruzan módulos.
- **Pendiente:** la entrega fiable de los eventos a los suscriptores, que se diseña con el bus de eventos del kernel leyendo de `change_event`; hoy `EventPublisher` avisa después de guardar, sin garantía. TLS hacia PostgreSQL, junto con el binario del servidor.

## D19 · El código del equipo es una invitación legible

- **Decisión:** el código del equipo se genera al crear la primera cuenta del servidor y se guarda legible en `instance_settings`. El admin del servidor puede verlo siempre para copiarlo y compartirlo. Tiene 12 símbolos en tres grupos (`K7QM-2XRD-9TFA`), sin letras ni cifras que se confundan, y se acepta escrito en minúsculas, sin guiones o con espacios.
- **Por qué:** «que no entre cualquiera» significa que hace falta el código para registrarse, no que el código sea secreto para quien administra. Si solo se viera una vez, nadie podría unirse después sin regenerarlo. Es una invitación compartida, no una contraseña personal: da acceso a crear una cuenta de rol `User` y se invalida al regenerarlo (E1-8).
- **Consecuencia:** al registrarse se comprueba primero el código y después el nombre de usuario, para que quien no tiene el código no pueda averiguar qué nombres existen. Limitar los intentos fallidos queda para el adaptador HTTP.
- **Descartado:** guardar solo el hash del código, como decía antes el modelo de datos.

## D20 · Contraseñas con Argon2id y códigos con la aleatoriedad del sistema

- **Decisión:** las contraseñas se guardan como hash Argon2id (versión 19) con los parámetros que recomienda OWASP: 19 MiB de memoria, 2 pasadas y 1 hilo, con una sal aleatoria por contraseña. El hash se guarda en formato PHC, que lleva dentro el algoritmo y sus parámetros. El código del equipo se genera con la fuente aleatoria del sistema operativo. Ambos adaptadores viven en `crates/adapters/security`, con el crate `argon2` de RustCrypto.
- **Por qué:** Argon2id es lento y gasta memoria a propósito, lo que encarece adivinar contraseñas por fuerza bruta. Como los parámetros viajan en el hash, se pueden subir más adelante sin romper las contraseñas guardadas.
- **Consecuencia:** al iniciar sesión la contraseña se comprueba tal como se escribe, sin aplicar la política, para que una contraseña anterior a una política más estricta siga sirviendo. Un hash ilegible es un error de datos, nunca una contraseña incorrecta. Cada hash cuesta decenas de milisegundos de CPU, así que el servidor debe calcularlo fuera de los hilos que atienden peticiones. Hashear y generar códigos pueden fallar si falla la fuente aleatoria del sistema; los puertos lo reflejan.
- **Pendiente:** volver a hashear al iniciar sesión cuando suban los parámetros (E1-3).

## D21 · Sesiones opacas en el servidor, con vencimiento fijo

- **Decisión:** iniciar sesión crea una fila en `session` con el hash del token, el dispositivo que nombra el cliente, el vencimiento y la revocación. El token son 32 bytes aleatorios que se entregan una sola vez; en la base se guarda su hash BLAKE2b-256 (crate `blake2` de RustCrypto, el mismo que usa `argon2`). La sesión dura 30 días desde que empieza. La política de sesiones admite renovarla con el uso, como mucho una vez al día, pero por defecto está desactivada.
- **Por qué:** una sesión guardada en el servidor se puede listar y cerrar, como hacen las páginas web con los dispositivos conectados. Un hash rápido basta porque el token ya es largo y aleatorio, y se comprueba en cada petición. El vencimiento fijo es más simple y predecible.
- **Revocación definitiva:** una sesión revocada no vuelve a cambiar. Si una petición que la estaba usando guarda después su copia anterior, renovada, ese guardado se ignora junto con sus eventos, y el repositorio responde que la sesión ya estaba revocada para que tampoco se avise de esos eventos; así cerrar sesión no se pierde por una carrera.
- **Consecuencia:** un usuario inexistente y una contraseña incorrecta reciben la misma respuesta, y en ambos casos se hace el mismo trabajo de hash, para no revelar qué nombres existen. Cada persona solo ve y cierra sus propias sesiones. El modo local sin servidor no tiene sesiones; el escritorio conectado a un servidor inicia sesión en él como el navegador y guarda el token en el llavero del sistema operativo.
- **Cambio de contraseña (E1-4):** revoca las demás sesiones de la cuenta, cada una con su `SessionRevoked`, y deja activa la sesión desde la que se hace. Primero se revocan las sesiones y después se guarda la cuenta con la contraseña nueva: no hay una transacción que abarque los dos agregados (D18), y así un fallo a medias deja la contraseña anterior con las demás sesiones ya cerradas, nunca la contraseña nueva con sesiones ajenas abiertas.
- **Versión de credencial (E1-4):** la cuenta lleva un contador que sube en uno con cada cambio de contraseña, y cada sesión guarda el valor con el que empezó. Una sesión solo sirve mientras coincide con el de su cuenta. Así, un inicio de sesión comprobado con la contraseña anterior que se guarde durante el cambio, o después, nace atrasado y no sirve nunca, sin bloqueos ni una transacción compartida. La sesión desde la que se cambia pasa a la versión nueva al final; `PasswordChanged` dice cuál es. Al guardar una cuenta que ya existe, el repositorio exige que la guardada tenga la misma versión y el mismo hash, o exactamente una versión menos; si no, responde `Stale` y no guarda nada. Por eso, de dos cambios de contraseña simultáneos solo se aplica uno y el otro se rechaza.
- **Restablecer la contraseña (E1-6):** el admin del servidor no elige la contraseña de nadie. Genera para otra cuenta un código de un solo uso (32 bytes aleatorios, el mismo tipo de secreto que un token de sesión, guardado solo como hash en `password_reset`) y se lo hace llegar a la persona, que elige con él su contraseña nueva. El código vence a las 24 horas y guarda la versión de credencial de la cuenta: cualquier cambio de contraseña, con ese código o de otra forma, lo invalida. Generarlo no cierra sesiones ni cambia la contraseña, para que un código generado por error no deje fuera a nadie; usarlo cierra todas las sesiones de la cuenta, cada una con su `SessionRevoked`, en el mismo orden que el cambio de contraseña. No se genera un código para una cuenta desactivada. Al usarlo, un código desconocido, usado, vencido o de una cuenta desactivada recibe la misma respuesta; solo se cierran las sesiones de la versión de contraseña anterior, no las abiertas después por otro uso del código a la vez, y en cuanto la contraseña nueva está guardada el resultado ya no es un error aunque falle marcar el código como usado. Un admin no genera un código para sí mismo: cambia su contraseña con la actual. **Pendiente:** enviar el código por correo cuando exista el servicio de correo (E15-1).
- **Despliegue de la versión de credencial:** la migración `0005_credential_version` se aplica al arrancar la versión que la trae, y una versión anterior se niega a arrancar sobre una base con un esquema más nuevo. Por eso, al actualizar un servidor, las instancias antiguas se detienen antes de arrancar la nueva: una instancia antigua que siga en marcha no compara versiones y aceptaría una sesión iniciada con la contraseña anterior. Volver atrás exige restaurar la base de antes de la migración, no solo arrancar el binario anterior. Restaurar una copia también vuelve a abrir las sesiones revocadas después de tomarla y devuelve las contraseñas que las cuentas tenían entonces: después de restaurar hay que revisar las sesiones abiertas, cerrar las que no deban seguir y pedir un cambio de contraseña a las cuentas que la cambiaron después de la copia.
- **Límites conocidos:** una sesión que nació atrasada no sirve, pero aparece como activa en la lista hasta que vence o se cierra. Si dos cambios de la misma cuenta coinciden desde dos sesiones, cada uno revoca la sesión del otro: la contraseña queda cambiada una sola vez y hay que volver a iniciar sesión. Si falla el último paso, la sesión actual deja de servir aunque la contraseña ya cambió. En los dos casos el cambio aceptado responde «vuelve a iniciar sesión» (`PasswordChanged::LogInAgain`), nunca un error: un error significa solo que esta petición no aplicó su cambio. No dice que la contraseña anterior siga sirviendo, porque otra petición pudo cambiarla a la vez; `ChangedMeanwhile` es el único error que dice con seguridad que otra petición la cambió.
- **Pendiente:** que una cuenta desactivada no pueda iniciar sesión ni usar las suyas ya está en los casos de uso, pero no se puede desactivar hasta E1-7. El límite de intentos fallidos al cambiar la contraseña llega con el adaptador HTTP.

## Sin decidir

- Reparto de las historias por sprint.
- Biblioteca de interfaz (Leptos es la propuesta).
- Gramática del JQL y sus palabras clave en español.
- Alcances de los tokens de API y contrato de la API pública.
