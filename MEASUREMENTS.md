# DDayOS: milestone 0 and 1 measurements

23 Dec 2026. All on one desktop PC: 8 cores, 64 GB RAM, NVIDIA RTX 3090, Windows 11, WSL2 containers.
"16 GB PC" and "8 GB PC" below are **emulated**: a container with 4 cores, a hard memory cap and no swap. No real 8 or 16 GB PC was used.

## The spec's "not proven yet" items

| Item | Result | Verdict |
|---|---|---|
| Live image size | 1.15 GiB trial image (cap 2.2). LXQt core, Firefox, recovery tools, GPU firmware. Unpacked 2.8 GiB | **Fits** |
| Does it boot with Secure Boot? | Virtual machine with Microsoft-key firmware: reaches the login screen from a USB disk image | **Yes, in a VM.** Real PCs not tried. Automatic login still to set up |
| Shim signatures | Both Microsoft 2011 and 2023 on the real file | **Confirmed** |
| YoWASP clang in our test host | Works on Windows and Linux. Small program: about 0.1 s. First preparation: 11 s (16 threads), 30 s (4 cores) | **Works** |
| Can model-written C read private files while compiling? | `#include`, `#embed`, `.incbin`, by absolute path and `..`: all blocked on Windows and Linux. The same probes succeed when the file is in a granted folder | **Blocked** |
| Runaway compile (macro bomb) | Still running at 10 s, then killed by the host | Needs the worker kill, as planned |
| Small model, 8 GB PC (emulated, 5 GiB cap) | Peak 3.4 GiB with 8k context. 7 to 9 tokens/s answer, 23 to 39 tokens/s reading | **Fits, usable but slow**. Measured while other jobs ran, so speeds are low estimates |
| Ornith 9B, 16 GB PC (emulated, 12 GiB cap) | Peak 6.1 GiB. 4 to 5 tokens/s answer, 15 to 19 tokens/s reading | **Fits** |
| Inkling, 16 GB PC (emulated, 12 GiB cap) | Peak 9.9 GiB. 4 to 6 tokens/s answer, 7 to 15 tokens/s reading | **Fits, with about 2 GiB left for a browser** on a 16 GB PC where the system takes 4 |
| NVK (open NVIDIA driver) speed | **Not measured.** Needs a PC with an NVIDIA card booted into Linux. WSL2 cannot use NVK | Open |
| macOS | **Not tested.** No Mac here. Scripts pass a syntax check only | Open |

## Which model writes better C?

30 fixed C11 tasks. Answers are compiled by the sandboxed clang and checked against known outputs.
One run each, temperature 0.2, so differences of 2 or 3 tasks mean little. "After one fix" means the error was sent back once.

| Model | Thinking | First try | After one fix |
|---|---|---|---|
| **Inkling-2-Mini UD-Q2_K_XL** (8.51 GiB) | Always on, 3,000-token budget | **26** | **27** |
| Ornith-1.0-9B Q4_K_M (5.31 GiB) | Off | 17 | 21 |
| Ornith-1.0-9B Q4_K_M | On, 12,000-token limit | 19 | 23 |
| Qwen3.5-4B Q4_K_M (2.55 GiB) | Off | 12 | 14 |
| Qwen3.5-4B Q4_K_M | On, 12,000-token limit | 13 | 18 |

**Inkling wins clearly**, so the plan keeps it. For two of its tasks the second try timed out on the busy PC, so 27 is a minimum.
A first round with the default 64 KiB stack is left out, because the test setup itself broke correct answers. The tasks and raw answers are in commit `1321e11`.

- On the RTX 3090, llama.cpp's Vulkan build put all 49 layers of Inkling on the card: 55 tokens/s for one user, while other programs also used the card.
- **All processor speeds are low estimates.** Other jobs kept the PC 40 to 90% busy. Repeat them on a quiet, real 8 GB and 16 GB PC.
- **Reading is the slow part without a graphics card.** A 2,700-token question took 1 to 3 minutes here. Adding documents to the chat (milestone 2) must keep the added text short.
- Inkling always thinks, even when told not to. Its publisher warns about long thinking loops, so it needs an answer limit.

## Findings that change the design

1. **WebAssembly programs get 64 KiB of stack by default.** Correct programs with large local arrays crashed. The compile step must pass `-Wl,-z,stack-size=8388608`.
2. **The compiler needs a preparation step** of 11 to 30 s per session, because the plan forbids loading prepared files from the stick. The host should do it in the background after start.
3. **A random address path replaces the pasted key** for llama-server's own page. Wrong path: 404. Other web page: 403.
4. **exFAT cannot store links**, and the Linux build needs `libgomp`. The builder handles both.

