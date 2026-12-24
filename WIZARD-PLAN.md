# DDayOS stick wizard: plan

Status: **version 1 is built** (`wizard/`), not released. This page is the plan it follows. Where it turned out differently:

- The wizard writes the exFAT partition itself instead of asking the system to format it. So all three systems make the same stick, no drive letter or mounting is involved, and everything can be tested on an ordinary file.
- The helper with administrator rights only reads and writes blocks on one checked stick. Laying out, downloading and checking happen without rights.
- A macOS program is built as well. It was only compiled, never run.
- The boot menu can be chosen: GRUB (default) or Limine, with a warning.
- An existing stick can be updated and checked (`wizard/core/src/update.rs`, `check.rs`, and `ddayos-stick look`, `check`, `update`). Files are changed through the mounted folder without administrator rights; only the boot partition goes through the helper, which then reaches nothing else. Tested on folders and image files, not yet on a real stick.
- Also added after version 1: the screens for updating and checking, drawing a map area (mouse, touch or keyboard), saving a selection as a file, and naming what can go when it is too much. **The window of these was only tested with made-up sticks, plans and reports** (`tests/wizard/ui.py`, in Chrome). No real stick was updated or checked through the window, and it was not opened in WebView2 or WebKitGTK.
- An update leaves maps, the boot menu and the encrypted area as they are. To change those, make the stick again.
- An area cannot cross the 180 degree line: the window refuses it and says to add two. Splitting it by itself would turn a mistyped west and east into a map of nearly the whole world.

Sizes are measured (24 December 2026) unless marked *estimate*. GB is 10^9 bytes, as on a stick's label.

## 1. Recommendation in short

- A desktop program for Windows and Linux. Pick a stick, pick a preset, change what you like, watch the size, write.
- **No Docker for normal users.** The project publishes one signed base pack: the boot system and the programs. The wizard adds the chosen content straight onto the stick.
- Free space needed on the PC: about 3 GB instead of about 85 GB. Content is downloaded onto the stick itself.
- Three presets: lite (16 GB), standard (32 GB), full (64 GB or more). Each plans for **92.5% of the label**, because sticks hold less than they say. The wizard then reads the real size and uses that.
- `build.py` stays for developers. Both read the same content list, `manifest.lock`.

## 2. Presets

| GB | Lite, 16 | Standard, 32 | Full, 64 |
|---|---|---|---|
| Label x 0.925 | **14.8** | **29.6** | **59.2** |
| Boot system | 2.4 | 2.7 | 2.7 |
| Encrypted saved area | 1.1 | 2.1 | 8.6 |
| Left for content and files | 11.3 | 24.8 | 47.9 |
| Chat models | 0.7: LFM2.5-1.2B | 11.9: Qwen3.5-4B and Inkling-2-Mini | 12.6: all three |
| Encyclopedia | 3.5: top articles | 3.5: top articles | 23.3: top 1 million articles |
| Medicine | 1.1 | 1.1 | 1.9, with pictures |
| Disaster, water, food, knots, how-to guides | 1.5 | 1.5 | 3.1: adds gardening, appropriate technology, ham radio |
| Linux and security | 0.1 | 1.4: adds Unix questions and answers | 1.4 |
| Manuals of the installed languages | 0.1 | 0.1 | 0.1 |
| World map, zoom 8 | 0.6 | 0.6 | 0.6 |
| Region map | 0.9 for a country like India at zoom 13 (*estimate*) | 1.9 for India at zoom 14 | 1.9 for India at zoom 14 |
| Programs, emergency pages, map viewer | 0.2 | 0.2 | 0.2 |
| **Content** | **8.7** | **22.2** | **45.1** |
| **Free for the user** | **2.6** | **2.6** | **2.8** |

At least 2 GB stays free in every preset. Regions differ a lot, so the wizard must always show the live total.

### Which model for lite

Tested here with `tests/host/doc_questions.py`: 20 questions, and the answer must contain the key fact. Same program, on a graphics card. One run each, so a difference of one or two means nothing.

| Model | File, GB | Library and emergency cards | Emergency cards only |
|---|---|---|---|
| **LFM2.5-1.2B-Instruct Q4_K_M** | 0.73 | 17 | 19 |
| Qwen3.5-0.8B Q8_0 | 0.81 | 17 | 15 |
| Qwen3.5-2B Q4_K_M | 1.28 | 17 | 19 |
| MiniCPM5-1B Q4_K_M | 0.69 | 11, before the cards existed | 8, before the cards existed |
| Granite-4.0-1b Q4_K_M | 1.02 | Unusable: only garbled text with our llama.cpp build on this card | |
| Qwen3.5-4B, in standard, for comparison | 2.74 | 18 | 19 |

