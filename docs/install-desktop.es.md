[English](install-desktop.md) · Español

# Instalar Ceiba Work en tu computadora

La aplicación de escritorio funciona sin servidor y sin cuenta: tus proyectos se quedan en tu computadora. Es gratis y de código abierto.

> Los instaladores están en [Releases](https://github.com/Jleonel18/Ceiba-Work/releases). Si la versión más nueva no tiene ninguno en su lista de archivos, todavía no se han publicado.

## Por qué tu computadora mostrará un aviso

Apple y Microsoft reconocen al autor de un programa por una firma. La de Apple se paga cada año, y Ceiba todavía no tiene la de ninguno de los dos. Por eso macOS y Windows avisan de que no saben quién la hizo. El aviso no dice que hayan encontrado algo malo: dice que no pueden saberlo.

La aplicación está completa sin esa firma. Lo que sí conviene asegurar es que tienes el instalador auténtico:

- Descárgalo **solo** de [las versiones publicadas del proyecto](https://github.com/Jleonel18/Ceiba-Work/releases).
- Si quieres asegurarte de que llegó entero, [comprueba el archivo](#comprobar-el-archivo-opcional).

Los plugins son otra cosa: los que descarga la aplicación van firmados por Ceiba, y no ejecuta uno que se haya cambiado.

## Qué archivo descargar

En la lista de archivos de la versión más nueva, elige el de tu sistema. `<versión>` es su número, como `0.2.0`.

| Tu computadora                                             | Archivo                               |
| ---------------------------------------------------------- | ------------------------------------- |
| Mac con chip de Apple (M1 o posterior)                     | `Ceiba-Work_<versión>_aarch64.dmg`    |
| Mac con procesador Intel                                   | `Ceiba-Work_<versión>_x64.dmg`        |
| Windows 10 u 11                                            | `Ceiba-Work_<versión>_x64-setup.exe`  |
| Ubuntu 22.04 o posterior, Debian 12 o posterior y derivados | `Ceiba-Work_<versión>_amd64.deb`      |
| Fedora                                                     | `Ceiba-Work-<versión>-1.x86_64.rpm`   |

Para saber qué Mac tienes: menú Apple → **Acerca de este Mac**. Si dice «Chip», es de Apple; si dice «Procesador», es Intel.

Los archivos que empiezan por `ceiba-plugin-` no te hacen falta: la aplicación los descarga sola si eliges esos plugins.

## macOS

1. Abre el archivo `.dmg` y arrastra **Ceiba Work** a la carpeta **Aplicaciones**.
2. Abre Ceiba Work desde Aplicaciones. macOS dice que no ha podido verificarla. Cierra el aviso; no elijas «Trasladar a la papelera».
3. Abre **Ajustes del Sistema → Privacidad y seguridad** (en Latinoamérica, **Configuración del Sistema**) y baja hasta **Seguridad**.
4. Junto al mensaje sobre Ceiba Work, pulsa **Abrir igualmente**. El botón está durante una hora, más o menos, después de intentar abrirla: si no lo ves, repite el paso 2.
5. Confirma, y escribe tu contraseña si te la pide.

Se hace una sola vez: desde entonces se abre como cualquier otra. Apple lo explica en [Abrir apps en la Mac de forma segura](https://support.apple.com/es-lamr/HT202491).

## Windows

1. Abre el archivo `-setup.exe`. Si el navegador dice que no se descarga con frecuencia, elige conservarlo.
2. Si aparece «Windows protegió su PC», pulsa **Más información** y después **Ejecutar de todas formas**.
3. Sigue el instalador. No necesita permisos de administrador.
4. Abre **Ceiba Work** desde el menú Inicio.

**Si no te deja ejecutarlo de ninguna forma,** suele ser una de estas dos cosas:

- **Smart App Control** (Control inteligente de aplicaciones), en algunas computadoras con Windows 11. Bloquea los programas sin firma que no conoce, y [no permite excepciones](https://support.microsoft.com/es-ES/Windows/Security/threat-malware-protection/smart-app-control-frequently-asked-questions). No recomendamos apagarlo solo por Ceiba: protege toda la computadora, y puede que no se pueda volver a encender sin restablecer Windows.
- **Una computadora de tu empresa o escuela,** donde quien la administra decide qué se instala. Pregúntale.

En los dos casos puedes usar Ceiba [desde el navegador](#si-no-puedes-instalarla).

## Linux

Aquí no sale ningún aviso. Abre una terminal en la carpeta del archivo.

En Ubuntu, Debian y derivados:

```bash
sudo apt install ./Ceiba-Work_*_amd64.deb
```

En Fedora:

```bash
sudo dnf install ./Ceiba-Work-*.x86_64.rpm
```

Después abre **Ceiba Work** desde el menú de aplicaciones. Todavía no hay versión para procesadores ARM.

## La primera vez que la abres

Te pregunta para qué la vas a usar, qué plugins quieres, y el nombre de tu organización y el tuyo. No pide correo ni contraseña. Puedes no elegir ningún plugin y añadirlos después, en la página «Plugins».

Solo necesitas conexión para lo que está fuera: descargar un plugin y preguntar a GitHub o a la IA.

## Comprobar el archivo (opcional)

Cada versión publicada tiene un archivo `SHA256SUMS` con un código para cada instalador. Si el código del tuyo es igual, el archivo es exactamente el que se publicó ahí.

En macOS, en la terminal:

```bash
shasum -a 256 ~/Downloads/Ceiba-Work*
```

En Windows, en PowerShell:

```powershell
Get-FileHash $HOME\Downloads\Ceiba-Work*
```

En Linux, con el nombre de tu carpeta de descargas:

```bash
sha256sum ~/Descargas/Ceiba-Work*
```

Da igual si las letras son mayúsculas o minúsculas. Si el código es distinto, no abras el archivo: bórralo y descárgalo otra vez.

## Actualizar

La aplicación no se actualiza sola. Descarga el instalador nuevo e instálalo encima del que tienes: tus proyectos se quedan. Antes de cambiar tus datos, hace una copia ella sola. En macOS y Windows puede volver a salir el aviso.

Si usas los plugins de GitHub o de IA, al abrirse descarga los de la versión nueva.

## Desinstalar

Tus proyectos solo están en tu computadora. Si los quieres conservar, guarda antes una copia en otro sitio: menú **Copias de seguridad → Guardar una copia…**.

- **macOS:** arrastra Ceiba Work de Aplicaciones a la papelera.
- **Windows:** **Configuración → Aplicaciones → Aplicaciones instaladas**, busca Ceiba Work y elige **Desinstalar**. Si marcas la casilla «Eliminar los datos de aplicación», se borran también tus proyectos y sus copias automáticas.
- **Ubuntu y Debian:** `sudo apt remove ceiba-work`
- **Fedora:** `sudo dnf remove ceiba-work`

Salvo con esa casilla de Windows, tus datos se quedan en la computadora, por si la vuelves a instalar. Están en esta carpeta; borrarla borra tus proyectos y sus copias automáticas:

| Sistema | Carpeta                                                 |
| ------- | ------------------------------------------------------- |
| macOS   | `~/Library/Application Support/org.ceibawork.desktop`   |
| Windows | `%APPDATA%\org.ceibawork.desktop`                       |
| Linux   | `~/.local/share/org.ceibawork.desktop`                  |

## Si no puedes instalarla

- **Desde el navegador:** si tu equipo tiene un servidor de Ceiba, solo necesitas su dirección. Para montar uno, mira [Arrancar el servidor](../README.es.md#arrancar-el-servidor).
- **Compílala:** todo el código es público. Los pasos están en [CONTRIBUTING.es.md](../CONTRIBUTING.es.md).

Si algo de esta guía no coincide con lo que ves, [cuéntanoslo](https://github.com/Jleonel18/Ceiba-Work/issues) con el nombre y la versión de tu sistema.