## Milestone 1 folder

10.42 GiB built by `tools/build_folder.py` from `manifest.lock` (268 downloads, every sha256 checked before use).

| Check | Windows 11 | Linux (Debian 12 container) | macOS |
|---|---|---|---|
| Library opens, all 257 sets listed | Pass | Pass | Not tested |
| Search finds and opens an article | Pass | Search only | Not tested |
| Chat answers | Pass, graphics card, ready in 14 s | Pass, processor, 57 s from a slow disk | Not tested |
| Works with no network at all | Browser asked for nothing outside this PC; the network was not cut | Pass | Not tested |
| Runs from a folder that forbids programs (`noexec`) | n/a | Pass, with a small copy of the folder | n/a |
| Ordinary user, not admin | Not tested on a separate account | Pass | Not tested |
| Stops its two programs | Pass, by Enter and by closing the window | Pass | Not tested |
| Listens on this PC only | Pass | Set, not checked separately | Not tested |

The chat program also starts on Ubuntu 22.04 and Debian 13. On Debian 12 without the usual `libssl3` package it does not start; the documents still work.
Not tested: a real USB stick, a Windows PC without PowerShell scripts allowed, SmartScreen, a PC under 8 GB.

If the window is closed with the X, a small log folder stays in the Windows temp folder until the next start.

## Real USB stick (23 Dec 2026)

A 64 GB USB 3 stick, formatted exFAT, label DDAYOS. Contents stay within the 32 GB plan (10.42 GiB).

| Check | Result |
|---|---|
| Copy | 708 s, 15 MiB/s, held back by the slow source disk |
| Every file checked on the stick | 345 files, 0 bad |
| Real read speed, Windows cache skipped | 158 MiB/s (plan needs 95) |
| Document library from the stick, Windows 11 | **Pass**: 257 sets, search, articles, nothing contacted outside this PC, clean stop |
| Chat from the stick, Windows 11 | **Blocked by Windows on the test PC**, not a DDayOS fault |

**Why the chat is blocked:** Microsoft Defender's rule "Block untrusted and unsigned processes that run from USB"
(`b2b3f03d-6a65-4f7b-a9c7-1c7ef74a9ba4`) was set to warn on the test PC. `llama-server.exe` is unsigned; `kiwix-serve.exe` is signed by Kiwix, so it runs.
The first test also showed our launcher closing the documents when this happens. Fixed: it now explains the block and keeps the documents open.
DDayOS does not work around the rule. The lasting fix is a code-signing certificate for the programs we ship.

## Booted DDayOS in a virtual machine (QEMU, Secure Boot firmware, 4 cores, no network)

Test image with automatic login, 1.15 GiB. It starts the finished folder, opens Firefox and asks the chat.

| | 8 GB | 12 GB, with the large model |
|---|---|---|
| Boot to services ready | 8 s | 8 s |
| Secure Boot, kernel lockdown | On, integrity | Not read separately |
| Swap, failed services | None | None |
| Internal disks mounted | None (only the two test disks) | None |
| Small model + library + browser: least free memory | 3.5 GiB | 7.4 GiB |
| Small model answer speed | 7 tokens/s | 11 tokens/s |
| Large model + browser: least free memory | Not run | **0.8 GiB** |
| Large model answer speed | Not run | 2 to 6 tokens/s |
| Runs out of memory | No | No |

- The PC was busy, so speeds are low estimates. One 1,800-token question took about 3 minutes on the 8 GB VM.
- On a 12 GB PC the large model is too tight. Keep it for 16 GB.

## Milestone 2: one interface (Windows 11, RTX 3090)

| Test | Result |
|---|---|
| Page test in Chrome (`tests/host/ui.py`) | All pass: library answers with sources, chat memory, remote service, vault, phone width, nothing contacted outside this PC |
| Key test | The key reached only the chosen service. It was in no file, log or command line. A redirect was not followed. A service that repeats the key in an error shows "[key hidden]" |
| Certificates | A real site works; expired, wrong-name and self-signed ones are refused |
| Graphics driver faults | Crash on detection, hang on detection, crash on loading, death in use, killed in mid-answer: each ends with a working chat on the processor |
| 20 questions, small model | **19 of 20 with the library, 19 of 20 without.** These were easy. The library's gain here is sources to check, not more right answers |

