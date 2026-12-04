# Installing RawZTracker

RawZTracker runs on Windows, macOS and Linux. You can also use it in a
browser, with nothing to install.

Download the file for your system from the
[latest release](https://github.com/Rawz06-Studio/RawZTracker/releases/latest):

| System | File | Updates itself |
| --- | --- | --- |
| Windows 10 and 11 | `RawZTracker-<version>-Windows-setup.exe` | Yes |
| macOS (Apple Silicon and Intel) | `RawZTracker-<version>-macOS.dmg` | Yes |
| Linux, any distribution | `RawZTracker-<version>-Linux.AppImage` | Yes |
| Debian, Ubuntu and derivatives | `RawZTracker-<version>-Linux-Debian-Ubuntu.deb` | No: install each new version by hand |

## Why your system warns you

RawZTracker is free, and its installers are **not signed** with a paid
certificate. Windows and macOS warn you the first time you open an app that is
not signed. The warning only means that the system does not know who published
the app. It does not mean that a problem was found in it.

You approve the app **once**. Updates installed by RawZTracker itself do not
show the warning again.

## Windows

<!-- Screenshots to add in assets/install/: windows-smartscreen.png, windows-run-anyway.png -->

1. Open `RawZTracker-<version>-Windows-setup.exe`.
2. If Windows shows **"Windows protected your PC"**, click **More info**, then
   **Run anyway**.
3. The installer needs no administrator rights: RawZTracker is installed for
   your user only. If WebView2 is missing (rare on Windows 10 and 11), the
   installer downloads it.
4. Open RawZTracker from the Start menu.

To uninstall: **Settings → Apps → Installed apps → RawZTracker → Uninstall**.

## macOS

<!-- Screenshots to add in assets/install/: macos-not-verified.png, macos-open-anyway.png -->

1. Open `RawZTracker-<version>-macOS.dmg` and drag **RawZTracker** into
   **Applications**.
2. Open RawZTracker from **Applications**. macOS says that **Apple could not
   verify** that RawZTracker is free of malware. Click **Done**.
3. Open **System Settings → Privacy & Security**. Near the bottom, next to
   "RawZTracker was blocked", click **Open Anyway**, then confirm with your
   password or Touch ID.
4. RawZTracker opens. Next time, it opens directly.

To uninstall: drag **RawZTracker** from **Applications** to the Trash.

## Linux

### AppImage (any distribution)

1. Make the file executable, from the file manager (**Properties →
   Permissions → Allow executing**) or in a terminal:

   ```bash
   chmod +x RawZTracker-*-Linux.AppImage
   ```

2. Open it. On Ubuntu 22.04 and later, if it does not start, install FUSE 2,
   which AppImages need:

   ```bash
   sudo apt install libfuse2
   ```

To uninstall: delete the file.

### Debian and Ubuntu package

```bash
sudo apt install ./RawZTracker-*-Linux-Debian-Ubuntu.deb
```

RawZTracker then appears with your other applications. This package does not
update itself: install each new version the same way.

To uninstall: `sudo apt remove raw-z-tracker`.

## Where your data is

| What | Where |
| --- | --- |
| Your own packs | `Documents/RawZTracker/packs` (the **Packs** screen opens it) |
| Presets you save | `Documents/RawZTracker/presets` |
| Recent sessions and settings | Windows: `%APPDATA%\fr.rawz06.rawztracker` · macOS: `~/Library/Application Support/fr.rawz06.rawztracker` · Linux: `~/.local/share/fr.rawz06.rawztracker` |

Uninstalling RawZTracker keeps these folders: delete them by hand to remove
everything.
