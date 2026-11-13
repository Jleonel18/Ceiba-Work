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

## D7 · Roles en tres niveles

- **Decisión:** el servidor no tiene roles en la aplicación: lo que es de alojamiento (HTTPS, copias, instalar plug-ins, servicio de correo) lo hace quien opera el servidor, fuera de la aplicación. En cada organización hay `Owner`, `Admin` y `Member` (D22). En cada proyecto hay `Admin`, `Member` y `ReadOnly`. El owner y los admins de una organización pueden administrar cualquier proyecto de ella.
- **Por qué:** las historias usaban «admin» con dos significados y roles que no existían (líder, product owner, scrum master). Al principio el nivel de arriba era el servidor, con `Admin` y `User`; con las organizaciones (D22) ese poder pasa al owner y a los admins de cada organización, y solo alcanza a sus miembros y a sus proyectos. Su acceso a los proyectos resuelve los que se quedan sin admin (E3-4).

## D8 · Inicio de sesión por nombre de usuario; correo obligatorio

- **Decisión:** la identidad es el `username`, que es con lo que se inicia sesión. Cada cuenta nueva necesita además un correo, único en el servidor; se guarda sin espacios y en minúsculas, así que la misma dirección con otras mayúsculas cuenta como repetida.
- **Por qué:** al principio el correo era opcional, porque E15-3 pide poder trabajar sin él. Se cambió a obligatorio para funcionar como el resto de aplicaciones: tener un medio para contactar a cada persona y, más adelante, poder recuperar la contraseña. E15-3 se entiende ahora como no recibir avisos por correo, no como no tenerlo.
- **Consecuencia:** el correo no sirve para iniciar sesión. Los correos son datos personales: en una organización los ven el owner y los admins, y cada persona ve el suyo (E1-5). Las cuentas creadas antes del cambio no tienen correo (la columna admite `NULL`); pedírselo queda pendiente. Mientras no haya envío de correos, quien olvida su contraseña la restablece con un código de un solo uso que le hace llegar el owner o un admin de su organización (E1-6).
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

- **Decisión:** el plugin de IA define un puerto de proveedor. Hoy solo existe el adaptador con la API key propia de cada organización. El servicio de IA gestionado por Ceiba será otro adaptador (E14-6).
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

