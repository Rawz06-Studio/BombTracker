# Installing BombTracker

BombTracker runs on Windows, macOS and Linux. You can also use it in a
browser, with nothing to install: open
[bombtracker.rawz06.fr](https://bombtracker.rawz06.fr).

Download the file for your system. These links always give the latest
version; every version is on the
[releases page](https://github.com/Rawz06-Studio/BombTracker/releases).

| System | File | Updates itself |
| --- | --- | --- |
| Windows 10 and 11 | [`BombTracker-Windows-setup.exe`](https://github.com/Rawz06-Studio/BombTracker/releases/latest/download/BombTracker-Windows-setup.exe) | Yes |
| macOS (Apple Silicon and Intel) | [`BombTracker-macOS.dmg`](https://github.com/Rawz06-Studio/BombTracker/releases/latest/download/BombTracker-macOS.dmg) | Yes |
| Linux, any distribution | [`BombTracker-Linux.AppImage`](https://github.com/Rawz06-Studio/BombTracker/releases/latest/download/BombTracker-Linux.AppImage) | Yes |
| Debian, Ubuntu and derivatives | [`BombTracker-Linux-Debian-Ubuntu.deb`](https://github.com/Rawz06-Studio/BombTracker/releases/latest/download/BombTracker-Linux-Debian-Ubuntu.deb) | No: install each new version by hand |

## Why your system warns you

BombTracker is free, and its installers are **not signed** with a paid
certificate. Windows and macOS warn you the first time you open an app that is
not signed. The warning only means that the system does not know who published
the app. It does not mean that a problem was found in it.

You approve the app **once**. Updates installed by BombTracker itself do not
show the warning again.

## Windows

<!-- Screenshots to add in assets/install/: windows-smartscreen.png, windows-run-anyway.png -->

1. Open `BombTracker-Windows-setup.exe`.
2. If Windows shows **"Windows protected your PC"**, click **More info**, then
   **Run anyway**.
3. The installer needs no administrator rights: BombTracker is installed for
   your user only. If WebView2 is missing (rare on Windows 10 and 11), the
   installer downloads it.
4. Open BombTracker from the Start menu.

To uninstall: **Settings → Apps → Installed apps → BombTracker → Uninstall**.

## macOS

<!-- Screenshots to add in assets/install/: macos-not-verified.png, macos-open-anyway.png -->

1. Open `BombTracker-macOS.dmg` and drag **BombTracker** into
   **Applications**.
2. Open BombTracker from **Applications**. macOS says that **Apple could not
   verify** that BombTracker is free of malware. Click **Done**.
3. Open **System Settings → Privacy & Security**. Near the bottom, next to
   "BombTracker was blocked", click **Open Anyway**, then confirm with your
   password or Touch ID.
4. BombTracker opens. Next time, it opens directly.

To uninstall: drag **BombTracker** from **Applications** to the Trash.

## Linux

### AppImage (any distribution)

1. Make the file executable, from the file manager (**Properties →
   Permissions → Allow executing**) or in a terminal:

   ```bash
   chmod +x BombTracker-Linux.AppImage
   ```

2. Open it. On Ubuntu 22.04 and later, if it does not start, install FUSE 2,
   which AppImages need:

   ```bash
   sudo apt install libfuse2
   ```

To uninstall: delete the file.

### Debian and Ubuntu package

```bash
sudo apt install ./BombTracker-Linux-Debian-Ubuntu.deb
```

BombTracker then appears with your other applications. This package does not
update itself: install each new version the same way.

To uninstall: `sudo apt remove raw-z-tracker`.

## Where your data is

| What | Where |
| --- | --- |
| Your own packs | `Documents/BombTracker/packs` (the **Packs** screen opens it) |
| Presets you save | `Documents/BombTracker/presets` |
| Recent sessions and settings | Windows: `%APPDATA%\fr.rawz06.bombtracker` · macOS: `~/Library/Application Support/fr.rawz06.bombtracker` · Linux: `~/.local/share/fr.rawz06.bombtracker` |

Uninstalling BombTracker keeps these folders: delete them by hand to remove
everything.
