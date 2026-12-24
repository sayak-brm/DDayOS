# Licences: what may be done with each part

**This is not legal advice.** It is a reading of the publishers' own pages by people who are not lawyers. "Says" marks what a source states. "Our reading" marks what we conclude from it.
Every page was read on 24 and 25 Dec 2026. The verdicts are also in `tools/licences.json`, the data of `tools/licence_bundle.py`, which stops when a part may not go where you want to send it.

Three cases differ:

1. **Use it:** you make a stick for yourself. The wizard fetches each part from its publisher.
2. **Base pack:** what this project publishes on GitHub: the boot system and the programs.
3. **Hand out a stick:** you give somebody a finished stick, or an image of one.

*(The table follows when every part is checked.)*

## Base pack

### GPL programs: the source must be offered beside the download

- **GPL 3, section 6d, says** ([text](https://www.gnu.org/licenses/gpl-3.0.html)): "the Corresponding Source may be on a different server (operated by you or a third party) that supports equivalent copying facilities, provided you maintain clear directions next to the object code". And: "you remain obligated to ensure that it is available for as long as needed to satisfy these requirements."
- **GPL 2, section 3, says** ([text](https://www.gnu.org/licenses/old-licenses/gpl-2.0.html)): offering a download counts when you offer "equivalent access to copy the source code from the same place". The other ways are to send the source along (3a), or a written offer "valid for at least three years" (3b).
- **The FSF's questions and answers on GPL 2 say** ([page](https://www.gnu.org/licenses/old-licenses/gpl-2.0-faq.html), "Can I put the binaries on my Internet server and put the source on a different Internet site?"): a link counts as the same place "if you make arrangements with another site to keep the necessary source code available". But "it is not enough to find some site that happens to have the appropriate source code today, and tell people to look there" and "you need to make a positive arrangement with the other site".
- **How long:** the FSF says "for as long as you distribute the object code" ([GPL 3 questions](https://www.gnu.org/licenses/gpl-faq.html#SourceAndBinaryOnDifferentSites)). The three years belong only to the written offer.
- **Same version:** "not an older version and not a newer version" ([same page](https://www.gnu.org/licenses/gpl-faq.html#AnonFTPAndSendSources)).

**Our reading:** a link to a dated `snapshot.debian.org` address fits GPL 3 while that site keeps the files. It is **not enough by itself for programs under GPL 2 only**: the Linux kernel, TestDisk and Memtest86+ are such programs, and we have no arrangement with that site.
The snapshot site also [removes packages](https://snapshot.debian.org/removal/) that turn out not to be distributable. So **put a copy of the sources in the same GitHub release** and leave it there as long as the binaries are there. GitHub allows this: "Up to 1000 release assets", each "under 2 GiB", and "no limit on the total size of a release" ([GitHub](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases)).
`tools/licence_bundle.py --fetch-sources` lists and downloads exactly what is needed.

Two mistakes in the old `SOURCES.md`, now corrected by the tool:

- Security updates come from a separate archive (`debian-security`), so one `debian` address does not cover every package. The tool asks the snapshot site for each file.
- A binary package's name and version often differ from those of its source (`libc6` is `glibc`; `+b1` marks a rebuild). And some packages carry code of others, which Debian records as `Built-Using`. The kernel package is one: its own source holds only signatures, the real source is `linux`.

### Each program

| Part | Licence, and where it is stated | What the base pack needs |
|---|---|---|
| Linux kernel | GPL version 2, with files under other terms, [Debian copyright file](https://metadata.ftp-master.debian.org/changelogs/main/l/linux/stable_copyright) | Text of GPL 2, source package `linux` |
| GRUB | GPL-3.0-or-later, [Debian copyright file](https://metadata.ftp-master.debian.org/changelogs/main/g/grub2/stable_copyright) | Text of GPL 3, source packages `grub2` and `grub-efi-amd64-signed` |
| shim | BSD-2-Clause, and more for the parts inside it, [Debian copyright file](https://metadata.ftp-master.debian.org/changelogs/main/s/shim/stable_copyright) | Its notices. No duty to offer source; we list `shim` and `shim-signed` anyway |
| Limine 12.12.0 | BSD-2-Clause, [COPYING](https://github.com/limine-bootloader/limine/blob/v12.12.0/COPYING) | The notice, already at `boot/limine/LICENSE` on the boot partition |
| kiwix-tools 4.0.0 | [GPL-3.0-or-later](https://github.com/kiwix/kiwix-tools/blob/4.0.0/README.md), with libkiwix 15.0.0 (GPL-3.0-or-later) and libzim (GPL-2.0-or-later) built in | Text of GPL 3, and the source of **every** library built in. Kiwix's [build recipe r_122](https://github.com/kiwix/kiwix-build/tree/r_122) names them: Xapian, libmicrohttpd, ICU, curl, zlib, xz, zstd, pugixml, Mustache, docopt, libmagic. The downloads contain no licence file at all, so we add the texts |
| llama.cpp b13633 | MIT, with [other parts](https://github.com/ggml-org/llama.cpp/tree/b13633/licenses) under MIT, Apache-2.0 and similar | Texts |
| YoWASP clang | [LLVM](https://github.com/llvm/llvm-project/blob/main/llvm/LICENSE.TXT): Apache-2.0 with LLVM exception; [wasi-libc](https://github.com/WebAssembly/wasi-libc/blob/main/LICENSE): several permissive licences; packaging: ISC (`package.json`) | Texts. The download has none |
| libgomp 10.2.1-6 | GPL-3.0-or-later with [GCC Runtime Library Exception](https://github.com/gcc-mirror/gcc/blob/releases/gcc-14/COPYING.RUNTIME). The exception covers programs built with it, not the library itself | Texts, source package `gcc-10` 10.2.1-6 |
| Map icons (`protomaps-assets`) | "derived from [MIT-licensed tangrams/icons](https://github.com/tangrams/icons/blob/master/LICENSE.md)", says the [README](https://github.com/protomaps/basemaps-assets/blob/main/README.md). Fonts: OFL-1.1 | Texts of both |
| TestDisk 7.2 | GPL, "version 2 dated June, 1991", with no "or later", [Debian copyright file](https://metadata.ftp-master.debian.org/changelogs/main/t/testdisk/stable_copyright) | As the kernel |
| exfatprogs | GPL-2.0-or-later, [Debian copyright file](https://metadata.ftp-master.debian.org/changelogs/main/e/exfatprogs/stable_copyright) | As the kernel |
| 7-Zip | LGPL-2.1-or-later, some files with other free terms, [Debian copyright file](https://metadata.ftp-master.debian.org/changelogs/main/7/7zip/stable_copyright). Debian leaves out the RAR code, which is "under the non-free unRAR license restriction" | Source. The portable copy from 7-zip.org would contain the RAR code, so its terms differ |

The licence of each Debian package is on the booted system in `/usr/share/doc/PACKAGE/copyright`, which travels inside the pack.

### Firmware

The live system holds 35 packages from Debian's `non-free-firmware` area and three free firmware packages. Debian's [policy](https://www.debian.org/doc/debian-policy/ch-archive.html) says such packages may have "restrictions on modification or other limitations"; each file has its own terms.
Read: the copyright files inside our own image, the same text as Debian's ([firmware-nonfree](https://metadata.ftp-master.debian.org/changelogs/non-free-firmware/f/firmware-nonfree/stable_copyright), 6,700 lines).

**Most say the same thing:** you may pass the files on unchanged, in binary form, with the copyright notice and licence, for use with the maker's own hardware, without reverse engineering. That fits the base pack, because the copyright files are in it. We found no file that forbids passing on altogether (we searched all the texts for such clauses and read the strict ones in full). **Five packages are a problem. All five are for old or rare hardware (the dates are our estimate):**

| Package | For | What its file says | Our reading |
|---|---|---|---|
| `firmware-zd1211` | ZyDAS USB Wi-Fi sticks, about 2006 | Licence GPL-2+, but "there is no freely available source code for the firmware" ([file](https://metadata.ftp-master.debian.org/changelogs/non-free-firmware/z/zd1211-firmware/stable_copyright)) | We cannot offer the source the GPL asks for. Debian's kernel team leaves out other files for just this reason |
| `dahdi-firmware-nonfree` | Telephone line cards | On the Octasic file: "This is NOT a general license. This is a copy of a license granted by Octasic Inc. to Xorcom Inc." ([file](https://metadata.ftp-master.debian.org/changelogs/non-free-firmware/d/dahdi-firmware/stable_copyright)). The packager adds that it "generally" allows free redistribution | Not granted to us |
| `bluez-firmware` | Two old Bluetooth chips | "The BlueZ project has permission from Broadcom Corporation to distribute this firmware in conjunction with the BlueZ tools" ([file](https://metadata.ftp-master.debian.org/changelogs/non-free-firmware/b/bluez-firmware/stable_copyright)) | Granted to another project, for use with tools our image does not have |
| `firmware-ipw2x00` | Intel Centrino Wi-Fi, 2003 to 2005 | Passing on "only under a license agreement with terms at least as restrictive", and "contingent upon your installation of this Agreement in its entirety in the same directory as the Software" | Whoever downloads would have to agree first |
| `firmware-ivtv` | Hauppauge TV capture cards | Same kind of agreement as `ipw2x00` | Same |

`tools/licence_bundle.py --audience base-pack` stops when one of the five is in the package list. `image/build-live.sh` now takes them out (**provisional**, one line to undo).

Conditions worth knowing in the rest:

- **Intel, AMD processor updates** ([Intel](https://metadata.ftp-master.debian.org/changelogs/non-free-firmware/i/intel-microcode/stable_copyright), [AMD](https://metadata.ftp-master.debian.org/changelogs/non-free-firmware/a/amd64-microcode/stable_copyright)): notice and licence must go along. AMD adds US export rules.
- **NVIDIA** (`firmware-nvidia-graphics`, `firmware-nvidia-tesla-535-gsp`): only "for use on operating systems distributed under the terms of an OSI-approved open source license", unmodified, with the licence.
- **Broadcom Wi-Fi** (`firmware-brcm80211`): "complete, unmodified", "only for use with a Broadcom Product", with the agreement. It names countries the files may not go to.
- **Conexant and some others** (`firmware-misc-nonfree`): "not as a part of the Linux kernel or in any other form which would require these files themselves to be covered by the terms of the GNU General Public License". Separate files, as Debian ships them, are fine in our reading.

### The name Debian

[Debian's trademark policy 2.0](https://www.debian.org/trademark) says you may "make true factual statements about Debian", and may not use the name "as the name of a product or service" or in a way that suggests endorsement.
It asks for two things: name the owner of the mark, and a disclaimer of affiliation "on your website and on all related printed materials". The logo must not be part of a product logo.

**Our reading:** "DDayOS on Debian 13" and "based on Debian" are fine. The sentence below belongs in the README and on every licence page; the tool writes it on its page:
> DDayOS is not affiliated with Debian. Debian is a registered trademark owned by Software in the Public Interest, Inc.