- **Decisión:** cada organización tiene su propio código del equipo, que se genera al fundarla y se guarda legible en la organización. Es único en el servidor y solo vale en el servidor que lo generó, sea autoalojado o el de Ceiba. El owner y los admins de la organización pueden verlo siempre para copiarlo y compartirlo. Tiene 12 símbolos en tres grupos (`K7QM-2XRD-9TFA`), sin letras ni cifras que se confundan, y se acepta escrito en minúsculas, sin guiones o con espacios.
- **Por qué:** «que no entre cualquiera» significa que hace falta el código para registrarse, no que el código sea secreto para quien administra. Si solo se viera una vez, nadie podría unirse después sin regenerarlo. Es una invitación compartida, no una contraseña personal: da acceso a crear una cuenta y entrar en esa organización como `Member`, y se invalida al regenerarlo (E1-8).
- **Consecuencia:** al registrarse se comprueba primero el código y después el nombre de usuario y el correo, para que quien no tiene el código no pueda averiguar qué nombres ni qué correos existen. Si dos organizaciones obtuvieran el mismo código, la base lo rechaza; con 32¹² combinaciones no se reintenta. Limitar los intentos fallidos queda para el adaptador HTTP.
- **Descartado:** guardar solo el hash del código, como decía antes el modelo de datos; y un único código para todo el servidor en `instance_settings`, que se usó hasta D22.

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
- **Restablecer la contraseña (E1-6):** nadie elige la contraseña de otra persona. El owner o un admin de una organización genera, para un miembro de ella, un código de un solo uso (32 bytes aleatorios, el mismo tipo de secreto que un token de sesión, guardado solo como hash en `password_reset`) y se lo hace llegar a la persona, que elige con él su contraseña nueva. Como la cuenta es global y su contraseña vale en todas sus organizaciones, solo se genera si esa persona no pertenece a otra organización y no es owner de ninguna. El código vence a las 24 horas y guarda la versión de credencial de la cuenta: cualquier cambio de contraseña, con ese código o de otra forma, lo invalida. Generarlo no cierra sesiones ni cambia la contraseña, para que un código generado por error no deje fuera a nadie; usarlo cierra todas las sesiones de la cuenta, cada una con su `SessionRevoked`, en el mismo orden que el cambio de contraseña. No se genera un código para una cuenta desactivada. Al usarlo, un código desconocido, usado, vencido, de una cuenta desactivada o de alguien que entretanto pasó a ser owner de una organización recibe la misma respuesta; solo se cierran las sesiones de la versión de contraseña anterior, no las abiertas después por otro uso del código a la vez, y en cuanto la contraseña nueva está guardada el resultado ya no es un error aunque falle marcar el código como usado. Nadie genera un código para sí mismo: cambia su contraseña con la actual. **Pendiente:** enviar el código por correo cuando exista el servicio de correo (E15-1).
- **Despliegue de la versión de credencial:** la migración `0005_credential_version` se aplica al arrancar la versión que la trae, y una versión anterior se niega a arrancar sobre una base con un esquema más nuevo. Por eso, al actualizar un servidor, las instancias antiguas se detienen antes de arrancar la nueva: una instancia antigua que siga en marcha no compara versiones y aceptaría una sesión iniciada con la contraseña anterior. Volver atrás exige restaurar la base de antes de la migración, no solo arrancar el binario anterior. Restaurar una copia también vuelve a abrir las sesiones revocadas después de tomarla y devuelve las contraseñas que las cuentas tenían entonces: después de restaurar hay que revisar las sesiones abiertas, cerrar las que no deban seguir y pedir un cambio de contraseña a las cuentas que la cambiaron después de la copia.
- **Límites conocidos:** una sesión que nació atrasada no sirve, pero aparece como activa en la lista hasta que vence o se cierra. Si dos cambios de la misma cuenta coinciden desde dos sesiones, cada uno revoca la sesión del otro: la contraseña queda cambiada una sola vez y hay que volver a iniciar sesión. Si falla el último paso, la sesión actual deja de servir aunque la contraseña ya cambió. En los dos casos el cambio aceptado responde «vuelve a iniciar sesión» (`PasswordChanged::LogInAgain`), nunca un error: un error significa solo que esta petición no aplicó su cambio. No dice que la contraseña anterior siga sirviendo, porque otra petición pudo cambiarla a la vez; `ChangedMeanwhile` es el único error que dice con seguridad que otra petición la cambió.
- **Pendiente:** que una cuenta desactivada no pueda iniciar sesión ni usar las suyas ya está en los casos de uso, pero la persona no puede desactivar su cuenta hasta E1-10. El límite de intentos fallidos al cambiar la contraseña llega con el adaptador HTTP.

## D22 · Cuentas globales y organizaciones

- **Decisión:** la cuenta (`Account`) es una identidad global en el servidor: nombre de usuario, correo, contraseña y sesiones, sin rol. El trabajo vive en la **organización** (`Organization`), con su nombre, su propio código del equipo y exactamente un `Owner`. Una cuenta pertenece a una organización como **miembro de la organización** (`OrganizationMember`), con rol `Owner`, `Admin` o `Member`. El servidor solo aloja el sistema y no tiene roles en la aplicación. Nada se comparte entre servidores: ni cuentas, ni organizaciones, ni códigos.
- **Roles:**
  - `Owner`: permisos completos y el único que elimina la organización. No se le puede expulsar ni quitar el rol. Solo deja de serlo transfiriendo la propiedad a otro miembro activo, que debe aceptarla; hasta entonces sigue siendo Owner, y después queda como Admin. Hay una transferencia a la vez, vence a los 7 días, el Owner puede cancelarla y el destino rechazarla.
  - `Admin`: gestiona los miembros y todo lo demás de la organización, nombra y quita admins, y expulsa a cualquiera menos al Owner.
  - `Member`: el rol de base.
