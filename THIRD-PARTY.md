# Third-party parts

None of these files are in this repository. `build.py` fetches them from their publishers and checks each one against `manifest.lock`.
**Before you give a finished stick or image to anyone else**, read section 10 of [SPEC.md](SPEC.md): some parts state no licence, some forbid commercial use, and GPL parts oblige you to offer source.

| Part | Version | MiB | Licence |
|---|---|---|---|
| llama.cpp-win-x64 | b13633 | 30 | MIT (Windows build adds LLVM OpenMP, Apache-2.0 with LLVM exception) |
| llama.cpp-linux-x64 | b13633 | 28 | MIT (Windows build adds LLVM OpenMP, Apache-2.0 with LLVM exception) |
| llama.cpp-mac-arm64 | b13633 | 17 | MIT (Windows build adds LLVM OpenMP, Apache-2.0 with LLVM exception) |
| kiwix-tools-win-x64 | 4.0.0 | 18 | GPL-3.0-or-later; bundles ICU (Unicode licence) |
| kiwix-tools-linux-x64 | 4.0.0 | 28 | GPL-3.0-or-later; bundles ICU (Unicode licence) |
| kiwix-tools-mac-arm64 | 4.0.0 | 10 | GPL-3.0-or-later; bundles ICU (Unicode licence) |
| kiwix-tools-mac-x64 | 4.0.0 | 10 | GPL-3.0-or-later; bundles ICU (Unicode licence) |
| libgomp-linux-x64 | 10.2.1-6 | 0 | GPL-3.0-or-later with GCC Runtime Library Exception |
| qwen3.5-4b | unsloth e87f1764 | 2,614 | Apache-2.0 |
| epa-emergency-water | EPA 816-F-15-003, Sep 2017 | 1 | US EPA: free for non-commercial, scientific and educational use |
| fema-are-you-ready | 2021-11 | 4 | US FEMA: mostly free of copyright, some photos may be restricted |
| archlinux_en_all_maxi_2026-10 | 2026-10 | 37 | GFDL-1.3-or-later (stated on the wiki) |
| cd3wdproject.org_en_all_2026-11 | 2026-11 | 546 | UNKNOWN: not stated in the file; private use only |
| irp.fas.org_en_military-medicine_2026-10 | 2026-10 | 62 | UNKNOWN: not stated in the file; private use only |
| nhs.uk_en_medicines_2026-09b | 2026-09b | 15 | NHS website terms, section 3: not reviewed for sharing |
| opendatastructures.org_en_all_2026-05 | 2026-05 | 111 | CC BY 2.5 CA (stated on the site) |
| owasp.org_en_cheatsheetseries_2026-12a | 2026-12a | 39 | CC BY-SA 4.0 (stated by OWASP) |
| unix.stackexchange.com_en_all_2026-10 | 2026-10 | 1,255 | CC-BY-SA |
| wikipedia_en_medicine_nopic_2026-10 | 2026-10 | 999 | CC BY-SA 4.0 (metadata or publisher) |
| wikipedia_en_top_nopic_2026-12 | 2026-12 | 3,307 | CC BY-SA 4.0 (metadata or publisher) |
| zimgit-food-preparation_en_2025-04 | 2025-04 | 93 | UNKNOWN: not stated in the file; private use only |
| zimgit-knots_en_2024-08 | 2024-08 | 27 | UNKNOWN: not stated in the file; private use only |
| zimgit-medicine_en_2024-08 | 2024-08 | 67 | UNKNOWN: not stated in the file; private use only |
| zimgit-post-disaster_en_2024-05 | 2024-05 | 615 | UNKNOWN: not stated in the file; private use only |
| zimgit-water_en_2024-08 | 2024-08 | 20 | UNKNOWN: not stated in the file; private use only |
| yowasp-clang | 22.0.0-git20695-13 | 26 | LLVM: Apache-2.0 with LLVM exception; wasi-libc: mixed MIT, BSD, Apache-2.0; packaging ISC |
| inkling-2-mini | unsloth 8078d149 | 8,715 | Apache-2.0; also the Thinking Machines Model Acceptable Use Policy |
| 243 DevDocs sets | see `manifest.lock` | 633 | Each documentation set keeps its own licence; see its attribution page |
| Debian 13 live system (`image/packages.list`) | current at build time | 1,200 | Many. Each package's file is in `/usr/share/doc` on the booted system. Includes `non-free-firmware` |
| Rust libraries in the `ddayos` program | `host/Cargo.lock` | | Permissive; texts in `stick/licenses/rust-libraries.txt` |

`stick/docs/cards/water.txt` is taken from US EPA publication 816-F-15-003, which may be freely used for non-commercial, scientific and educational purposes.