- **Pick LFM2.5-1.2B-Instruct.** As good as a model almost twice its size, and by far the fastest here. What it still gets wrong is programming detail, not first aid.
- **A 1B model must not answer from memory in an emergency.** Before the emergency cards were added, it was asked how much bleach makes a gallon of water safe, and said one cup. The right dose is 8 drops. Now the matching card is always put in front of the model, also while the library is starting or switched off, and all three tested models answered the water, burn, bleeding and dehydration questions correctly.
- Licence: LFM Open License 1.0. Free to use and share, but companies with 10 million dollars or more in yearly revenue need their own agreement. Qwen3.5-0.8B (Apache 2.0) is the choice if that is a problem.

## 3. Screens

1. **Welcome.** What it does, what it needs, and that the stick will be erased. Choices: make a stick, update a stick, check a stick.
2. **Stick.** Only removable USB drives, with name, real size, serial number and what is on them now. Refreshes when one is plugged in. Slow (USB 2) and too-small sticks are marked.
3. **Preset.** Lite, standard and full, as three rows with contents and what each needs from a PC (memory). The largest that fits is picked beforehand.
4. **Contents.** One page with groups that open: chat models, map regions, library, emergency material, language manuals, saved area.
   - A bar at the bottom always shows used, free and too much, against the real stick.
   - Each item shows its size, licence and source. Items without a clear licence say “for private use, do not pass on”.
   - Maps: a searchable country list with sizes, a detail setting (zoom 12, 13 or 14) and a box drawn on a small world map.
   - Language manuals follow the languages in the boot system. They cannot be picked for a language that is not there.
   - Over the limit: Next is off, and the wizard names the largest optional items and what removing each one frees.
5. **Check and erase.** Everything that will happen, the download size and an estimated time. The user types the last 4 characters of the stick's serial number.
6. **Progress.** Steps, speed, time left. Pause, and go on after a crash or a pulled network cable.
7. **Done.** The check result, how to start it on Windows, Linux and Mac, how to boot from it, and a button to eject. The selection can be saved as a file to make a second stick.

Works by keyboard and screen reader, dark by default, in the DDayOS look.

## 4. Where it runs, and the toolkit

| | Windows 10/11 x64 | Linux x64 | macOS |
|---|---|---|---|
| Version 1 | yes | yes | no: no Mac here to test on |

**Toolkit: Tauri 2 (Rust and a web page).** It reuses the DDayOS design, fonts and page code, and the Rust parts for downloading and checksums. The program stays small. On Windows it uses WebView2, which Windows 11 has. On Linux it needs WebKitGTK, so ship an AppImage.

Looked at and not chosen: egui (small, but the design would be built twice), Qt (large, more licence work), Electron (over 100 MB), PowerShell or Python windows (weak on one system or the other).

**Two programs.** The window runs without administrator rights. A small helper does the disk work and is the only part that asks for them. It accepts a short, fixed list of commands, and repeats every safety check itself. What the person agrees to (erase the whole stick, or only the boot partition; which drive, serial number and size) stands on its command line and cannot be changed afterwards. The two prove themselves to each other before anything is opened; how, and what this cannot stop, is at the top of `wizard/core/src/helper.rs`.

## 5. What the building PC needs

| | Today, `build.py` | Wizard |
|---|---|---|
| Docker, Python | yes | no |
| Free space | about 85 GB | about 3 GB, or the content size as well with “keep downloads for the next stick” |
| Administrator | only to write | only to write |
| Download, standard | about 22 GB | about 24 GB |

How the stick is made:

1. Download the **base pack** (about 2 GB): the boot partition as an image, the programs for all systems, and the signed content list.
2. Check its signature, then its hash.
3. Make the three partitions. Write the boot partition from the image.
4. Let the operating system format the data partition as exFAT.
5. Download each item straight onto the stick, and check it.
6. Read every file back from the stick and compare. Only then say it is done.

What this needs from the project: a build of the base pack for each release, a signing key, and a place to host it. GitHub releases allow files up to 2 GiB, so the pack is split. The pack contains GPL programs, so each release must also point to the matching Debian sources (a dated snapshot.debian.org address).

## 6. Downloads

