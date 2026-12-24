# Third-party parts

None of these files are in this repository. `build.py` fetches them from their publishers and checks each one against `manifest.lock`.
**Before you give a finished stick or image to anyone else**, read [docs/LICENCES.md](docs/LICENCES.md) and run `python tools/licence_bundle.py FOLDER --audience share`: some parts may not be passed on, some forbid commercial use, and GPL parts oblige you to offer source.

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
| cd3wdproject.org_en_all_2026-11 | 2026-11 | 546 | UNKNOWN: books of many publishers, no licence stated; private use only |
| irp.fas.org_en_military-medicine_2026-10 | 2026-10 | 62 | UNKNOWN in part: US government manuals, but some hold parts with all rights reserved; private use only |
| nhs.uk_en_medicines_2026-09b | 2026-09b | 15 | Open Government Licence v3.0 for the words, with the NHS website terms; not for its pictures and videos; private use only |
| opendatastructures.org_en_all_2026-05 | 2026-05 | 111 | CC BY 2.5 CA (stated on the site) |
| owasp.org_en_cheatsheetseries_2026-12a | 2026-12a | 39 | CC BY-SA 4.0 (stated by OWASP) |
| unix.stackexchange.com_en_all_2026-10 | 2026-10 | 1,255 | CC BY-SA 2.5, 3.0 or 4.0, by the date of each contribution |
| wikipedia_en_medicine_nopic_2026-10 | 2026-10 | 999 | CC BY-SA 4.0 (metadata or publisher) |
| wikipedia_en_top_nopic_2026-12 | 2026-12 | 3,307 | CC BY-SA 4.0 (metadata or publisher) |
| zimgit-food-preparation_en_2025-04 | 2025-04 | 93 | UNKNOWN: documents of many owners, one says all rights reserved; private use only |
| zimgit-knots_en_2024-08 | 2024-08 | 27 | UNKNOWN: documents of many owners, one says all rights reserved; private use only |
| zimgit-medicine_en_2024-08 | 2024-08 | 67 | UNKNOWN: documents of several owners, some give no permission; private use only |
| zimgit-post-disaster_en_2024-05 | 2024-05 | 615 | UNKNOWN: documents of many owners, with commercial books inside; private use only |
| zimgit-water_en_2024-08 | 2024-08 | 20 | UNKNOWN: documents of several owners, some name no licence; private use only |
| yowasp-clang | 22.0.0-git20695-13 | 26 | LLVM: Apache-2.0 with LLVM exception; wasi-libc: mixed MIT, BSD, Apache-2.0; packaging ISC |
| inkling-2-mini | unsloth 8078d149 | 8,715 | Apache-2.0; also the Thinking Machines Model Acceptable Use Policy |
| 19 DevDocs sets | see `manifest.lock` | 77 | Each has its own licence, listed in [docs/LICENCES.md](docs/LICENCES.md). All but the man pages may be passed on |
| maplibre-gl | 6.23.1 | 6 | BSD-3-Clause |
| pmtiles-js | 4.5.0 | under 1 | BSD-3-Clause |
| protomaps-basemaps | 5.7.2 | under 1 | BSD-3-Clause |
| protomaps-assets | 028c18f713ba | 6 | Noto fonts: OFL-1.1; icons: MIT (tangrams/icons) |
| army-survival-manual | FM 21-76, retyped | 3 | Public domain in the USA (work of the US government) |
| army-map-reading | FM 3-25.26, 2001 | 8 | Public domain in the USA (work of the US government) |
| army-how-to-find-your-way | GTA 05-02-013 | 3 | Public domain in the USA (work of the US government) |
| army-cold-weather-survival | TC 21-3, 1986 | 1 | Public domain in the USA (work of the US government) |
| army-carpentry | FM 5-426, 1995 | 4 | Public domain in the USA (work of the US government) |
| army-concrete-masonry | FM 5-428, 1998 | 4 | Public domain in the USA (work of the US government) |
| fema-protection-in-the-nuclear-age | H-20, 1985 | 1 | Public domain in the USA (work of the US government) |
| usgs-plants-ground-water | Water-Supply Paper 577, 1927 | 5 | Public domain in the USA (work of the US government) |
| fema-emergency-supply-list | undated | under 1 | Public domain in the USA (work of the US government) |
| epa-giardia-water | 2000 | under 1 | Public domain in the USA (work of the US government) |
| gsa-child-care-emergency-toolbox | 2014 | under 1 | Public domain in the USA (work of the US government) |
| beard-shelters-shacks-shanties | 1914, Project Gutenberg 28255 | under 1 | Public domain in the USA (1914); Project Gutenberg licence inside |
| Map data | build date in `docs/maps/maps.json` | 540 for the world, up to 8,000 for a country | ODbL 1.0, © OpenStreetMap contributors, in the Protomaps basemap layout. Land cover layer: ESA WorldCover, CC BY 4.0 |
| Debian 13 live system (`image/packages.list`) | current at build time | 1,560 | Many. Each package's file is in `/usr/share/doc` on the booted system. Includes `non-free-firmware`, without five packages that may not be passed on |
| Limine | 12.12.0 | 1 | BSD-2-Clause; `boot/limine/LICENSE` on the boot partition |
| Rust libraries in the `ddayos` program | `host/Cargo.lock` | | Permissive; texts in `stick/licenses/rust-libraries.txt` |