The 20 answers were checked by keyword only. Medical answers were not judged by a professional.

## Milestone 3: sandbox

**Removed on 24 December 2026** and replaced by widgets (last section). The sandbox, its tests, the C task runner and the raw answers are in commit `1321e11`.

`tests/host/sandbox_probes.py`, all pass on Windows: 31 probes, 40 broken program files and 3 broken messages.
Linux (Debian 13 container, bubblewrap on): the same probes all pass, the library and model stay up, and nothing is left after a hard kill or a normal stop.
Outside files, `..`, links, environment, network and four ways to make the compiler read a private file: all blocked, with working controls.
Endless loops, sleep, recursion, memory, output floods, full disk, endless files, macro bombs: all stopped.
The write-run-fix loop solved a sorting task on the first try in the last run and needed 4 fixes in an earlier one (small model).

**Independent review** (by an AI model, reading only): no sandbox escape and no key leak found. It found 11 real faults, all fixed. The worst: on Linux the library and model would have been ended as soon as they were ready.
This is not a professional security audit.

## Hyper-V run (23 Dec 2026): real 8 GB and 16 GB fixed-memory VMs, Secure Boot, 4 processors, no network

| | 8 GB | 16 GB |
|---|---|---|
| Firmware trusting only Windows' own key | Refuses DDayOS: "The signed image's hash is not allowed" | Not tried |
| Firmware also trusting Microsoft's third-party key | Boots to the desktop, Secure Boot on | The same |
| Swap, failed services, internal disks mounted | None | None |
| Small model with browser open: least free memory | 3.4 GiB | 11.2 GiB |
| Large model with browser open: least free memory | Not run | **4.8 GiB** |
| Small model answer speed | 3 to 8 tokens/s | 2 to 6 tokens/s |
| Large model answer speed | Not run | 2 to 4 tokens/s |
| Out of memory | Never, in 9 min of questions | Never, in 26 min |

- So a PC whose firmware trusts only Windows' own key needs "Allow Microsoft 3rd-party UEFI CA" switched on, as the spec says.
- **Fault found:** the document library did not open within 60 s. The VM disk was very slow, and opening 257 files took longer. The start scripts and the host now wait 10 to 15 minutes. From the real stick it took 2 s.
- The PC and its disk were overloaded, so all speeds here are low estimates.

## Milestone 4: bootable stick (image file only, QEMU with Secure Boot firmware)

`image/` builds a 28.64 GiB image file with the three partitions from the spec and boots it. It refuses to write to a real drive.

| Check | Result |
|---|---|
| Starts from USB with Secure Boot, menu, desktop, DDayOS by itself | Pass |
| Library and model start | Pass |
| No swap, no failed services, only the stick mounted, boot part read-only | Pass |
| Second sandbox wall (bubblewrap) works | Pass |
| Making the encrypted saved area; refusing a short passphrase; refusing to overwrite | Pass |
| "Safe graphics, processor only" entry | Pass |
| Browser opens by itself | Failed first (no opener program), fixed, **passes** |
| "With saved data" entry | Failed first (no decryption package in the boot files), fixed, **passes**: asks for the passphrase, a file survives a restart, and it is invisible in the normal mode |
| Stick pulled 20 times while writing | Pass: no DDayOS file damaged, no saved file lost, boot part unchanged |

The boot now only asks for the stick's own saved area. Before the fix it could have asked for the passphrase of an encrypted disk inside the PC.

## Milestone 5, recovery tools (`tests/recovery/`, damaged disk images only)

All pass: PhotoRec brought back 5 of 5 deleted photos from FAT32, exFAT, NTFS and ext4 without changing the image; TestDisk found both partitions after the table was wiped;
ddrescue copied everything but the bad 32 KiB; par2, restic, age, 7-Zip and Sleuth Kit work.
Our own recovery page was corrected: the second ddrescue pass needs `-d`, or a little more than the bad area is lost.

## The real stick with milestones 2 and 3

There Defender also blocks our own unsigned `ddayos.exe` from USB. `start-windows.cmd` then starts the simple version, and the library works.
Files copied from the stick to the PC stay blocked, because Windows remembers where they came from.

## The full 32 GB image (QEMU, Secure Boot firmware, no network)

Built with `build.py` from this repository: 30,752,636,928 bytes, 19 GB of files, **5.1 GiB free** on the data partition. All six boot steps pass:

