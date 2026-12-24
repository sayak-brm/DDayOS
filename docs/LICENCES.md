# Licences: what may be done with each part

**This is not legal advice.** It is a reading of the publishers' own pages by people who are not lawyers. "Says" marks what a source states. "Our reading" marks what we conclude from it.
Every page was read on 24 and 25 Dec 2026. The verdicts are also in `tools/licences.json`, the data of `tools/licence_bundle.py`, which stops when a part may not go where you want to send it.

Three cases differ:

1. **Use it:** you make a stick for yourself. The wizard fetches each part from its publisher.
2. **Base pack:** what this project publishes on GitHub: the boot system and the programs.
3. **Hand out a stick:** you give somebody a finished stick, or an image of one.

## May I?

**yes** = we found nothing against it, if you keep the texts in `licenses/` together with the part. **no** = a source forbids it, or gives no permission.

| Part | Use it | In the base pack | Hand out a stick | What to know |
|---|---|---|---|---|
| Debian system without the five firmware packages below | yes | yes, with source | yes, with source | GPL: offer the source |
| Five old firmware packages | yes | **no** | **no** | See "Firmware" |
| Limine, shim, GRUB | yes | yes, with source | yes, with source | |
| kiwix-serve, libgomp | yes | yes, with source | yes, with source | GPL: offer the source |
| llama.cpp, YoWASP clang, map programs, DDayOS | yes | yes | yes | Notices only |
| Safe drinking water card (EPA text) | yes | yes | yes, not for sale | EPA names "non-commercial, scientific and educational purposes" |
| Maps (OpenStreetMap) | yes | not in it | yes | Name the source, keep the ODbL |
| Wikipedia, Stack Exchange, Arch wiki, Appropedia, OWASP | yes | not in it | yes | Name the source, keep the licence |
| Open Data Structures | yes | not in it | yes | Name the author |
| DevDocs manuals, except man pages | yes | not in it | yes | Each names its own licence. Git: offer the source |
| DevDocs man pages | yes | not in it | **no** | Many projects, many licences |
| US government guides, Beard 1914 | yes | not in it | yes | Free in the USA; other countries may differ |
| Qwen3.5 4B | yes | not in it | yes | Apache-2.0 |
| LFM2.5 1.2B | yes, see below | not in it | yes, with the licence | Not for commercial use at 10 million dollars of revenue a year or more |
| Inkling 2 Mini | yes, within the use policy | not in it | yes, with the policy | You answer for those you give it to |
| NHS medicines | yes | not in it | **no** | A picture in it is on the NHS list of things not licensed |
| Military medicine (irp.fas.org) | yes | not in it | **no** | Two books hold parts with all rights reserved |
| CD3WD | see below | not in it | **no** | Books of many publishers, no licence stated |
| zimgit: water, medicine, food, knots | see below | not in it | **no** | Some documents say all rights reserved, others say nothing |
| zimgit: disaster | **ask yourself**, see below | not in it | **no** | Holds a commercial book which, by its title, was copied from a download site |

If you hand out a stick, take the **no** parts out first. `python tools/licence_bundle.py FOLDER --audience share` lists them.


## Base pack

### GPL programs: the source must be offered beside the download

