# <img src="brand/icon.svg" width="36" alt=""> DDayOS

An offline toolkit on a 32 GB USB stick: Wikipedia's top articles, medical and survival documents, maps, emergency cards, and a local AI chat that also makes small tools for you: a timer, a calculator, a checklist.

- **Plugged in:** open it on a running Windows or Linux PC. Nothing is installed.
- **Booted:** start a PC from it into a small Debian desktop with the same files, everyday programs, compilers and disk recovery tools. Secure Boot stays on.

![The chat answers from the emergency cards and the library](docs/screenshots/chat.webp)

**Status: early.** It works on Windows 11 and Linux and boots in virtual machines. It has not been booted on a real PC yet, and nothing has been run on a Mac. See [MEASUREMENTS.md](MEASUREMENTS.md) for what was tested and [SPEC.md](SPEC.md) for the design.

> The chat can be wrong. Check medical and safety answers on the emergency cards or in the documents. This is not a replacement for emergency services.

| | |
|---|---|
| ![Map with streets, parks and hospitals](docs/screenshots/map.webp) **Maps** of the world, and street maps of the countries you choose | ![Emergency cards](docs/screenshots/cards.webp) **Emergency pages** that open without starting anything |
| ![Boot menu](docs/screenshots/boot-grub.webp) **Boot menu**, with Secure Boot on | ![Desktop](docs/screenshots/desktop.webp) **Desktop** with everyday programs, compilers and rescue tools |

On a narrow window or a small screen:

<img src="docs/screenshots/chat-phone.webp" width="24%" alt="Chat, narrow"> <img src="docs/screenshots/map-phone.webp" width="24%" alt="Map, narrow"> <img src="docs/screenshots/cards-phone.webp" width="24%" alt="Cards, narrow"> <img src="docs/screenshots/emergency-phone.webp" width="24%" alt="Emergency pages, narrow">

## Widgets

![A widget in the chat](docs/screenshots/widget.webp)

Ask for a tool ("I need a 5 minute egg timer") and the model writes it. It appears in the chat and works at once. Ask for changes ("make it start at 10") in the same way.