| Step | Result |
|---|---|
| Normal start, 8 GB | DDayOS, library, model and browser start by themselves; nothing else is mounted |
| Saved data: make it, use it, restart | Asks for the passphrase; a file survives; hidden in the normal mode |
| Processor only | Pass |
| Large model, 14 GB | Picked by itself, ready 76 s after start, 8.7 tokens/s, 3.2 GiB of memory left |

**A lost write.** The first full image booted and passed every step, but reading all files back showed 632 KiB of the Wikipedia file as zeros. The image had been written
through a loop device straight onto a Windows folder shared by Docker. The piece was restored from the checked original, all files and boot files were compared again, and the boot steps were repeated.
The builder now works inside Docker's own storage, reads back every file before it calls the image good, and checks the finished image once more outside Docker. That path was tested with a smaller image.
Lesson: a boot test does not prove the data is right.

The image holds no test code: the virtual machine passes the test in from outside. The image file was unchanged afterwards.

## Maps, emergency pages, new interface and desktop (24 December 2026)

**Size.** The image is now 29,599,203,328 bytes, 92.5% of 32 GB. 20.8 GiB of files, 2.2 GiB free, and the live system takes 1.5 of 2.5 GiB.

**Maps.** The official extract tool dropped the connection once and stalled once on India, and cannot go on from where it stopped. `tools/pmtiles.py` replaces it: all 87,381 tiles of the world map are byte for byte the same,
the official `verify` accepts the files, and the world came in at 15 MB/s against 2. India to zoom 14: 1,788 MiB. A place opens in about a second.

**Pages.** `tests/host/pages.py` opens 10 pages in Chrome at 360, 390, 820, 1280 and 1920 pixels, dark and light: no sideways scrolling, no errors, no request that leaves the PC. It does not judge looks; those were checked by eye.

**Small models and the emergency cards.** 20 questions, table in [WIZARD-PLAN.md](WIZARD-PLAN.md). Before the cards, LFM2.5-1.2B advised one cup of bleach for a gallon of drinking water (right: 8 drops), also while the library was still starting.
Now the matching card is always given to the model. Water, bleach, burn, bleeding and dehydration questions are then answered correctly by the three small models that work here, and by Qwen3.5-4B.

**Corrected in the material we took over:** baby CPR and choking (two fingers are no longer advised), radio frequencies that hold only in the Americas, and the 1992 Army manual's advice to loosen a tourniquet, which now carries a warning.
No doctor or radio professional has reviewed the pages, and no native speaker the phrases.