- **Desactivar y expulsar:** desactivar lo hace la persona con su propia cuenta y vale en todo el servidor; la reactiva con su nombre de usuario y su contraseña. Un Owner no puede desactivarse sin transferir antes la propiedad (E1-10). Expulsar lo hace el owner o un admin con un miembro de su organización: conserva el historial, impide volver a entrar con el código y se revierte readmitiendo (E1-7). El miembro expulsado se conserva, con la fecha de la expulsión, pero no puede hacer nada en la organización: la autorización lo trata como si no perteneciera a ella. Nadie se expulsa a sí mismo. La cuenta no se desactiva ni se cierran sus sesiones, porque es global; solo pierde el acceso a esa organización. El owner y los admins ven a los expulsados en la lista de miembros para poder readmitirlos; los demás miembros no los ven. Quien vuelve, vuelve siempre como Member: si era admin, tiene que volver a nombrarlo alguien (E18-4). Nadie se readmite a sí mismo: como el permiso de quien actúa se comprueba antes de leer al miembro, un admin expulsado justo en medio podría deshacer su propia expulsión con la autoridad que tenía un instante antes. Una organización que expulsó a alguien deja de contar para restablecer su contraseña (E1-6).
- **Regenerar el código del equipo (E1-8):** lo hace el owner o un admin, por ejemplo si el código llegó a quien no debía. El código anterior deja de servir en el acto; nadie sale de la organización. El caso de uso devuelve el código nuevo para compartirlo, y el evento `TeamCodeRegenerated` no lleva ninguno de los dos. La organización lleva una revisión, como el miembro: de dos regeneraciones a la vez solo una se acepta, y la otra recibe «cambió mientras tanto» en lugar de pisar un código que ya se estaba compartiendo. El código anterior deja de servir en el momento de guardar, no solo al validarlo: registrarse con el código guarda la cuenta y el miembro solo si la organización conserva, en la misma transacción, el código con el que se admitió, así que un registro que validó el código anterior y termina después de la regeneración se rechaza como código incorrecto. Al guardar la regeneración se comprueba también, en la misma transacción, que la membresía de quien actúa sigue en la revisión con la que se autorizó y sin expulsar, y que su cuenta sigue activa; si no, recibe «cambió mientras tanto» y al volver a intentarlo se le autoriza de nuevo. Si el código generado coincidiera con el de otra organización (12 símbolos de 32, unos 60 bits), el guardado falla como error de almacenamiento y no cambia nada; no se reintenta. **Despliegue:** la versión que trae E1-8 (migración `0010_organization_revision`) se despliega como la de `0005_credential_version`: las instancias antiguas se detienen, con sus peticiones en curso, antes de arrancar la nueva, porque una instancia anterior registra sin volver a comprobar el código al guardar y aceptaría el código ya regenerado. Volver atrás exige lo mismo: detener la versión nueva antes de arrancar la anterior y, si en el intervalo se regeneró algún código, saber que la versión anterior vuelve a registrar sin esa comprobación.
- **Registro:** cerrado por defecto. La primera persona de un servidor nuevo crea su cuenta y su organización y queda como Owner (E1-1); las demás necesitan el código de alguna organización y entran como Member (E1-2). Quien ya tiene cuenta puede crear su propia organización (E18). «Registro abierto» será un ajuste del servidor: con él encendido, cualquiera crea su cuenta y su organización.
- **Restablecer la contraseña (E1-6):** lo hace el owner o un admin con un miembro de su organización, solo si esa persona no pertenece a otra organización y no es owner de ninguna (D21): la contraseña vale en todas sus organizaciones, y ninguna debe poder quitársela a las demás. La regla del owner se vuelve a comprobar al usar el código: uno generado antes de que la persona fuera owner (por ejemplo, por un admin antes de la conversión `0008_organizations`) ya no sirve.
- **Fuera de los roles:** HTTPS, copias, instalar plug-ins y el servicio de correo son de quien opera el servidor. La API key de IA es de cada organización (D13). En modo local, el usuario local es Owner de su única organización.
- **Cómo se construye:** un miembro solo nace dentro de una organización, por dos métodos de fábrica del dominio: fundar la organización (`Organization::found`, que devuelve la organización, su miembro Owner y los eventos) y entrar con el código (`Organization::admit_with_code`, siempre como Member). Aparte solo existe `restore`, para leer de la base. Admin y Owner no se crean: se llega a ellos por un cambio de rol o por una transferencia. Los permisos están en un único sitio, `OrganizationRole::allows(acción)`; añadir un rol es añadir una variante y su fila de permisos. Cada caso de uso que actúa sobre una organización existente recibe el actor y la organización, y autoriza con el rol del actor en ella; fundar y registrarse con el código no tienen todavía ninguno de los dos. Las reglas sobre el rol de otra persona, como que nadie restablece la contraseña de un Owner, también son métodos de `OrganizationRole`.
- **Persistencia:** el puerto `OrganizationRepository` guarda organizaciones y miembros. Fundar guarda cuenta, organización, miembro, código y eventos en una sola transacción, y de dos fundaciones a la vez en un servidor vacío solo una se acepta. Registrarse con el código guarda la cuenta y el miembro en una sola transacción. Un índice único parcial impide dos Owner en una organización, y el código del equipo es único en el servidor. El miembro y la organización llevan una revisión: un guardado hecho con una copia vieja se rechaza (bloqueo optimista), de lo que dependen las historias de roles y la regeneración del código (E1-8).
- **Por qué:** el modelo anterior daba a un «admin del servidor» poder sobre todas las cuentas. Se quieren varias organizaciones por servidor, también en el servidor en la nube de Ceiba, y que un admin solo administre a las personas dentro de su organización.
- **Datos existentes:** la migración `0008_organizations` convierte un servidor con cuentas en uno con una organización: el admin activo más antiguo queda como Owner (si ninguno estuviera activo, el más antiguo; como esta entrega no permite reactivar cuentas, ese Owner no podrá entrar y habrá que reactivarlo a mano en la base de datos hasta que llegue E1-10), los demás admins como Admin y los usuarios como Member. El código del equipo pasa de `instance_settings` a la organización, y `instance_settings` y `account.server_role` desaparecen. El identificador de la organización convertida es un UUID v7 armado en SQL con la marca de tiempo de `instance_settings.created_at` y el resto aleatorio: es la única excepción a que la aplicación genere los identificadores. Su nombre es «Organización de» seguido del nombre de usuario del Owner. La conversión no inserta eventos: es un cambio de esquema, no un hecho del dominio. Los eventos ya guardados no se tocan, así que los `AccountRegistered` anteriores siguen llevando `server_role`.
- **Descartado:** los roles de servidor (`Admin`, `User`); una estructura por rol; reutilizar el identificador del admin más antiguo para la organización convertida; convertir los datos en Rust entre dos migraciones.
- **Entregas:** la primera rehace E1-1, E1-2, E1-5 y E1-6 con una sola organización por servidor. Después llegan expulsar (E1-7), desactivar la propia cuenta (E1-10) y la épica E18.