- **Save** puts it into your library, under *Widgets*. On a running PC that is the folder `my-files/widgets` on the stick, **not encrypted**. In the booted system it is the encrypted saved area, if you set one up and started with it. Otherwise it is gone when you switch off, so use **Download**, and open the file again under *Widgets*.
- **It can be wrong**, like every answer of the model. Check results that matter.
- **It is locked in.** A widget has no internet, and cannot read the chat, your keys, or your files unless you give it one. A hostile one can catch [a few letters](SPEC.md#8-widgets) of a question you type, or more on a touch screen. **Stop** works at any time in Chrome and in the booted system. In Safari a widget that hangs can freeze the chat too: close the tab then.
- **Repairs:** when a new widget fails at once, the local model repairs it by itself. A remote service gets the error only after you press **Repair**, and you see the text first. The green border and the line above it are drawn by DDayOS. Never type a passphrase or key inside that border. What the lock can and cannot do: [SPEC.md, section 8](SPEC.md#8-widgets).

You never have to choose a mode. The model decides by itself whether to answer, search the library, show an emergency card or a place on the map, or make a widget.

## Make a stick with the wizard

![The wizard: what goes on the stick](docs/screenshots/wizard-contents.webp)

Get it from the [releases page](https://github.com/sayak-brm/DDayOS/releases). **There is no release yet**; until then, build the stick yourself as described below.

1. Start the wizard and choose your stick. Only USB sticks are offered, never a hard disk or the drive of the running system.
2. Pick a preset: **lite** for 16 GB, **standard** for 32 GB, **full** for 64 GB and more. Then change what you like: models, documents, countries. A bar shows what still fits.
3. Confirm with the last 4 characters of the stick's serial number. **Everything on the stick is erased.**
4. It downloads straight onto the stick, reads everything back, and can go on after a break.

It needs about 3 GB of free space and no Docker. Windows 10 and 11, Linux, and macOS (never tried on a real Mac). It only uses a list of files that the project has signed.

If Windows stops it with **Controlled folder access**, the wizard says so before it changes anything, and tells you what you can choose. It never changes security settings itself.

## Boot menu: GRUB or Limine

| PC | GRUB (default) | Limine |
|---|---|---|
| UEFI, Secure Boot on | starts, GRUB menu | starts, but with the **GRUB menu** |
| UEFI, Secure Boot off | starts, GRUB menu | starts, Limine menu |
| Old PC without UEFI (before about 2012) | **does not start** | starts, Limine menu |

What is checked when the PC starts:

| | Secure Boot on (always GRUB) | Secure Boot off, GRUB | Limine |
|---|---|---|---|
| Boot loader and kernel come from Debian | yes, by signature | no | no |
| Kernel and start file are undamaged | kernel only | no | yes, by checksum. This finds damage, not someone who changes the stick on purpose |
| The DDayOS system file | no | no | no |

Limine has no signature that PCs with Secure Boot accept. So a stick with Limine still begins with Debian's signed loader, which hands over to Limine only when Secure Boot is off.
**Do not switch Secure Boot off just for the menu.** Windows with BitLocker may then ask for the recovery key.

<img src="docs/screenshots/boot-limine.webp" width="49%" alt="Limine boot menu"> <img src="docs/screenshots/wizard-limine.webp" width="49%" alt="The wizard explains Limine before you choose it">

# Build it yourself

This repository holds scripts, not a finished stick. They download every part from its publisher and check it against [manifest.lock](manifest.lock).

## What you need

| | |
|---|---|
| USB stick | 32 GB or more, USB 3, at least 100 MB/s reading. **It will be erased** |
| Building PC | Windows 10/11, Linux or macOS, about 90 GB free (22 of them for Docker while the image is made), a good internet connection (about 20 GB of downloads, and up to 8 GB for a large country's map) |
| Software | [Python](https://www.python.org/downloads/) 3.9+, [Git](https://git-scm.com/), and [Docker Desktop](https://docs.docker.com/desktop/) (Windows, macOS) or [Docker Engine](https://docs.docker.com/engine/install/) (Linux) |
| PC that uses it | 64-bit Intel or AMD. 8 GB of memory for the small chat model, 16 GB for the large one |

## Make a stick on Windows

Use Windows PowerShell.

1. Get the scripts and build. This takes one to several hours, mostly downloading. It can be stopped and started again.
   ```powershell
   git clone https://github.com/sayak-brm/DDayOS.git
   cd DDayOS
   python build.py host
   python build.py maps --region india
   python build.py folder
   python build.py live
   python build.py image
   python build.py test
   ```
   For the map, put in your own country: `python build.py maps --region list` shows all 257 with their sizes. Repeat `--region` for more than one, or leave it out for the world overview only. `--region "Alps=5.9,45.5,13.5,47.9"` takes any box (west, south, east, north).

   One document, FEMA's disaster guide, may refuse to download. The script then tells you how to save it with a browser, and goes on without it.

   `test` looks into the image, boots it in a virtual machine and must end without a FAIL line. `python build.py check` does only the first part, in a few minutes.
2. Plug in the stick and note its **number** and **serial number**:
   ```powershell
   Get-Disk | Where-Object BusType -eq USB | Format-Table Number, FriendlyName, SerialNumber, Size
   ```
3. Open PowerShell **as administrator** in the DDayOS folder and write the image. Put in your own number and serial:
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\write-image.ps1 -Image work\image\ddayos.img -DiskNumber 9 -Serial YOUR-SERIAL
   ```
   It refuses system disks, non-USB and non-removable drives, shows what is on the stick, asks you to type the serial number, writes, and reads everything back.
4. Eject the stick and plug it in again. Open `START-HERE.html` on it, or restart the PC and boot from the stick.

## Make a stick on Linux

1. Build:
   ```sh
   git clone https://github.com/sayak-brm/DDayOS.git
   cd DDayOS
   python3 build.py all --region india
   ```
   Put in your own country, or leave `--region` out. Your user must be allowed to use Docker. The boot test needs `/dev/kvm`.
2. Find the stick and its serial number:
   ```sh
   lsblk -dpo NAME,SIZE,MODEL,SERIAL,TRAN,RM
   ```
3. Write it. Put in your own drive and serial:
   ```sh
   sudo sh tools/write-image.sh work/image/ddayos.img /dev/sdX YOUR-SERIAL
   ```

## Stick size

Sticks hold up to 7.5% less than the label says, so `build.py image` makes an image of 92.5% of it: 29.6 GB for a 32 GB stick. `--stick lite` (14.8 GB) and `--stick full` (59.2 GB) set the other sizes. They also choose the contents, from [presets.json](presets.json): give the same `--stick` to `folder` and `image`. The builder stops if less than 2 GiB would stay free. `--menu limine` chooses the other boot menu.

## Without booting: just the folder

If you only want to use it on running PCs, skip `live`, `image` and `test`. Run `host`, `maps` and `folder`, then copy the folder onto a stick that is already exFAT:

- Windows: `powershell -NoProfile -ExecutionPolicy Bypass -File tools\copy-to-stick.ps1 -Drive X` to look, then the same with `-Copy`.
  `tools\format-stick.ps1` erases a stick and makes it exFAT.
- Linux: `sh tools/copy-to-stick.sh work/folder /path/of/the/stick`

## Macs (optional, untested)

`build.py all` does **not** build the main DDayOS program for macOS. Without it, a Mac starts the simple version: the library, plus the chat program's own page on Apple silicon. There is no model choice, library search in chat, remote service, key vault or widgets.

To include it, run this after `host` and before `folder`, then make the folder and image again:

```sh
python3 build.py host-mac
```

It is optional because nobody has run it on a Mac yet. If you do, please open an issue and say what happened.

## Boot from it

Pick the USB stick in the PC's boot menu, often F12, F11, F9 or Esc right after switching on.

- See [above](#boot-menu-grub-or-limine) for GRUB and Limine.
- If a newer PC refuses it, turn on **"Allow Microsoft 3rd-party UEFI CA"** in the firmware settings. Secure Boot can stay on.
- If an older PC says **"Invalid signature detected"**, see [below](#an-older-pc-says-invalid-signature-detected).
- The **memory test** in the menu starts only with Secure Boot off: the test program has no signature that PCs accept. With Secure Boot on, its entry says so.
- PCs without UEFI (roughly before 2012) need the Limine menu. Apple silicon Macs cannot boot it.
- Internal disks are never mounted by themselves. Nothing is saved unless you set up the encrypted saved area and pick it in the boot menu.

### An older PC says "Invalid signature detected"

Some PCs from about 2013 to 2018 cannot read a start file that carries two signatures. The stick holds a second one with a single signature, also made by Debian. Secure Boot stays on. This has not been tried on such a PC yet.

1. Look in the PC's boot menu or firmware settings for **Boot from file** or **Add boot option**. Choose the small partition of the stick (`DDAYBOOT`), then `EFI`, `old-pc`, `bootx64.efi`.
2. If there is no such choice, make it the normal start file. On any Linux PC with the stick plugged in:
   ```sh
   sudo mount /dev/disk/by-partlabel/ddayos-boot /mnt
   sudo cp /mnt/EFI/boot/bootx64.efi /mnt/EFI/boot/two-signatures.efi
   sudo cp /mnt/EFI/old-pc/bootx64.efi /mnt/EFI/boot/bootx64.efi
   sudo umount /mnt
   ```
   The stick then still starts on most PCs, but not on new ones that only trust Microsoft's certificate of 2023. To go back, copy `two-signatures.efi` over `bootx64.efi`.
   A check of the stick will report that this file was changed.

## If something is blocked on Windows

- **SmartScreen:** the programs are not signed. Choose *More info*, then *Run anyway*, if you built the stick yourself.
- **Controlled folder access** (Windows Security, ransomware protection) can forbid writing to the stick. `write-image.ps1` finds out before it changes anything and says what you can do. It never changes the setting.
- **Microsoft Defender** can have a rule against unsigned programs from USB. The documents still work. Do not work around this on a PC that is not yours.

## Try it in a virtual machine

- Automatic: `python build.py test`
- By hand, on Windows Pro with Hyper-V. The first command needs about 20 GB more space. Run the second one as administrator:
  ```powershell
  python tools\make_vhdx.py work\image\ddayos.img work\image\ddayos.vhdx
  powershell -NoProfile -ExecutionPolicy Bypass -File tools\try-in-vm.ps1 -Disk work\image\ddayos.vhdx
  ```
  The same command with `-Remove` deletes the virtual machine again.

## In this repository

| | |
|---|---|
| `build.py` | Runs every build step |
| `manifest.lock` | Every download: address, version, size, SHA-256, licence |
| `wizard/` | The wizard (Rust and Tauri): `core/` does the work, `app/` is the window. [RELEASING.md](RELEASING.md) says how the owner makes a release |
| `presets.json` | What lite, standard and full contain, and the names shown in the wizard |
| `host/` | The `ddayos` program (Rust): interface, model choice, document search, remote services, key vault, widgets |
| `guides/` | Emergency cards, radio, checklists, supplies, psychological first aid, phrasebook and quick references |
| `stick/` | Start scripts and licence texts that go on the stick |
| `brand/` | The DDayOS mark and wordmark, and the script that draws them |
| `image/` | The bootable Debian system, the image builder and its boot tests. `snapshot-date` is the day of Debian it is built from; `tools/snapshot_date.py newest` moves it |
| `tools/` | Folder and map builders, stick writers, integrity tools |
| `tests/` | Attacks on widgets, interface, driver fault, model and recovery tests |
| [docs/TESTING-REAL-PCS.md](docs/TESTING-REAL-PCS.md) | How to try the stick on real PCs and bring back a report. Needs no programming |

## Licence

Our own code and texts: [MIT](LICENSE). Everything the scripts download keeps its own licence: [THIRD-PARTY.md](THIRD-PARTY.md).
**Do not hand out finished sticks or images before reading it.** DDayOS is based on Debian but is not Debian, is not affiliated with it and is not endorsed by it. Debian is a registered trademark owned by Software in the Public Interest, Inc.