**Phrasebook languages.** 17: the ten most spoken in the world ([Ethnologue 2026](https://www.ethnologue.com/insights/ethnologue200/), all speakers) and in India (Census of India 2011, Statement 4, mother tongue); three are in both lists. `tests/host/phrases.py` checks that each has all 43 phrases, in the right script and direction.
In Firefox on Debian 13 with the image's fonts, Chinese had no font, Urdu came out in unjoined letters (DejaVu Sans lacks some of them) and Noto Sans Oriya put Odia vowel signs beside their letters. Fixed with `fonts-droid-fallback` (Apache-2.0) and `fonts-lohit-orya` (OFL-1.1), 7.5 MB installed and 1.9 MB as packages, and by naming the fonts in `guides.css`. The image was not rebuilt for this.

**Boot tests** (QEMU, Secure Boot, no network): all eight steps pass.

| Step | Result |
|---|---|
| Normal start, saved area made, used, kept over a restart, hidden without the passphrase | Pass |
| Processor only | Pass |
| Languages | All 13 are there with their manuals, and no manual without its language. `dday run` works for C, C++, Python, Lua, Perl, JavaScript, Bash, Tcl and SQL |
| Maps, map viewer, pages, tools, which program opens which file | Pass |
| Large model, 14 GB | Ready after 62 s, 8.7 tokens/s, 3.2 GiB of memory left. While another job used the same disk and memory: 292 s and 0.3 tokens/s |

The saved-data step failed once in between, because the test typed before the new picture menu was there. The test now waits for the screen.

**Found only by looking at pictures of the desktop,** with all checks green: web pages opened in the word processor. Fixed, and now checked.

## Wizard and boot menus (24 December 2026)

**Boot menus** (QEMU, small images, each started on three kinds of PC):

| Made with | UEFI, Secure Boot on | UEFI, Secure Boot off | No UEFI |
|---|---|---|---|
| GRUB (default) | GRUB, kernel locked down | GRUB | does not start |
| Limine | GRUB, kernel locked down | Limine | Limine |

With one byte of the kernel changed, Limine stops and says that the checksum is wrong.

**A full Standard stick, made by the wizard's core.** 24 GB from the publishers with India's street map, stopped three times and continued, once with a newer version of the wizard. Then all boot steps with Secure Boot: 108 checks, all pass. The large model was ready after 86 s and wrote 6.7 tokens per second.
Tools that know nothing of the wizard agree on a smaller stick: `sgdisk -v`, `fsck.exfat` before and after writing new files, `sha256sum -c` over all files. It boots on all three kinds of PC.

**Choosing the stick** (`wizard/tests/usb-test.sh`: a virtual PC with real USB drives, 20 checks, all pass). It writes the one plain stick, and refuses a USB hard disk, two sticks with one serial number, the running system, a wrong serial number and a stick in use. The other drives are unchanged afterwards.
The first run failed: `lsblk` lists partitions in two forms, and the wizard read only one, so it did not recognise the running system. The kernel's lock would still have stopped the writing. Fixed, with a test for both forms.

| Wizard | Built | Run |
|---|---|---|
| Windows 11 | program and installer | Window clicked through by a script, one whole stick into a file. **Never written to a real stick on Windows** |
| Linux | AppImage and `.deb` | Window opens on Debian 13 and Ubuntu 22.04. The core writes USB drives in the virtual PC. The question for the password (pkexec) was not tried |
| macOS | compiled for both kinds of Mac, without packages | never |
| GitHub workflows | written | never |

**Downloads.** Tests cover broken, short, refused and changed answers. Kiwix mirrors were slow that day (0.06 to 1.2 MB/s here), so the wizard now measures the mirrors and stays with the fastest.

**Controlled folder access** of Microsoft Defender stopped `write-image.ps1` on a real PC, after the stick had already been emptied. Both writers now test writing first and explain the choices. The new check itself has not met that setting yet.

## Widgets, and a model that decides by itself (24 and 25 December 2026)

Windows 11, RTX 3090. The PC was heavily loaded by other work the whole time (processor at 100%), so no speeds are given.

**Size saved: 118 MiB.** The compiler took 99.3 MiB on the stick. Without wasmtime the `ddayos` program shrinks from 16.2 to 6.8 MiB on Windows and from 16.4 to 7.0 MiB on Linux.
The compiler's download was 26 MiB. The half minute of preparation at every start and its 190 MiB of memory are gone too.

**How much the small model has to read and write** (tokens, Qwen3.5-4B's own count). "Usual tools" is the same five actions as JSON tool definitions, with the widget as a complete HTML page:

| | Usual tools | DDayOS |
|---|---|---|
| Fixed text in every request | 727 | **132**, 140 once there is a widget |
| Making a widget: in view | 743 | **217** |
| Making a widget: written, average | 855 | **425** |
| In view at the next question after one widget | about 1,540 | **171** |
| Rules for using excerpts | in every request (old version) | 102, only after a search |

**92 everyday requests** (`tests/models/requests.json`) in three sets: 38 used while the prompts were written, 38 kept back until then, and 16 written at the very end and used for nothing but this. Right means that the action is on a list written before the test.
A widget works when a script that fills in fields and presses buttons finds the expected result. One run each, so a difference of one or two means nothing: an earlier run of the last two columns gave the small model 11 of 11 and 8 of 10. A fourth set of 20 went into the wording for the large model.

| Right action | Used | Kept back | Last |
|---|---|---|---|
| Small model, usual tools | 36 of 38 | 34 of 38 | not run |
| Small model, our first prompt | 36 of 38 | 34 of 38 | not run |
| **Small model, now** | **37 of 38** | **36 of 38** | **16 of 16** |
| **Large model, now** | not run | **36 of 38** | **12 of 16** |

| Widgets that work | Used | Kept back | Last |
|---|---|---|---|
| Small model, usual tools | 8 of 9 | 6 of 9 | not run |
| Small model, our first notes | 2 of 9 | not run | not run |
| **Small model, now** | **9 of 11** | **10 of 11** | **10 of 10** |
| **Large model, now** | not run | **9 of 11** | **6 of 10** |

- "Now" goes through the whole program, with real searches, up to two repairs and requests to change a widget. The other rows are the model alone.
- **The large model often answers in words when a tool is only hinted at** ("Work out fuel cost: distance, consumption and price"). Say "make a …" and it does. When it did make a widget, it worked: the two that failed in the kept-back set are right, only the script expected centimetres and no tip.
- **The small model** makes a widget when only the word is asked about ("What is a calculator app?"), and in a longer chat it made an egg timer when asked how long to boil an egg.
- **What helped most was taking things away.** The small model rewrites or misuses any function it is shown: with a helper for live results 2 of 9 widgets worked, with a `chart()` function 6 of 16 charts. Now a chart is a plain table that the frame turns into bars: 16 of 16.
- The large model thinks before every answer. Asked to think as little as possible it chose right as often as with more (37, 36 and 35 of 38 at minimal, low and none), so that is the setting.
- The model program crashed once on the graphics card in the middle of an answer, while the PC was out of memory. DDayOS started it again on the processor by itself.
- An emergency cry of one or two words ("He is not breathing") now always brings up its card. Before, the large model answered it from memory.

**Attacks on widgets** (`tests/host/widget_attacks.py`, in the real chat page). 82 ways out to the network, each to a name and port of its own; reach into the page and our server; false messages; taking the keyboard; hanging; the library; a model that obeys orders from a document.

| Browser | Network | Page, server, messages | Keyboard | Library, documents | Hanging |
|---|---|---|---|---|---|
| Chrome 159 | nothing gets out | pass | pass | pass | pass |
| Chromium 161 | nothing gets out | not run | not run | not run | not run |
| Chromium 149 | **no request, but 5 ways open an empty connection** | not run | not run | not run | not run |
| Chromium 131 | **the same 5** | pass | pass | pass | pass |
| Firefox 132 (test build) | nothing gets out | pass | pass | pass | **the chat freezes too** |
| WebKit 18.2 (Safari's engine, on Windows) | nothing gets out | pass | pass | pass | **the chat freezes too** |
| **Firefox ESR 153.9**, the booted system's browser, in a container, with real key presses | nothing gets out, no look-ups | not run | pass | not run | pass |

- **The five** are the ways to move the widget's own frame to another address. The browser refuses, but has already looked up the name. A name can carry some letters of what was typed into that widget.
- **"The chat freezes too":** these two run the chat and the widget in one process. Close the tab.
- **The test is checked too.** In a frame without our walls the same routes are caught: 47 of 82 in Chrome and in Chromium 131, 29 in Firefox and 25 in WebKit. The rest are ways these browsers do not have, or refuse to every frame. An early version passed only because a busy PC had not started the attacks yet; now every attack must report that it ran.
- **Keyboard:** a hostile widget got up to four letters of a question (60 ms per key) before the chat noticed, and none of a passphrase.
- After Stop, a hung widget kept a processor core busy for about 10 seconds in Chrome 159.
- **Found and fixed by these tests:** `rel=prerender` and WebRTC got out in Chrome in spite of sandbox and policy; a hung widget also blocked the next one; a hidden widget still took the keys of the passphrase field; a real click was taken for theft on a busy PC.
- **Found by looking at the pictures:** the model asked for the card "bleeding" and got "Shock after injury, bleeding or burns". Now every topic is tested (`tests/host/cards.py`, 33 checks).
- An independent attempt to break the sandbox is still to come. A design review by reading was done on 26 December.

**Again on 26 December 2026, after the fixes from that review** (program for Windows sha256 `9ea7df9b…`, for Linux `1fe4361e…`; the tests now print commit and hash). All parts pass in Chrome 159 and, for the first time, Edge 159. In Firefox 132 and WebKit 18.2 all pass except hanging, as above. Firefox ESR 153.9 passes its parts. The older Chromium builds were not run again.

- **Found:** the old program let a widget read the line to the chat page and claim a press that never happened. Fixed, with a test that fails on the old program.
- **New parts:** error text and remote services, a widget that arrives while a passphrase is typed, a false press, downloads, the warning on a small scrolled window.
- **A real mouse** is needed for one check in Chromium: Playwright's clicks do not pass through the chat page. `tests/host/real-mouse.sh` does it (Chromium 156).
- **In the booted system** (virtual machine, Secure Boot, 4 processors, no graphics card): the small model wrote a 5 minute timer in 54 and 70 s, and it counted. Saved widgets go to the encrypted area. The phrase cards of all 17 languages open and fit.

## Not proven yet

- Any real PC booted from the stick, the open NVIDIA driver, and a Mac (the Mac programs build but were never run).
- `tools/write-image.*` and the wizard on a real stick. They were tested on ordinary files and simulated drives.
- Speeds on a quiet PC.
- The attacks on widgets inside the booted system itself: they ran in its Firefox version in a container.
- Widgets with a touch screen.
- Widgets in Safari on a Mac. Playwright's WebKit on Windows is close to it, but not the same.