## D23 · MVP y reparto de las historias por sprint

- **Decisión:** el MVP es el recorrido completo de un equipo en el servidor desde el navegador: entrar, crear un proyecto, crear tareas y moverlas por un tablero dentro de un sprint. Después llega el modo local. Se reparte en siete sprints, cada uno con su objetivo: S1 cuentas y organización (hecho), S2 proyectos y permisos, S3 servidor y web base, S4 tareas y estados, S5 colaboración y sprints, S6 tablero y backlog, y S7 modo local. El detalle está en la columna «Sprint» de [historias-de-usuario.md](historias-de-usuario.md).
- **Entran:** E1-1 a E1-8, E2-1 (solo con la plantilla Scrum), E2-2, E3-1 a E3-3, E4-1, E4-2 (sin la versión; el campo sprint llega en S5), E4-3, E4-4 (sin menciones), E4-7, E4-8, E5-1, E5-4, E6-1 a E6-3, E6-4 (solo ordenar el backlog), E13-1, E13-3 y E13-5.
- **Por qué:** el núcleo de las historias es todo lo que no es un plug-in, no lo mínimo. Con este corte un equipo ya puede trabajar, y cada sprint deja algo que se puede probar. El servidor va antes que el modo local porque es como trabajará un equipo, y porque el adaptador de SQLite ya existe y pasa la misma batería de contrato (D18). El historial (E4-7) sale barato porque todo cambio ya emite su evento (D12). Los dos idiomas (E13-5) se preparan desde la primera pantalla, porque añadirlos después obliga a revisar todos los textos.
- **Fuera del MVP:** las historias marcadas «—», las demás plantillas, el panel de épicas, las menciones y la épica E19 (registros y errores). Las épicas de plug-ins tampoco entran, pero el kernel mantiene el contrato de plugin para no cerrarles la puerta (E16-1).
- **Antes del S3:** elegir la biblioteca de interfaz y resolver la autorización en la misma transacción. Las dos están en «Sin decidir».
- **Pendiente:** la duración de los sprints.

## D24 · Proyectos dentro de la organización