`stick/docs/cards/water.txt` is taken from US EPA publication 816-F-15-003, which may be freely used for non-commercial, scientific and educational purposes.

Only in the presets lite or full:

| Part | Version | MiB | Licence |
|---|---|---|---|
| lfm2.5-1.2b | LiquidAI 8ed28802 | 697 | LFM Open License 1.0: companies with yearly revenue of 10 million dollars or more need their own agreement |
| wikipedia_en_top1m_nopic_2026-11 | 2026-11 | 22,201 | CC BY-SA 4.0 (metadata or publisher) |
| wikipedia_en_medicine_maxi_2026-10 | 2026-10 | 1,778 | CC BY-SA 4.0; each picture has its own licence |
| gardening and ham.stackexchange.com | 2026-10 | 963 | CC BY-SA 2.5, 3.0 or 4.0, by the date of each contribution |
| appropedia_en_all_maxi_2026-02 | 2026-02 | 555 | CC BY-SA 4.0 (stated on the site) |

The wizard is built with [Tauri](https://tauri.app/) and other Rust libraries (MIT or Apache-2.0), and [zstd](https://github.com/facebook/zstd) (BSD-3-Clause). Versions: `wizard/Cargo.lock`.

## In this repository

| Part | From | Licence |
|---|---|---|
| `guides/survival/` | Adapted from [survival-station](https://github.com/survivalstation-kit/survival-station) at commit f8854a78 | MIT, `stick/licenses/survival-station-MIT.txt` |
| `wizard/core/src/upcase.bin` | The letter table of the exFAT specification, as every exFAT drive has it | Published by Microsoft for implementers |
| `host/ui/sans.woff2`, `mono.woff2` | Atkinson Hyperlegible Next and Mono, reduced to Latin letters | OFL-1.1 |
| `stick/apps/shared/map/places.json` | Towns above 15,000 people from [GeoNames](https://www.geonames.org/) | CC BY 4.0 |
| `tools/regions.json` | Country outlines from [Natural Earth](https://www.naturalearthdata.com/) 5.1.2, as half-degree cells. They choose what to download and say nothing about borders | Public domain |

## Survival-Data: what was taken and what was not

[Survival-Data](https://github.com/PR0M3TH3AN/Survival-Data) says MIT in its README, has no licence file, and holds many commercial books. So each file was judged on its own.
Twelve are fetched at a fixed commit: eleven by the US government, and one book from 1914. Left out:

- **Books under copyright**, among them the SAS handbooks, Foxfire, Black & Decker, Wiseman, the Hesperian health books (their own terms apply), Agrodok, Barnes & Noble's knots.
- **Outdated medicine:** the Army first-aid manual of 2002 and War Surgery of 2004.
- **Outdated canning advice**, because mistakes there can cause botulism.
- **Weapons, combat, explosives and trapping manuals.** Not what this stick is for.
- Everything whose author or licence was not clear.
