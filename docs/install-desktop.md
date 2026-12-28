English · [Español](install-desktop.es.md)

# Install Ceiba Work on your computer

The desktop application works without a server and without an account: your projects stay in your computer. It is free and open source.

> The installers are in [Releases](https://github.com/Jleonel18/Ceiba-Work/releases). If the newest one has none in its list of files, they are not published yet.

## Why your computer will show a warning

Apple and Microsoft recognize the author of a program by a signature. Apple's costs money every year, and Ceiba does not have one from either yet. That is why macOS and Windows warn that they do not know who made it. The warning does not say that they found something bad: it says that they cannot tell.

The application is complete without that signature. What you should make sure of is that you have the real installer:

- Download it **only** from [the releases of the project](https://github.com/Jleonel18/Ceiba-Work/releases).
- If you want to be sure that it arrived whole, [check the file](#check-the-file-optional).

The plugins are another matter: the ones that the application downloads are signed by Ceiba, and it does not run one that has been changed.

## Which file to download

In the list of files of the newest release, choose the one of your system. `<version>` is its number, such as `0.2.0`.

| Your computer                                                   | File                                  |
| --------------------------------------------------------------- | ------------------------------------- |
| Mac with an Apple chip (M1 or later)                            | `Ceiba-Work_<version>_aarch64.dmg`    |
| Mac with an Intel processor                                     | `Ceiba-Work_<version>_x64.dmg`        |
| Windows 10 or 11                                                | `Ceiba-Work_<version>_x64-setup.exe`  |
| Ubuntu 22.04 or later, Debian 12 or later, and those from them  | `Ceiba-Work_<version>_amd64.deb`      |
| Fedora                                                          | `Ceiba-Work-<version>-1.x86_64.rpm`   |

To know which Mac you have: Apple menu → **About This Mac**. If it says «Chip», it is an Apple one; if it says «Processor», an Intel one.

You do not need the files that start with `ceiba-plugin-`: the application downloads them by itself if you choose those plugins.

## macOS

1. Open the `.dmg` file and drag **Ceiba Work** to the **Applications** folder.
2. Open Ceiba Work from Applications. macOS says that it could not verify it. Close the warning; do not choose «Move to Trash».
3. Open **System Settings → Privacy & Security** and go down to **Security**.
4. Next to the message about Ceiba Work, press **Open Anyway**. The button is there for about an hour after trying to open it: if you do not see it, repeat step 2.
5. Confirm, and type your password if it asks for it.

It is done only once: from then on it opens like any other. Apple explains it in [its guide of the Mac](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unidentified-developer-mh40616/mac).

## Windows

1. Open the `-setup.exe` file. If the browser says that it is not downloaded often, choose to keep it.
2. If «Windows protected your PC» appears, press **More info** and then **Run anyway**.
3. Follow the installer. It does not need administrator rights.
4. Open **Ceiba Work** from the Start menu.

**If it does not let you run it anyway,** it is usually one of these two:

- **Smart App Control,** in some computers with Windows 11. It blocks programs without a signature that it does not know, and [it does not allow exceptions](https://support.microsoft.com/windows/smart-app-control-faq-285ea03d-fa88-4d56-882e-6698afdb7003). We do not recommend turning it off only for Ceiba: it protects the whole computer, and it may not be possible to turn it on again without resetting Windows.
- **A computer of your company or school,** where whoever manages it decides what is installed. Ask them.

In both cases you can use Ceiba [from the browser](#if-you-cannot-install-it).

## Linux

There is no warning here. Open a terminal in the folder of the file.

On Ubuntu, Debian and those from them:

```bash
sudo apt install ./Ceiba-Work_*_amd64.deb
```

On Fedora:

```bash
sudo dnf install ./Ceiba-Work-*.x86_64.rpm
```

Then open **Ceiba Work** from the menu of applications. There is no version for ARM processors yet.

## The first time you open it

It asks what you are going to use it for, which plugins you want, and the names of your organization and yours. It does not ask for an email or a password. You can choose no plugin and add them later, on the page «Plugins».

You only need a connection for what is outside: to download a plugin and to ask GitHub or the AI.

## Check the file (optional)

Each release has a file `SHA256SUMS` with a code for each installer. If the code of yours is the same, the file is exactly the one published there.

On macOS, in the terminal:

```bash
shasum -a 256 ~/Downloads/Ceiba-Work*
```

On Windows, in PowerShell:

```powershell
Get-FileHash $HOME\Downloads\Ceiba-Work*
```

On Linux:

```bash
sha256sum ~/Downloads/Ceiba-Work*
```

Uppercase and lowercase letters are the same. If the code is different, do not open the file: delete it and download it again.

## Update

The application does not update by itself. Download the new installer and install it over the one you have: your projects stay. Before changing your data, it makes a backup by itself. On macOS and Windows the warning may appear again.

If you use the GitHub or AI plugins, it downloads the ones of the new version when it opens.

## Uninstall

Your projects are only in your computer. If you want to keep them, first save a backup in another place: menu **Backups → Save a backup…**.

- **macOS:** drag Ceiba Work from Applications to the Trash.
- **Windows:** **Settings → Apps → Installed apps**, find Ceiba Work and choose **Uninstall**. If you tick the box «Delete the application data», your projects and their automatic backups are deleted too.
- **Ubuntu and Debian:** `sudo apt remove ceiba-work`
- **Fedora:** `sudo dnf remove ceiba-work`

Except with that box of Windows, your data stays in the computer, in case you install it again. It is in this folder; deleting it deletes your projects and their automatic backups:

| System  | Folder                                                  |
| ------- | ------------------------------------------------------- |
| macOS   | `~/Library/Application Support/org.ceibawork.desktop`   |
| Windows | `%APPDATA%\org.ceibawork.desktop`                       |
| Linux   | `~/.local/share/org.ceibawork.desktop`                  |

## If you cannot install it

- **From the browser:** if your team has a Ceiba server, you only need its address. To set one up, see [Running the server](../README.md#running-the-server).
- **Compile it yourself:** all the code is public. The steps are in [CONTRIBUTING.md](../CONTRIBUTING.md).

If something in this guide does not match what you see, [tell us](https://github.com/Jleonel18/Ceiba-Work/issues) with the name and version of your system.