- **Decisión:** un proyecto pertenece a una organización y su clave es única **dentro de ella**, no en todo el servidor: dos organizaciones pueden tener cada una su proyecto `APP`. La clave tiene de 2 a 10 caracteres, letras `A`–`Z` sin acentos y cifras, y empieza por una letra; se guarda en mayúsculas y sin espacios a los lados, así que `app` es la clave `APP`. Los alias que deje un cambio de clave (D10, E2-4) también serán únicos dentro de la organización. Quien crea el proyecto queda como su `Admin` (E2-1).
- **Quién crea proyectos:** cualquier miembro activo de la organización, sea Owner, Admin o Member (`OrganizationAction::CreateProjects`). El módulo `projects` no importa el dominio de `identity`: pregunta por su puerto `OrganizationAccess`, que la raíz de composición (el servidor y el escritorio, desde S3) implementa con el caso de uso de consulta `CheckOrganizationPermission` de `identity`. Ese caso de uso hace la misma comprobación que todos los de `identity` (`member_allowed_to` y `OrganizationRole::allows`), así que una cuenta desactivada, un miembro expulsado o quien no pertenece a la organización reciben el mismo «no». El permiso se comprueba antes que el nombre y la clave, para que quien no puede crear proyectos no averigüe qué claves existen.
- **Ver mis proyectos y cambiar de uno a otro (E2-2):** se ven los proyectos de una organización de los que uno es miembro, ordenados por clave y con el papel en cada uno; los de otras organizaciones se ven entrando en ellas. Cambiar de proyecto es abrir otro por su clave (escrita en cualquier mezcla de mayúsculas y minúsculas). Que no exista la clave, que no sea válida o que uno no sea miembro del proyecto reciben la misma respuesta, «no se encuentra», para no revelar qué claves existen. Además hace falta poder trabajar en los proyectos de la organización (`OrganizationAction::UseProjects`, que tienen Owner, Admin y Member activos y sin expulsar): quien fue expulsado conserva sus membresías de proyecto, pero no ve ni abre ninguno hasta que lo readmitan. Recordar cuál fue el último proyecto abierto es cosa de la interfaz, no del dominio.
- **Plantilla:** el proyecto guarda la plantilla con la que se creó y el evento `ProjectCreated` la lleva. Cada módulo prepara su parte a partir de ella, porque ninguno importa el dominio de otro: para Scrum, `workflow` crea los estados «Por hacer», «En curso» y «Hecho» (cada uno en su grupo, con «Hecho» como estado hecho por defecto) y un tablero por sprints con una columna por estado (E5-1, S4), e `issues` ofrece épicas, historias, tareas, errores y subtareas (E4-1, S4). Hasta que esos módulos existan, la plantilla es solo el dato guardado; `workflow` también la leerá de los proyectos creados antes de que llegue.
- **Por qué:** con varias organizaciones por servidor (D22), sobre todo en el servidor en la nube de Ceiba, una clave única en todo el servidor dejaría a la primera organización quedarse con `APP` para todas y revelaría qué claves usan las demás. Las referencias externas a una tarea (GitHub, commits inteligentes, filtros) se resuelven siempre dentro de una organización.
- **Consecuencia:** la base tiene un índice único sobre `(organization_id, key)`, y de dos creaciones a la vez con la misma clave en una organización solo se guarda una. Al subir un proyecto local (E2-5) la clave solo choca con las de la organización de destino.
- **Límite conocido:** como en los demás casos de uso que autorizan, el permiso se comprueba antes de guardar y no en la misma transacción (ver «Sin decidir»). Aquí además la comprobación cruza módulos, así que el arreglo de fondo tendrá que hacerse en el adaptador que guarda el proyecto, que comparte la base con `identity`.
- **Descartado:** la clave única en todo el servidor, que decía el dominio; que `projects` lea las tablas de miembros de la organización, que acoplaría los dos módulos; crear ya los estados de la plantilla dentro de `projects`, que adelantaría el módulo `workflow`.

## Sin decidir

- Duración de los sprints (D23).
- Biblioteca de registros para E19 (`tracing` es la propuesta; hay que medir su peso frente al presupuesto de la arquitectura).
- Biblioteca de interfaz (Leptos es la propuesta).
- Gramática del JQL y sus palabras clave en español.
- Alcances de los tokens de API y contrato de la API pública.
- **Autorización en la misma transacción que el cambio.** Hoy cada caso de uso de una organización comprueba el permiso de quien actúa (`member_allowed_to`) y después guarda el cambio, y al guardar solo se comprueba la revisión del miembro afectado, no la de quien actúa. Si a quien actúa le quitan el permiso entre las dos cosas (lo expulsan o le bajan el rol), el cambio se guarda igual con la autoridad que ya no tiene. Hoy el efecto es el mismo que si hubiera actuado un instante antes, y el único caso que deshacía la propia expulsión se cerró prohibiendo readmitirse a sí mismo (E1-7). Arreglo de fondo: que el guardado compruebe, en la misma transacción, que la membresía de quien actúa sigue en la revisión con la que se autorizó. Regenerar el código del equipo (E1-8) ya lo hace (`save_organization` recibe la membresía de quien actúa); falta en los demás casos de uso que autorizan, en `save_member` y en crear un proyecto (E2-1, D24), cuyo permiso viene de otro módulo. Hay que decidirlo antes de exponer la API pública (E1-9, E13-3), cuando estas carreras podrán provocarse desde fuera.
