**Make a stick:** download the wizard for your system, start it, and follow the steps. You need a USB stick of 16 GB or more. Everything on it is erased.

| System | File |
|---|---|
| Windows 10 and 11 | `DDayOS-Wizard-windows-x64-setup.exe`, or `…-portable.exe` without installing |
| Linux | `DDayOS-Wizard-linux-x86_64.AppImage` (make it executable first), or the `.deb` for Debian and Ubuntu |
| macOS | `DDayOS-Wizard-macos-universal.dmg`. **Nobody has tried it on a real Mac yet** |

The programs are not signed with a paid certificate. Windows shows a blue box: *More info*, then *Run anyway*. On a Mac, allow it under *Privacy & Security*.

The other files are fetched by the wizard itself. It checks them against `release.json`, which the project signs. `SOURCES.md` says where to get the source code of the free programs inside.
