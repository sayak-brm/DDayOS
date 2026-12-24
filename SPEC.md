# DDayOS: offline AI on a 32 GB stick, spec

Draft 4, 24 Dec 2026. Test results are in [MEASUREMENTS.md](MEASUREMENTS.md).
Sizes were read from the publishers' servers on that date.
**[U]** marks anything not verified. GiB = 2^30 bytes.

## 1. Summary

One USB stick that works in two ways:

- **Plugged in:** open it on a running Windows, macOS or Linux PC. Docs, chat and sandboxed programs run without installing.
- **Booted:** start an x86-64 PC from it into a small Debian system with the same files, plus recovery tools.

**It fits.** An image may use 92.5% of the label, so 29.6 GB (27.57 GiB) on a 32 GB stick. See section 3.

**Main choices**

1. Build our own small Debian live image and one small host program. Do not build on Project N.O.M.A.D. (section 2).
2. Two local models: a 2.55 GiB one for 8 GB PCs and an 8.51 GiB one for 16 GB PCs.
3. A no-picture Wikipedia selection (3.23 GiB), not the full one (49 GiB without pictures).
4. Programs the model writes are C11 compiled to WebAssembly, run by our own wasmtime host. The compiler runs in the same sandbox.

**Not in version 1:** full Wikipedia, voice, image generation, legacy BIOS boot, booting ARM PCs or Apple silicon Macs,
installing to a hard disk.

## 2. Prior art: what to reuse

