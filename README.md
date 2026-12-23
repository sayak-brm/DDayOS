# <img src="brand/icon.svg" width="36" alt=""> DDayOS

An offline toolkit on a 32 GB USB stick: Wikipedia's top articles, medical and survival documents, maps, emergency cards, a local AI chat, and a sandbox that runs the C programs it writes.

- **Plugged in:** open it on a running Windows or Linux PC. Nothing is installed.
- **Booted:** start a PC from it into a small Debian desktop with the same files, everyday programs, compilers and disk recovery tools. Secure Boot stays on.

**Status: early.** It works on Windows 11 and Linux and boots in virtual machines. It has not been booted on a real PC yet, and the macOS programs have never been run. See [MEASUREMENTS.md](MEASUREMENTS.md) for what was tested and [SPEC.md](SPEC.md) for the design.

> The chat can be wrong. Check medical and safety answers in the documents. This is not a replacement for emergency services.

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

   `test` boots the image in a virtual machine and must end without a FAIL line.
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

Sticks hold up to 7.5% less than the label says, so `build.py image` makes an image of 92.5% of it: 29.6 GB for a 32 GB stick. `--stick lite` (14.8 GB) and `--stick full` (59.2 GB) set the other sizes. They change only the size, not what goes in: for lite you must leave out models and documents yourself. The builder stops if the contents would leave less than 2 GiB free. A wizard that does all this is planned: [WIZARD-PLAN.md](WIZARD-PLAN.md).

## Without booting: just the folder

If you only want to use it on running PCs, skip `live`, `image` and `test`. Run `host`, `maps` and `folder`, then copy the folder onto a stick that is already exFAT:

- Windows: `powershell -NoProfile -ExecutionPolicy Bypass -File tools\copy-to-stick.ps1 -Drive X` to look, then the same with `-Copy`.
  `tools\format-stick.ps1` erases a stick and makes it exFAT.
- Linux: `sh tools/copy-to-stick.sh work/folder /path/of/the/stick`

## Macs (optional, untested)

`build.py all` does **not** build the main DDayOS program for macOS. Without it, a Mac starts the simple version: the library, plus the chat program's own page on Apple silicon. There is no model choice, library search in chat, remote service, key vault or sandbox.

To include it, run this after `host` and before `folder`, then make the folder and image again:

```sh
python3 build.py host-mac
```

It is optional because nobody has run it on a Mac yet. If you do, please open an issue and say what happened.

## Boot from it

Pick the USB stick in the PC's boot menu, often F12, F11, F9 or Esc right after switching on.

- If the PC refuses it, turn on **"Allow Microsoft 3rd-party UEFI CA"** in the firmware settings. Secure Boot can stay on.
- PCs without UEFI (roughly before 2012) and Apple silicon Macs cannot boot it.
- Internal disks are never mounted by themselves. Nothing is saved unless you set up the encrypted saved area and pick it in the boot menu.

## If something is blocked on Windows

- **SmartScreen:** the programs are not signed. Choose *More info*, then *Run anyway*, if you built the stick yourself.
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
| `host/` | The `ddayos` program (Rust): interface, model choice, document search, remote services, key vault, sandbox |
| `guides/` | Emergency cards, radio, checklists, supplies, psychological first aid, phrasebook and quick references |
| `stick/` | Start scripts and licence texts that go on the stick |
| `brand/` | The DDayOS mark and wordmark, and the script that draws them |
| `image/` | The bootable Debian system, the image builder and its boot tests |
| `tools/` | Folder and map builders, stick writers, integrity tools |
| `tests/` | Sandbox probes, interface, driver fault, model and recovery tests |

## Licence

Our own code and texts: [MIT](LICENSE). Everything the scripts download keeps its own licence: [THIRD-PARTY.md](THIRD-PARTY.md).
**Do not hand out finished sticks or images before reading it.** DDayOS is based on Debian but is not Debian and is not endorsed by it.