- **GPL 3, section 6d, says** ([text](https://www.gnu.org/licenses/gpl-3.0.html)): "the Corresponding Source may be on a different server (operated by you or a third party) that supports equivalent copying facilities, provided you maintain clear directions next to the object code". And: "you remain obligated to ensure that it is available for as long as needed to satisfy these requirements."
- **GPL 2, section 3, says** ([text](https://www.gnu.org/licenses/old-licenses/gpl-2.0.html)): offering a download counts when you offer "equivalent access to copy the source code from the same place". The other ways are to send the source along (3a), or a written offer "valid for at least three years" (3b).
- **The FSF's questions and answers on GPL 2 say** ([page](https://www.gnu.org/licenses/old-licenses/gpl-2.0-faq.html), "Can I put the binaries on my Internet server and put the source on a different Internet site?"): a link counts as the same place "if you make arrangements with another site to keep the necessary source code available". But "it is not enough to find some site that happens to have the appropriate source code today, and tell people to look there" and "you need to make a positive arrangement with the other site".
- **How long:** the FSF says "for as long as you distribute the object code" ([GPL 3 questions](https://www.gnu.org/licenses/gpl-faq.html#SourceAndBinaryOnDifferentSites)). The three years belong only to the written offer.
- **Same version:** "not an older version and not a newer version" ([same page](https://www.gnu.org/licenses/gpl-faq.html#AnonFTPAndSendSources)).

**Our reading:** a link to a dated `snapshot.debian.org` address fits GPL 3 while that site keeps the files. It is **not enough by itself for programs under GPL 2 only**: the Linux kernel, TestDisk and Memtest86+ are such programs, and we have no arrangement with that site.
The snapshot site also [removes packages](https://snapshot.debian.org/removal/) that turn out not to be distributable. So **put a copy of the sources in the same GitHub release** and leave it there as long as the binaries are there. For the build of 24 Dec 2026 that is 900 Debian source packages and 16 other files, 6.3 GB, in four files. GitHub allows this: "Up to 1000 release assets", each "under 2 GiB", and "no limit on the total size of a release" ([GitHub](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases)).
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
| kiwix-tools 4.0.0 | [GPL-3.0-or-later](https://github.com/kiwix/kiwix-tools/blob/4.0.0/README.md), with libkiwix 15.0.0 (GPL-3.0-or-later) and libzim (GPL-2.0-or-later) built in | Text of GPL 3, and the source of **every** library built in. The programs themselves report their versions (`kiwix-serve --version`): libzim **9.9.1** and Xapian 1.4.23, not the libzim 9.4.0 of the release notes. Kiwix's [build recipe r_122](https://github.com/kiwix/kiwix-build/tree/r_122) names them: Xapian, libmicrohttpd, ICU, curl, zlib, xz, zstd, pugixml, Mustache, docopt, libmagic. The downloads contain no licence file at all, so we add the texts |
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
| `firmware-ivtv` | Hauppauge TV capture cards | Same kind of agreement as `ipw2x00` | Same. Debian's own package asks "Do you agree to the Hauppauge End-User Firmware License Agreement?" before it installs (tried on 25 Dec 2026) |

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

## Documents

### The zimgit sets

openZIM, which makes these files, names the author as "Various" or "Zimgit" and states no licence. We read the list of documents in each file and the first pages of all 107 different PDFs. We did not find a page that says where the collections came from or who cleared them (searched: the ZIM files, openZIM's request list, GitHub).

| Set | Documents | What is inside |
|---|---|---|
| Disaster, 2024-05 | 108 | **"AppNee.com.SAS.Survival.Handbook.2nd.Edition"**: the whole SAS Survival Handbook (Collins, 2009), under the name of a download site. Its page 3 says "All rights reserved. No part of this publication may be reproduced ... without the prior permission of the publishers". Also the SAS Self-Defense Handbook, three Foxfire books (the first says "All Rights Reserved"), Urban Foraging ("All rights reserved. No part of this work may be reproduced"), a leather book (Edwards 1984), and almost everything of the other four sets. The rest: manuals of the US Army, Marines and FEMA, state hunting guides, garden leaflets |
| Medicine, 2024-08 | 12 | Emergency War Surgery, FM 4-25.11, the HHS influenza plan and a Marine Corps course are US government works. Three Hesperian books (Where There Is No Doctor, Where There Is No Dentist, A Book for Midwives) may be copied "provided the parts reproduced are distributed free or at cost--not for profit". Survival and Austere Medicine may be "copied and distributed freely as long as the entire text and all disclaimers and copyright notices remain intact", not "included in any commercial collections". The wound closure manual belongs to Ethicon and gives no permission. The knots file is by Johnson & Johnson |
| Food, 2025-04 | 17 | The USDA canning guide is a US government work. Agrodok 12 (Agromisa): "No part of this book may be reproduced in any form". FAO booklet: free copies for non-commercial use on request. Recipe collections and university leaflets without a licence |
| Knots, 2024-08 | 11 | Verrill 1917 is a Project Gutenberg book, FM 5-125 a US government work. Gibson: "Copyright 1961, 1963 ... All rights reserved". Adamides and scout leaflets: no licence found |
| Water, 2024-08 | 7 | EPA and USGS papers are US government works. Safe Water School may be "cited, copied, translated" with its source named. Michigan State University, Washington State, and two texts without a clear author: no permission found |

**Our reading:** none of the five may be handed out as a whole. For your own stick you fetch a public file from Kiwix. Whether you may keep a copy of a commercial book from it depends on your country's law. **We advise taking the disaster set out of the presets:** the wizard should not point people to it, and most of its free parts are elsewhere on the stick.

### CD3WD

- The project calls itself "a non-profit initiative that provides free access to a vast library of technical documents" and looks for "help with distributing this information for free-of-charge in-country distributors" ([cd3wdproject.org](https://cd3wdproject.org/)).
- It states no licence. The [request at openZIM](https://github.com/openzim/zim-requests/issues/1543) quotes only that sentence in the licence field.
- Pages inside name other owners, for example "© FAO 1981" and "© Copyright South Pacific Commission, 1986".

**Our reading:** the project invites free sharing, but it cannot give away the rights of FAO and others. Not for handing out.

### Military medicine from irp.fas.org

- 25 documents. [The site](https://irp.fas.org/) says it is an archive of "official and unofficial resources" and "no longer actively maintained". It states no licence for them (searched: the site, fas.org).
- Most are manuals of the US Army, Navy and Health Department, many marked "distribution is unlimited".
- **Military Dermatology** and **War Psychiatry** say: "CERTAIN PARTS OF THIS PUBLICATION PERTAIN TO COPYRIGHT RESTRICTIONS. ALL RIGHTS RESERVED." **FM 21-11** says: "This publication contains copyrighted material."

**Our reading:** the other 22 could be handed out one by one. The file as a whole may not.

### NHS medicines

[NHS terms, section 3](https://www.nhs.uk/our-policies/terms-and-conditions/):

- The words are under the Open Government Licence v3.0, "including commercially", with extra terms.
- For an unchanged copy that is not refreshed: name the source as "Information from the NHS website" with "as at" and the date, at every use. Also say that it "is licensed under the Open Government Licence v3.0". No separate charge for it, no hint that the NHS endorses you.
- Not included: "any logos, visuals, image rights". A [list](https://www.nhs.uk/our-policies/terms-and-conditions/content-not-licensed-for-re-use/) names pictures and videos "not licensed for re-use" and warns that it may be incomplete.
- Our file of September 2026 holds the picture "A fingertip unit of cream" from the page on hydrocortisone skin cream, which is on that list, and three videos.

**Our reading:** without pictures, logo and videos the set could be handed out. As it is, not.

### Wikipedia and other wikis

- **Wikipedia:** [CC BY-SA 4.0](https://en.wikipedia.org/wiki/Wikipedia:Reusing_Wikipedia_content). Give "a hyperlink (where possible) or URL to the page", or a list of authors, and the licence. "Each media file has its own information page": pictures in the `maxi` set have their own licences.
- **Stack Exchange:** [by date](https://stackoverflow.com/help/licensing). Before 8 Apr 2011: CC BY-SA 2.5. From then until before 2 May 2018: CC BY-SA 3.0. From 2 May 2018: CC BY-SA 4.0. All three texts are in `licenses/`.
- **Arch wiki:** "GNU Free Documentation License 1.3 or later unless otherwise noted" ([footer](https://wiki.archlinux.org/title/ArchWiki:Copyrights)).
- **Appropedia:** "CC-BY-SA-4.0 unless otherwise noted" ([page](https://www.appropedia.org/Appropedia:Copyrights)). **OWASP cheat sheets:** [CC BY-SA 4.0](https://github.com/OWASP/CheatSheetSeries/blob/master/LICENSE.md).
- **Open Data Structures:** "a Creative Commons Attribution License. Users are free to copy, distribute, use, and adapt the text and source code, even commercially" ([site](https://opendatastructures.org/)). The version, 2.5 Canada, is the one recorded earlier in `manifest.lock`; not checked again.

### DevDocs, set by set

Read at the foot of the pages inside each file. DevDocs' own code is MPL-2.0; it asks that files made with it name DevDocs ([COPYRIGHT](https://github.com/freeCodeCamp/devdocs/blob/main/COPYRIGHT)).

| Sets | Licence stated |
|---|---|
| CSS, DOM, HTML, HTTP, JavaScript | "MDN contributors. Licensed under the Creative Commons Attribution-ShareAlike License v2.5 or later" |
| C, C++ | "cppreference.com. Licensed under the Creative Commons Attribution-ShareAlike Unported License v3.0" |
| Bash, GNU Make, GCC | "GNU Free Documentation License"; GCC names version 1.3 |
| Git | "GNU General Public License version 2". Handing it out means offering its source, as with programs |
| Node.js | "MIT License" |
| Perl | "GNU General Public License version 1 or later, or the Artistic License" |
| Python | "PSF License" |
| SQLite | "SQLite is in the Public Domain" |
| Tcl/Tk | "Licensed under Tcl/Tk terms" ([text](https://github.com/tcltk/tcl/blob/main/license.terms)) |
| jq | Nothing found in the file. [jq says](https://github.com/jqlang/jq/blob/master/COPYING): documentation CC BY 3.0 |
| Lua | Nothing found in the file. [Lua says](https://www.lua.org/license.html): MIT, "Copyright © 1994-2026 Lua.org, PUC-Rio" |
| Linux man pages | Only "..." is stated. The pages come from many projects. Pages ending in `p` are reprinted from the POSIX standard with [permission given to the man-pages project](https://git.kernel.org/pub/scm/docs/man-pages/man-pages-posix.git/plain/man-pages-posix-2017/POSIX-COPYRIGHT) |

**Our reading:** all but the man pages may be handed out. The booted system has Debian's own man pages anyway, with their licences.

### US government guides

- [17 USC 105](https://www.law.cornell.edu/uscode/text/17/105): no copyright in the USA for works of the US government. [USA.gov](https://www.usa.gov/government-copyright): "the work may be protected under the copyright laws of other jurisdictions". Do not suggest endorsement.
- **EPA:** "These documents may be freely distributed and used for non-commercial, scientific and educational purposes. Commercial use ... may be protected" ([page](https://www.epa.gov/web-policies-and-procedures/epa-disclaimers)). The same page says that its texts "do not necessarily apply to any particular work" unless stated there.
- **FEMA photos:** "In general, FEMA imagery, video and audio materials are not copyrighted" ([FEMA](https://www.fema.gov/faq/add-fema-widget-video-photo-audio-my-website)). It points to a page of guidelines that we could not open. *Are You Ready?* holds no copyright note in its text; for its photos, nothing more was found.
- We searched the text of all twelve guides for the word "copyright". Only Beard's book has it: 1914, free in the USA, with the Project Gutenberg licence inside. A scanned page without text would not show up.

## Maps

- [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/), section 4.2: whoever passes on the database, or one made from it, must do so under the ODbL, include the licence "or its Uniform Resource Identifier", and keep the notices. Section 4.6: offer the whole changed database or the method of the change.
- Protomaps calls its tiles "Produced Works" that "must visibly attribute © OpenStreetMap" ([README](https://github.com/protomaps/basemaps/blob/main/README.md)). A changed version must not be called Protomaps.
- OpenStreetMap's [guideline](https://osmfoundation.org/wiki/Licence/Attribution_Guidelines): the credit in a corner of the map, and for databases the notice in "a relevant directory".
- **New:** the land cover layer comes from [ESA WorldCover](https://esa-worldcover.org/en/data-access), CC BY 4.0. It asks for "© ESA WorldCover project [year] / Contains modified Copernicus Sentinel data ([year]) processed by ESA WorldCover consortium".

**Our reading:** a region file holds map data, not a picture, so we treat it as a database under the ODbL. The map shows the OpenStreetMap credit already, and the method is public (`tools/pmtiles.py`). The ESA credit is now on the licence page. It should also be added to the map itself (`host/ui/map.js`; not changed here).

## Models

- **Inkling 2 Mini:** Apache-2.0 on its [model page](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF), and the [Model Acceptable Use Policy](https://thinkingmachines.ai/model-acceptable-use-policy/) of 15 Jul 2026. The policy binds whoever uses or downloads the model. You must not "assist, permit, or enable any third party" to do what it forbids, and "If you permit others to use the Model Materials through your products or services, you are responsible for their compliance as well". Whoever offers the model to others must disclose "known material limitations or risks". Among the forbidden uses: "unauthorized or unlicensed professional practice or advising — including medical, legal, or financial advice".
  **Our reading:** passing it on is allowed. Put the policy with it (`licenses/Inkling-use-policy.txt`) and keep the note in the chat that the model can be wrong. The medical limit matters for a survival stick: the answers must stay quotations from the library, not a doctor's advice.
- **LFM2.5 1.2B:** [LFM Open License 1.0](https://huggingface.co/LiquidAI/LFM2.5-1.2B-Instruct-GGUF/blob/main/LICENSE). Passing it on: "You must give any other recipients of the Work ... a copy of this License", and mark changed files. "Any Commercial Use ... by a Legal Entity that exceeds the Threshold is not licensed"; the threshold is a yearly revenue of 10 million US dollars. So a company of that size must not get the lite preset for commercial use.
- **Qwen3.5 4B:** Apache-2.0 ([model page](https://huggingface.co/unsloth/Qwen3.5-4B-GGUF)).

## Not found, and where we looked

| Question | Looked at |
|---|---|
| Who put the zimgit sets together, and with what permission | The ZIM files, openZIM's requests on GitHub, a web search |
| A licence for CD3WD or for the irp.fas.org page | Both sites, the ZIM files, openZIM's requests, a web search |
| FEMA's current photo guidelines | fema.gov (pages missing or refused), a web search. Only the short answer quoted above |
| The rights to single documents in the zimgit sets that name no owner | The first 12 pages of each PDF |
| Which exact xz version is in the Windows build of kiwix-serve | The program says 5.2.11, Kiwix's recipe says 5.2.6. Under free licences without a duty to offer source |
| Patents on sound and film formats (ffmpeg) | Not looked at: not a question of licences |