| Project | Checked facts | Verdict |
|---|---|---|
| [Project N.O.M.A.D.](https://github.com/Crosstalk-Solutions/project-nomad) (Apache-2.0) | Docker on Debian/Ubuntu. Its README says adding the AI assistant brings the install to "roughly 25 GB". Images, compressed: core 0.82 GiB, Ollama 3.27 GiB, Qdrant + Kiwix + CyberChef 0.22 GiB. No login by design, and the admin container mounts the Docker socket. No bootable option mentioned | **Do not build on it.** It nearly fills the stick before models and docs, and it does not run on a plugged-in Windows or Mac without setup. Use it as an ideas list |
| [survival-station](https://github.com/survivalstation-kit/survival-station) (MIT) | exFAT stick with launchers for Windows, macOS and Linux, llama.cpp, kiwix-serve, and library lookup for the chat. Optional Ventoy + Linux Mint. Has a 16 GB tier | **Closest match.** Launchers read, no code copied. Ideas kept: run a copy when the stick is `noexec`, start kiwix inside its folder. Not kept: it opens the chat to the whole network without a key, stops programs by name (also other people's), and removes the macOS download mark without asking |
| [Bugout-Kit](https://github.com/Muxumuscode/Bugout-Kit) (MIT) | Windows and Android apps, optional Ventoy menu. Smallest profile is 64 GB | Too big. Ideas only |

None of the three READMEs describes a sandbox for model-written programs. That is the new part here.

## 3. Size budget

**Capacity: 27.57 GiB**, which is 92.5% of 32 GB. `build.py image` uses this limit and stops when less than 2 GiB would stay free.

| Part | GiB now |
|---|---|
| Boot partition | 2.50, of which the live system uses 1.52 |
| Encrypted saved data | 2.00 |
| Chat models | 11.06 |
| Documents | 7.10 |
| Maps: world to zoom 8, India to zoom 14 | 2.27 |
| Programs, map viewer, pages | 0.35 |
| **Free for files** | **2.18** |

What made room: manuals for languages that the boot system does not have were dropped (224 sets, 0.54 GiB).

The first plan follows, for the record. It used the smallest figure found for a "32 GB" stick, 28.64 GiB:
[30,752,636,928 bytes on a SanDisk Ultra Fit](https://forums.sandisk.com/t/why-does-my-sandisk-only-have-28-6gb/414494).
Others report up to 29.8 GiB.

| Item | GiB | Basis |
|---|---|---|
| Boot partition (whole live system) | 2.50 | Fixed. Image cap 2.2. **A trial image measured 1.15** (LXQt core, Firefox, recovery tools, all GPU firmware; not tuned yet). [Debian's own LXQt image](https://cdimage.debian.org/debian-cd/current-live/amd64/iso-hybrid/) is 3.74 |
| Encrypted saved-data partition | 2.00 | Fixed |
| Small model: [Qwen3.5-4B Q4_K_M](https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/tree/main) | 2.55 | Checked |
| Large model: [Inkling-2-Mini UD-Q2_K_XL](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF/tree/main) | 8.51 | Checked |
| Docs, ZIM files (section 5) | 7.64 | Checked |
| Docs, plain HTML and PDF | 0.30 | Cap |
| Programs for all three systems (below) | 1.10 | Cap. Chat and library programs measured: 0.23 for all four systems |
| File system overhead | 0.10 | Estimate [U] |
| **Total** | **24.70** | |
| **Free margin** | **3.94** | 13.8% of 28.64 |

The margin holds user files and a new copy of any doc file while it is being updated. It must not go below 2 GiB.

**Inside the 1.10 GiB programs cap** (download sizes, unpacked sizes [U]):

- [llama.cpp b13633](https://github.com/ggml-org/llama.cpp/releases): Windows Vulkan 30 MiB, Linux Vulkan 28 MiB, macOS arm64 17 MiB.
- [kiwix-tools 4.0.0](https://download.kiwix.org/release/kiwix-tools/): 65 MiB of downloads for four builds. The publisher offers only md5, so we record our own sha256.
- exFAT cannot store links, so each Linux and Mac library is kept once under the exact name the program asks for. The Linux build also needs `libgomp`, which we bundle.
- [@yowasp/clang](https://www.npmjs.com/package/@yowasp/clang): 100 MiB unpacked, C and C++ headers and libraries included (33 MiB of it, less if C++ is left out). No extra 50 MiB is needed.
- [CyberChef](https://github.com/gchq/CyberChef/releases): 80 MiB zipped.
- [TestDisk/PhotoRec 7.2](https://www.cgsecurity.org/wiki/TestDisk_Download): 31 MiB for three systems. 7-Zip and [age](https://github.com/FiloSottile/age/releases): about 60 MiB.
- Our host program: four builds, about 40 MiB each [U].

CUDA builds are left out. The Windows one needs about 0.6 GiB of downloads, and Vulkan covers all GPU brands.

**What a swap buys**

| Swap | Effect |
|---|---|
| Add [iFixit repair guides](https://download.kiwix.org/zim/ifixit/) (3.97) | Uses the whole margin, so something must go |
| Large model becomes [Ornith-1.0-9B Q4_K_M](https://huggingface.co/unsloth/Ornith-1.0-9B-GGUF/tree/main) (5.31) | Frees 3.20. iFixit then fits, with 3.17 left |

## 4. Layout and access

GPT partition table, in this order. Windows before version 10 1703 (April 2017) [shows only the first partition](https://borncity.com/win/2017/04/22/windows-10-version-1703-usb-stick-multi-partition-support/) of a removable stick, so the data comes first:

| # | Format | Size | Holds |
|---|---|---|---|
| 1 | exFAT, label `DDAYOS` | rest, about 24.1 GiB | Docs, models, programs, user files |
| 2 | FAT32, EFI system partition | 2.5 GiB | Signed boot files, kernel, live image (squashfs) |
| 3 | LUKS2 + ext4 | 2.0 GiB | Saved settings and home folder when booted |

- exFAT because the large model exceeds [FAT32's 4 GiB file limit](https://learn.microsoft.com/en-us/windows/win32/fileio/filesystem-functionality-comparison),
  and Windows, macOS and Linux all support it.
- exFAT has no journal. Pulling the stick during a write can damage partition 1. The boot files sit on partition 2 so the PC can still boot and repair it.

```
DDAYOS/
  START-HERE.html          plain page, works with no program running
  start-windows.cmd  start-mac.command  start-linux.sh
  docs/html/  docs/zim/    plain docs, ZIM files
  models/                  GGUF files
  apps/win-x64/  apps/mac-arm64/  apps/mac-x64/  apps/linux-x64/
  apps/shared/             compiler, CyberChef
  licenses/  manifest.json versions, sources, sha256
  my-files/                user data, not encrypted
```

**What works without booting or installing**

| | Windows x64 | macOS Apple silicon | macOS Intel | Linux x64 |
|---|---|---|---|---|
| Plain HTML and PDF docs, CyberChef | Yes | Yes | Yes | Yes |
| ZIM docs, by kiwix-serve in the browser | Yes | Yes | Yes | Yes |
| Local chat (llama.cpp) | Yes | Yes | No: no current official build | Yes |
| Remote API chat, sandboxed programs | Yes | Yes | Yes | Yes |
| Boot from the stick | Yes | No | Not tried. Before the T2 chip: probably. With [T2](https://support.apple.com/en-us/103265) (2018 to 2020): only after [allowing it](https://support.apple.com/en-us/102522), and [with a USB keyboard](https://wiki.t2linux.org/guides/preinstall/) | Yes |

This table is the target. Each "Yes" must pass the test plan before we claim it.

- **Blocked programs:** company PCs may block programs from USB. Seen in our own test: a Defender rule stopped the unsigned chat program on the stick, while the signed Kiwix ran. SmartScreen and macOS Gatekeeper may warn, because our builds are unsigned.
  Plain docs still work in all these cases.
- **Linux:** some desktops mount sticks with `noexec`, so `start-linux.sh` may need to be run as `sh start-linux.sh` and copy programs to a temporary folder.
- **No traces is a goal, not a promise.** The host PC keeps its own logs and browser history.

**Boot**

- UEFI x86-64 only.
- **Secure Boot stays on.** We use Debian's own signed shim, GRUB and kernel, unchanged. Debian says disabling Secure Boot
  ["is not required when running standard kernels provided by Debian"](https://wiki.debian.org/SecureBoot).
- Debian 13 ships shim 16.1. The shim in our trial image carries [both the 2011 and 2023](https://wiki.debian.org/SecureBoot/CAChanges) Microsoft signatures (checked). It booted to the login screen in a virtual machine with Secure Boot firmware; no real PC was tried.
- The 2011 certificate ended on 27 June 2026. [That stops no PC from starting](https://techcommunity.microsoft.com/blog/LinuxandOpenSourceBlog/what-it-teams-need-to-know-about-linux-secure-boot-certificates-expiring-in-2026/4530725). But a few older PCs with faulty firmware [refuse a shim with two signatures](https://bugs.debian.org/1139248) ("Invalid signature"); a copy with one signature starts there, see the next point.
- **Second start file** for older PCs that refuse a file with two signatures (Debian bugs [1138983](https://bugs.debian.org/1138983), [1142417](https://bugs.debian.org/1142417)): `EFI/old-pc/bootx64.efi`, Debian's same shim with only the 2011 signature, unchanged from its source package. The normal start file stays first. Not tried on such a PC.
- Some PCs need "Allow Microsoft 3rd-party UEFI CA" switched on in firmware settings: [Secured-core PCs](https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-highly-secure-11), and probably more and more PCs [sold with Windows 11 25H2 or later](https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/windows-secure-boot-key-creation-and-management-guidance). Details: [open items, 5a](docs/OPEN-ITEMS.md#5-the-other-open-points-in-the-spec).
- **Two boot menus.** Debian's signed shim and GRUB always start first on UEFI. If the stick was made with Limine and Secure Boot is off, GRUB hands over to Limine; PCs without UEFI start Limine from the first sector and a small partition in the gap before the data. Limine has no Microsoft signature, and signing it with an own key would mean enrolling that key on every PC. The choice is one sector, `live/bootmenu.cfg`.
- Ventoy is not used: it needs a [key enrolled once on every PC](https://www.ventoy.net/en/doc_secure.html), and by default it then lets unsigned files boot.
- Boot menu: **normal (nothing saved)**, **with saved data (asks for passphrase)**, **safe graphics, CPU only**, **memory test**. Debian's memtest86+ 7.20 has no signature (checked), so it starts only with Secure Boot off. With Secure Boot on, the entry says so.
- Saved data uses live-boot's [LUKS persistence](https://live-team.pages.debian.net/live-manual/html/live-manual/customizing-run-time-behaviours.en.html). Only the home folder and network settings are saved, not the whole system.

## 5. Documents

| Set | Files (from [download.kiwix.org](https://download.kiwix.org/zim/)) | GiB |
|---|---|---|
| General | `wikipedia_en_top_nopic_2026-12` | 3.23 |
| Medical | `wikipedia_en_medicine_nopic_2026-10` | 0.98 |
| Linux help | `unix.stackexchange.com_en_all_2026-10` | 1.23 |
| Coding | DevDocs sets of the installed languages only (0.08), Arch wiki, OWASP cheat sheets, Open Data Structures | 0.26 |
| Survival | `zimgit` post-disaster, water, medicine, food and knots; CD3WD; military medicine; NHS medicines | 1.41 |
| **Total** | | **7.10** |

- The Wikipedia file is a selection of top articles without pictures. Its own description says the best 50,000 articles.
- **Plain pages (35 MiB), open with no program running:** emergency cards with first aid, radio, psychological first aid, phrasebook, checklists, supplies, 14 PDF guides, disk recovery, C and Python quick references. Source: `guides/`.
- **Maps:** the world to zoom 8 and chosen regions to zoom 14, cut from a dated Protomaps build by `tools/pmtiles.py`. Shown by MapLibre inside DDayOS, with search for towns, coordinates, distance and direction. The simple start (without the `ddayos` program) has no maps.
- kiwix-serve is given the whole folder, so there is no index to build: adding a ZIM file is enough.
- **Search:** kiwix-serve searches the ZIM files. The model first names two likely page titles, then up to three good matches go into the question (2,400 characters without a graphics card, 6,000 with one) and are linked as sources.
  Cards in `docs/cards/` come first: the EPA text on safe drinking water, and every emergency card. A small model gets these right only when it reads them. No separate vector database.
- Medical and survival answers always show their source page, and the interface says the model can be wrong.
- **Left out:** Stack Overflow (107 GiB), Python docs site (3.6, DevDocs has it at 5 MiB), Super User (3.74), MDN (0.55, overlaps DevDocs).

## 6. Models and GPU

| PC memory | Default | Notes |
|---|---|---|
| Under 8 GB | Docs only | Small model offered with a warning |
| 8 GB | Qwen3.5-4B Q4_K_M | Context starts at 8k tokens |
| 16 GB and up | Inkling-2-Mini UD-Q2_K_XL | 26.2B parameters, [5.4B effective active per token](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF), so it should suit CPUs |
| Large GPU (for example 24 GB) | Same file, fully on the GPU | Can also use a bigger model from the PC's own disk |

- Both are listed as Apache-2.0 on Hugging Face. Inkling also has an [acceptable use policy](https://thinkingmachines.ai/model-acceptable-use-policy/) (read): it binds whoever uses the model, and makes whoever shares it responsible for others following it.
- **Milestone 0 chose Inkling** over Ornith-1.0-9B on our 30 C tasks, despite its heavy compression. Scores, speed and memory are in [MEASUREMENTS.md](MEASUREMENTS.md).
- It peaked at 9.9 GiB with 8k context, so it fits a 16 GB PC with little to spare. Close other large programs.
- It always thinks first and can loop, so start it with `--reasoning-budget 3000` or less.
- The small model is for explaining and looking things up. It solved fewer than half of the C tasks at the first try, so do not offer it for writing programs without a warning.
- Without a graphics card, reading long text is slow (1 to 3 minutes for 2,700 tokens in our test). Keep text added from the documents short.

**Engine:** `llama-server`, bound to 127.0.0.1. It includes a chat page. Instead of a key to paste, the page sits under a random address path per session
(`--api-prefix`), and `--cors-origins localhost` refuses other web pages. Tested: every address without the path gives 404, a foreign origin gives 403.
Load one model at a time, with `--load-mode none`, so model data is not re-read from a slow stick.

**GPU detection**

1. Run `llama-server --list-devices` in a separate process with a 10 s limit. A crash or hang means CPU.
2. Let llama.cpp fit layers to GPU memory (`--fit`, on by default). It does not check normal RAM, so our host does.
3. Run a short speed test. Below 12 tokens/s on the card, try the processor too and keep the faster one. Do not count shared graphics memory twice.
4. Always offer a "CPU only" switch (`--device none`).

- **Plugged in:** uses the PC's own GPU driver. This is the best case for NVIDIA cards such as the RTX 3090.
- **Booted:** uses Debian's open Mesa drivers. AMD and Intel are expected to work. NVIDIA uses the open NVK driver: published tests of newer versions reach about half the speed of NVIDIA's own, less when reading long text. Debian 13's version covers RTX 2000 to 4000 and GTX 1600; other cards use the processor. Not measured by us ([details](docs/OPEN-ITEMS.md#4-nvidia-cards-when-booted-the-open-nvk-driver)).
  NVIDIA's own driver is left out: as an out-of-tree module it would need a key enrolled on every Secure Boot PC.

## 7. Remote AI services and keys

- Version 1 supports any OpenAI-compatible address. Other formats can be added later.
- Built rules: a key is tied to its address, redirects are refused, system proxies are ignored, and plain HTTP needs a numeric local address and a yes.
- The browser is opened with an address that works once, because other users of a PC can read command lines.
- The interface always shows whether an answer is **local** or **remote**. It never switches to remote by itself.
- **Default:** paste the key each session. It stays in memory only.
- **Optional:** save keys in `vault.age`, encrypted with a passphrase through the standard [age](https://github.com/FiloSottile/age) format. The same file works plugged in and booted.
- Keys are never written in clear, and never put in logs, command lines, environment variables or sandboxed programs.
- A key is sent only to the address it was saved with, over HTTPS. Plain HTTP is allowed only for the same PC or, after a warning, the local network.
- The booted system has no swap and no crash dumps.
- **Limits:** a PC with malware can read the key while it is in use. A copied vault can be guessed offline, so a weak passphrase is refused. Use keys with a spending limit.

## 8. Sandbox for model-written programs

Based on an earlier trial of wasmtime 52 and wasi-sdk 35. The `wasmtime` command line is not used, because it silently ignores read-only folder grants.

**Flow:** model writes C11, the compiler makes a `.wasm`, the host runs it, errors go back to the model (first 8 KiB, at most 5 tries).

**Host (built, `host/`):** one Rust program that embeds wasmtime. It also starts llama-server and kiwix-serve, serves the interface and holds the key vault.
Each compile or run gets its own worker process, so a hang or crash cannot take down the interface.

| Risk | Control |
|---|---|
| Reading or writing host files | Two folders only: `/in` (read-only) and `/work`. Inputs are **copied** in. Real folders are never granted, which also avoids the hard-link leak |
| Filling the disk | `/work` lives in memory: 64 MiB and 1,000 files at most. Results reach `my-files/` only when the user saves them |
| Endless output | Host stops at 1 MiB |
| Endless loop or sleep | wasmtime deadline, plus the parent kills the worker (10 s default, user can raise it) |
| Slow wasmtime compile step | Covered by the same worker kill. wasmtime's own timeout does not cover it |
| Memory | 256 MiB per program |
| Network, environment variables | None given |
| Compiler reading private files | clang itself runs as WebAssembly in the same host. It sees only its headers and the one source file |
| Tampered compiled files | Never load `.cwasm` from the stick. Compiled code is kept in memory only |

- **Second wall when booted:** workers also run inside `bubblewrap` with no network. On Windows they run in a Job Object. macOS has only the wasm wall in version 1.
- **Compiler:** YoWASP clang is an unofficial build (npm says ISC, its repository Apache-2.0). It is a plain WASI preview 1 program and works in our test host on Windows and Linux.
  A small program compiles in about 0.1 s, but wasmtime must first prepare the compiler: 11 s with 16 threads, 30 s with 4 cores, about 190 MiB. Do this once per session in the background,
  keep the result in the parent's memory and hand it to workers. The driver cannot start sub-processes, so the host runs the compile and link steps itself.
  Fallback: native clang in `bubblewrap`, booted mode only. The native Windows SDK is 1.6 GB unpacked, too big to be the plan.
- **Stack size:** the linker gives programs only 64 KiB of stack, so correct programs with large local arrays crash. Always link with `-Wl,-z,stack-size=8388608`.
- **In-memory `/work` is built:** `host/src/wasi.rs` answers every system call from memory, for programs and for the compiler. It has no code that opens a real file or socket.
  The compiler's prepared machine code stays in the parent's memory and goes to workers over a pipe.
- **Limits to tell the user and the model:** single-threaded, no `threads.h`, `tmpfile`, `system` or network. Version 1 is text and files only. A drawing window comes later, starting with a plain pixel buffer.
- This is not a security audit. Bugs in wasmtime and CPU side channels remain possible, and program output is untrusted.

## 9. Recovery and archival tools

Installed in the booted system. Portable copies for a plugged-in stick are marked **P**.

| Job | Tool | Licence |
|---|---|---|
| Lost partitions and files | TestDisk/PhotoRec **P** | GPL-2.0 only |
| Copy a failing disk | GNU ddrescue | GPL-2.0+ |
| Disk health | smartmontools | GPL-2.0+ |
| Clone partitions | partclone, Clonezilla | GPL-2.0+ |
| Edit partitions | GParted | GPL-2.0+ |
| Windows, exFAT and encrypted disks | ntfs-3g, exfatprogs, cryptsetup | GPL-2.0+ |
| Forensic look | Sleuth Kit | Mixed open licences |
| Backup and sync | restic, rsync | BSD-2-Clause, GPL-3.0+ |
| Repair data for archives | par2 | GPL-2.0+ |
| Pack, encrypt, decode | 7-Zip **P**, age **P**, CyberChef **P** | LGPL-2.1+ (Debian's version, without RAR), BSD-3-Clause, Apache-2.0 |
| Memory test | Memtest86+ | GPL-2.0 |

Licences come from Debian's copyright files where not marked.

- Internal disks are never mounted automatically. The first mount is read-only.
- Copy first, repair the copy. Tools that write to a disk show its model, size and serial number and ask for confirmation.
- No disk wipers or password reset tools in version 1.
- The model may explain these tools. It cannot run them.

## 10. Licences if sticks are shared

The evidence, with addresses, quotes and a table "may I use it, publish it, hand it out": [docs/LICENCES.md](docs/LICENCES.md). Not legal advice.

Private use is simple. Publishing the base pack, or giving sticks to others, adds duties:

| Part | Duty |
|---|---|
| GPL programs (kernel, GRUB, kiwix, recovery tools) | Licence text, and the exact source beside the download for as long as it is offered. A link to snapshot.debian.org is not enough by itself for programs under GPL 2 only: publish a copy of the sources (about 6.3 GB) |
| Firmware from Debian `non-free-firmware` | Keep each package's licence file. Five packages for old hardware may not be passed on and are left out of the image |
| Wikipedia, Stack Exchange | Attribution and share-alike. Stack Exchange by date: CC BY-SA 2.5 before 8 Apr 2011, 3.0 before 2 May 2018, then 4.0 |
| Maps | Name OpenStreetMap (ODbL) and ESA WorldCover (CC BY 4.0) |
| iFixit | [CC BY-NC-SA 3.0](https://www.ifixit.com/Info/Licensing): no commercial use |
| DevDocs | Code is MPL-2.0. Each documentation set keeps its own licence. The man pages may not be handed out |
| `zimgit`, CD3WD, military medicine, NHS sets | **Leave out of shared sticks.** Each holds something that may not be passed on. The zimgit disaster set even holds a commercial book which, by its title, was copied from a download site |
| Inkling 2 Mini, LFM2.5 | Hand over the use policy or licence with the model. LFM: not for companies above 10 million dollars of revenue |
| Debian name | "Based on Debian" is fine. Not as our name, no logo, and say that we are not affiliated |

`tools/licence_bundle.py` writes `licenses/index.html`, `index.json` and `SOURCES.md` in every build. It stops a release or a shared stick when a part may not go there, or lacks its licence text. What it knows is in `tools/licences.json`; a new part needs a rule there.

## 11. Speed and flash wear

- **Requirement:** USB 3 stick with at least 100 MB/s real read speed, checked by the builder.

| Load from stick | 100 MB/s | 35 MB/s (USB 2 port) |
|---|---|---|
| Small model | 27 s | 78 s |
| Large model | 91 s | 4.4 min |

- Writing the full 24.7 GiB at 20 MB/s takes about 22 minutes.
- Cheap sticks rarely state how many writes they survive, and none was found for this spec. So: logs, browser cache and `/work` stay in memory; no swap; `noatime`; docs and models are written only by updates.
- Sticks can lose data when stored for years. Keep two, verify checksums yearly and rewrite if anything fails.

## 12. Build and update

**Build** (`build.py`, with Docker on Linux, Windows or macOS)

1. `manifest.lock` lists every download: address, version, size, sha256, licence. Kiwix and Hugging Face publish sha256 values. Without a published one, record our own and mark it.
2. Download to a cache and verify. Stop on any mismatch.
3. Build the live image with Debian `live-build`, using a dated Debian snapshot: `image/snapshot-date` holds one moment for packages and security updates, and `tools/snapshot_date.py` moves it. Two builds then hold the same packages, though not the same bytes. The finished system has the normal Debian addresses. Stop if it exceeds 2.2 GiB.
4. Build the host program for four targets.
5. Check the size budget. Stop if the margin is under 2 GiB.
6. Produce a disk image **file**. Test it in a virtual machine.

The build never touches a real drive. Writing a stick is a **separate command** that shows model, size and serial number, accepts only a removable drive, and needs the drive name typed in.

**Update**

Built into the wizard (`ddayos-stick update` and `check`).

- **Docs, programs:** copy the new file beside the old one, verify, then swap. Fits in the margin.
- **Large model:** delete first, then copy, only when there is no room for both. The plan says so before it starts. The small model keeps working meanwhile.
- **Live system:** verify the new image on the PC, then replace the one on partition 2, as the last step. If that is cut off, the stick starts no PC until the update is run again; the files on it stay usable. No automatic rollback at 32 GB.
- Only files in the stick's own list are replaced or deleted, and only if they are unchanged. To know that, the update reads them, large ones too, and looks once more right before the change. `my-files/`, other files and the saved data are never touched. A file with exactly the content of a new one is taken over, and that is said.
- **Damage:** a check finds it, and the plan of the next update then names the damaged files and replaces them. Maps cannot be repaired. Missing programs come back with any update.
- An update that stopped, or lost its power, goes on where it was, also with a newer release. If another drive appears in the place of the stick, nothing is written to it.
- A plan counts only for the stick it was made for, as it was then: its volume, its lists, and size and times of the files in them. If one of these changed, it is refused before anything is written. What a check found damaged counts only for files that nobody touched since.
- The release list is signed with a key kept off the stick. No automatic updates and no phoning home.
- **No way back:** each release has a number. The wizard refuses one that is lower than its own, than the highest one used on this PC, or than the one on the stick. An older one on purpose: `--allow-older` on the command line, but never to update a stick.
- **Changing the key:** a second key, the backup key, signs only a notice that names a new release key. The wizard then drops the old key for good. What to do is in [RELEASING.md](RELEASING.md).
- Rhythm: security rebuild every 3 months if the stick is used online, docs every 6 to 12 months.

## 13. Test plan

| Area | Pass condition |
|---|---|
| Budget | Fits a 28.64 GiB image file with at least 2 GiB free |
| Plugged in | Windows 11, macOS on Apple silicon, Ubuntu, each on an account without admin rights: plain docs, ZIM search, chat, one sandboxed program. No network. Windows must not offer to format partition 3 |
| Boot | `build.py check`: day of Debian, normal package sources, both menus, both start files with their signatures. Virtual machine with Secure Boot, then at least 3 real PCs that between them cover 8 GB, 16 GB, NVIDIA, and a 2024 or newer model |
| Models | 30 fixed C11 tasks plus 20 questions from the docs. Record pass rate, tokens per second and peak memory for each tier |
| Memory | 30 minutes of chat plus docs on 8 GB and 16 GB without running out |
| GPU | AMD, Intel, NVIDIA. A forced driver crash must fall back to CPU |
| Sandbox | Rerun the trial's probes against **our** host on all three systems, plus: many tiny files, compile bombs, malformed `.wasm` files, and compiler reads by `#include`, `#embed` and `.incbin` |
| Keys | Save a marker key, use it, then search the whole stick, logs and process list for it |
| Power loss | Pull the stick during writes 20 times. It must still boot, and the check tool must find any damage |
| Recovery | Recover files from prepared damaged disk **images**, never from real disks |

## 14. Milestones

| # | Result | Done when |
|---|---|---|
| 0 | **Measurements only.** Both large models on a 16 GB PC, YoWASP clang inside a test host, NVK speed, live image size. *Done except NVK and a real 16 GB PC* | The [U] items that could break the plan have numbers |
| **1** | **Smallest useful version: a folder, no booting.** Docs, small model, kiwix-serve, llama-server with its own chat page, three start scripts. No custom program. Copies onto any exFAT stick, no reformatting. *Built; Mac and a real stick untested* | Docs and chat work offline on Windows, Mac and Linux |
| 2 | *Built and tested on Windows.* Host program: one interface, model choice by RAM and GPU, docs search in chat, remote services, key vault | Keys and GPU tests pass |
| 3 | *Built and tested on Windows; no Mac.* Sandbox: C11 programs written, compiled and run | Sandbox tests pass on all three systems |
| 4 | *Image file built and booted in a VM.* Bootable stick: layout, Secure Boot, saved data | Boot and power loss tests pass |
| 5 | *Recovery tools tested; update command built and tested on image files, not on a real stick. Licence bundle built.* Recovery tools, update command, licence bundle | Recovery and update tests pass |

Milestone 0 can run alongside 1. Each milestone is usable without the next.

## 15. Decisions

Decided on 23 Dec 2026.

| # | Decision |
|---|---|
| 1 | The large model stays and iFixit is left out. The exception (Ornith wins milestone 0) did not happen |
| 2 | Build scripts are public; finished sticks and images are not handed out. Licences are recorded for every part |
| 3 | Encrypted 2 GiB for saved data: yes. Booting without saving is the default. A forgotten passphrase means that data is lost |
| 4 | NVIDIA when booted: open driver, or CPU if it is slow. Secure Boot keeps working on every PC |
| 5 | PCs without UEFI (roughly before 2012) are skipped. They can still read the docs from their own system |
| 6 | English only in version 1 |
| 7 | Milestones 0 and 1 started, including downloading the test models and documents |