- Every item has a fixed address, size and SHA-256 in `manifest.lock`. A wrong hash stops that item, never a silent retry with something else.
- **The signed list** (`release::load`): first `keys.json`, which exists only after a change of the signing key and must be signed with the backup key. Only a clear “not found” counts as none; a wrong one or no answer stops the wizard, and the old key is not tried. Then `release.json`, signed with the key found this way. Its number must not be lower than the wizard's own or the highest one used on this PC. Older than a year is only said.
- **What the PC remembers** (`seen.rs`) lies in two copies with checksums in the settings folder. If both are damaged the wizard says so and goes on with what is built in, as refusing would lock people out because of a disk error. The stick keeps the number and the key in `manifest.json`, and an update compares them.
- Resume with HTTP ranges. Several items at once, with a limit so a slow stick is not swamped.
- Kiwix removes old files after a few months. The wizard then says so and offers the newer version from a newer signed list. It never takes an unlisted file.
- **Maps cannot be pinned.** Protomaps keeps only its latest daily builds. The wizard cuts the region out of a named build, records the date and hash on the stick, and checks each file's structure and a sample of its tiles. The extractor exists: `tools/pmtiles.py` (parallel, resumes, tiles identical to the official tool's).
- Better later: the project hosts one checked map build for each release. The whole world at zoom 14 is over 100 GB, so this costs money.
- Licences are shown before the download and copied to the stick. OpenStreetMap credit is on the map itself.

## 7. Choosing and erasing the stick safely

The same rules as `write-image.ps1` and `write-image.sh`, now in the helper:

- Only removable USB drives. Never the system disk, a boot disk or a disk with a page file.
- Disk number **and** serial number must match, checked again right before the first write, on the drive as it was opened. The old partition table stays until then.
- No serial number, or two sticks with the same one: refused until the others are unplugged.
- The stick is at least as large as the plan. Over 2 TB is refused.
- The user confirms by typing. No “do not ask again”.
- The partition table goes last, so an interrupted stick looks empty and not half finished.
- Everything is read back.
- New: look for fakes. Write and read a marker near the end of the stick before downloading, as fake sticks lie about their size.
- Company PCs may block writing to USB, or running from it. Say so in plain words, do not work around it.

## 8. Testing

| What | How |
|---|---|
| Size totals and presets | unit tests against `manifest.lock`. Each preset fits 92.5% of its label with 2 GB free |
| Choosing drives | made-up drive lists: system disk, two sticks with one serial number, no serial number, too small, card reader, swapped between screens |
| Writing | virtual disks (VHDX on Windows, loop devices on Linux). Never a real drive in automatic tests |
| Downloads | a local server that breaks off, stalls, sends wrong bytes, ignores ranges, answers 403 and 404 |
| Interruptions | stop at every step, start again, compare hashes |
| Result | boot each preset in QEMU with Secure Boot, using the existing boot tests |
| Window | `tests/wizard/ui.py`: screenshots at three sizes, keyboard only, names for screen readers, wrong selection files. With a made-up Rust side. No real screen reader was used |
| By hand | one real stick of each size on Windows and on Linux |

## 9. Build order

S is small, M is medium, L is large, compared with each other.

1. **M** Groups, presets and sizes in `manifest.lock`, and `build.py --preset`. Useful without the wizard.
2. **M** Base pack: build, sign and split it. Needs the signing key.
3. **L** The helper: list drives, check, partition, write, read back. Windows first, then Linux.
4. **M** Downloads onto the stick: resume, check, licences, maps. The map part moves from Python to Rust.
5. **M** The window: seven screens in the DDayOS look.
6. **M** Tests from section 8, then the three presets booted in QEMU and on real sticks.
7. **S** Packages: Windows installer and portable program, Linux AppImage.
8. **M** Update a stick in place, which shares the signed list and the download part. *Built: library, command line and window. See the top for what is tested.* Maps are kept as they are.

Steps 1 and 3 do not wait for any decision.

## 10. Open questions

| Question | Recommendation |
|---|---|
| May the project publish the base pack as a GitHub release? | Yes. Without it every user needs Docker |
| Who holds the signing key? | One key kept offline by the owner, used only for releases. The public half is built into the wizard |
| Buy a Windows code-signing certificate? | Yes, before others use it. Without one, SmartScreen warns, and some company PCs block it |
| LFM2.5-1.2B in lite, with its revenue limit? | Yes. Offer Qwen3.5-0.8B beside it |
| Library sets without a clear licence (disaster, water, food, knots, medicine and how-to guides) | Leave them on, marked “for private use”. The user downloads them from Kiwix, the project does not pass them on |
| Default map region | None. Ask, and never guess from the PC's location without saying so |
| macOS | After version 1, and only with a Mac to test on |
| Pictures in the encyclopedia for full? | No. A million articles without pictures help more than fewer with them |
