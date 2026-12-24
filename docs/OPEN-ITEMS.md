# Open items, answered by reading

Desk research. Every web page below was read on 24 December 2026, except where the text says so. Nothing was bought, signed up for or tested.
"**Source:**" is what a page says. "**We conclude**" is our own reasoning. The owner's choices are collected in [DECISIONS-NEEDED.md](DECISIONS-NEEDED.md).

## 1. Code signing on Windows (and macOS)

### Answer

- **Buy a [Certum Open Source Code Signing in the cloud](https://shop.certum.eu/open-source-code-signing-on-simplysign.html) certificate: 49 euros, one year, for a private person.** It is the cheapest one found that an individual in India appears able to get.
- **Fallback:** [SSL.com IV](https://www.ssl.com/products/software-integrity/code-signing/iv/) at $129 a year plus their cloud signing at [$180 a year](https://www.ssl.com/guide/esigner-pricing-for-code-signing/). India is on their [list of accepted countries](https://www.ssl.com/country-codes/). It works from GitHub without tricks.
- **Not possible:** Azure Artifact Signing (formerly Trusted Signing). Individuals must live in the USA or Canada, and India is not on the list for companies either.
- **Not worth it:** an EV certificate. It no longer helps with SmartScreen.
- Signing does not end the SmartScreen warning on day one. It puts a name in the warning, and lets trust grow from one release to the next.
- **Sign every program and library on the stick, not only the wizard.** Only that helps against the Defender rule for USB sticks.

### What stops unsigned programs today

| Protection | On by default? | What it checks | Would a normal (OV or IV) signature help? |
|---|---|---|---|
| SmartScreen | Yes | Programs with the "came from the internet" mark, when started from the desktop | Partly. The warning stays until trust has built up, but shows our name |
| Smart App Control (Windows 11) | On some PCs. Often switched off by itself for developers, always off on company-managed PCs | Every program and library, wherever it came from | **Yes.** If the cloud does not know the file, a valid signature is enough. Without one it is blocked, and there is no "run anyway" |
| Defender rule `b2b3f03d...` (USB) | No. Someone has to set it, usually a company | `.exe`, `.dll` and `.scr` started from USB, also after copying them to the PC | **Very likely yes** |
| Controlled folder access | No | Programs that write to protected places | Not looked into here |

- **Source, SmartScreen:** [Microsoft](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) (page of 6 May 2026): "EV certificates no longer bypass SmartScreen", trust "can take several weeks and hundreds of clean installs", there is no way to ask for it, and unsigned files start from zero with each version.
- **Source, internet mark:** a Microsoft engineer says SmartScreen is asked for files ["marked as originating from the Internet"](https://textslashplain.com/2024/11/15/best-practices-for-smartscreen-apprep/). The mark is kept in an alternate data stream, and [exFAT has none](https://learn.microsoft.com/en-us/windows/win32/fileio/filesystem-functionality-comparison).
  **We conclude:** SmartScreen matters for the downloaded wizard, and much less for programs that the wizard has put on the exFAT stick.
- **Source, Smart App Control:** [Microsoft's questions and answers](https://support.microsoft.com/en-us/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions): "If the app has a valid signature, Smart App Control will let it run"; no exception for a single app is possible.
- **Source, USB rule:** [Microsoft](https://learn.microsoft.com/en-us/defender-endpoint/attack-surface-reduction-rules-reference) says it stops "unsigned or untrusted executable files", and also the copies made from the stick. This explains what we measured. Microsoft does not say what "untrusted" means exactly.
  **We conclude** from our own test, where the signed Kiwix ran and unsigned programs did not, that a certificate from an authority Windows trusts is enough. Only a test with the real certificate proves it.

### The options

| Option | Individual in India? | Price | Identity check and time | SmartScreen | USB rule, Smart App Control | From GitHub |
|---|---|---|---|---|---|---|
| **Certum Open Source, cloud** | **Appears so.** No country list found; passport accepted | [49 euros](https://shop.certum.eu/open-source-code-signing-on-simplysign.html), 1 year | [Automatic check, or photos with a passport](https://support.certum.eu/en/code-signing-required-documents/), plus the address of a public project that names the person. [1 to 5 days](https://www.certum.eu/en/cert_offer_code_signing/) | Trust grows | Helps | No official way. People [type the one-time code by script](https://engineered.at/articles/how-to-automate-signing-your-windows-app-with-certum-s-simplysign-app). Signing by hand on the owner's PC is simple |
| Certum Standard, cloud | Appears so | [209 euros](https://shop.certum.eu/standard-code-signing-in-the-cloud.html) | As above, no project needed | Trust grows | Helps | As above |
| **SSL.com IV** | **Yes**, India is accepted | [$129 a year](https://www.ssl.com/products/software-integrity/code-signing/iv/), plus cloud signing [$20 a month or $180 a year](https://www.ssl.com/guide/esigner-pricing-for-code-signing/), or a USB token for $379 | Government ID, 2 working days | Trust grows | Helps | Yes, official |
| [SignPath Foundation](https://signpath.org/terms) | Yes, it is about the project and not the person | Free | The project must already be released. Time not stated | Shows "SignPath Foundation" as publisher | Helps, but **only for programs we build ourselves** | Yes, that is how it works. Each release is approved by hand |
| [Azure Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart) | **No** | [From $9.99 a month](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) | n/a | Trust grows | Helps | Yes |
| OV for a company | Needs a registered company | SSL.com [$129 a year](https://www.ssl.com/products/software-integrity/code-signing/ov/) plus key storage. Microsoft says [$150 to 300](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/choose-distribution-path) is typical | Company papers | Trust grows | Helps | Depends on the seller |
| EV | Company in most cases | Cloud signing alone [from $100 a month](https://www.ssl.com/guide/esigner-pricing-for-code-signing/) at SSL.com | Longest | **Same as OV since 2019 to 2024** (sources differ on the year) | Helps | Depends |
| Microsoft Store | Probably. [Free, "nearly 200 markets"](https://blogs.windows.com/windowsdeveloper/2025/09/10/free-developer-registration-for-individual-developers-on-microsoft-store/); India not named on the page we read | [Free](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/open-a-developer-account) | ID and selfie | **No warning at all** | Only for the wizard, not for the stick | Yes |
| No signing | n/a | 0 | n/a | Warning for every new version | Blocked | n/a |

Notes:

- **One certificate now lasts at most about 15 months** (Certum: [459 days, from 27 February 2026](https://shop.certum.eu/standard-code-signing-in-the-cloud.html)). Files signed **with a timestamp** stay valid afterwards. When renewing, keep the same name in it: that [helps trust carry over](https://textslashplain.com/2024/11/15/best-practices-for-smartscreen-apprep/).
- All these keys must live in special hardware or in the seller's cloud, so there is no key file to copy.
- **The certificate shows the owner's legal name to everyone.** Certum writes "Open Source Developer" and the person's name. That is a privacy choice, and only SignPath and possibly the Store avoid it.
- **Certum does not allow commercial use** of the open source kind: such a certificate ["will be revoked"](https://support.certum.eu/en/code-signing-required-documents/). So no selling of sticks with it. Certum gives no worldwide list, so whether India is accepted is not confirmed. Ask their support before paying.
- **SignPath's terms do not fit the whole stick.** They say "only sign software artifacts built from their own source code". `ddayos.exe` and the wizard fit. `llama-server.exe` and its libraries are built by llama.cpp, whose release workflow [does not sign them](https://github.com/ggml-org/llama.cpp/blob/master/.github/workflows/release.yml), so they would stay blocked by the USB rule.
- **A disk writing tool can be in the Store.** Rufus is [there](https://apps.microsoft.com/detail/9pc3h3v7q9ch), and its [package file](https://github.com/pbatard/rufus/blob/master/res/appstore/RufusAppxManifest.xml) asks for the `allowElevation` permission. Microsoft reviews that permission, so approval is not certain. A good second step, because it removes the warning completely.

### macOS in short

- Without Apple's check ("notarisation"), a downloaded program only starts after the user goes to [System Settings, Privacy & Security, Open Anyway](https://support.apple.com/en-us/102445). According to an Apple engineer, [the old way by Control-click ended with macOS 15](https://developer.apple.com/forums/thread/768376) (seen only as a search excerpt, the page did not open for us).
- Notarisation needs the Apple Developer Program: [99 USD a year](https://developer.apple.com/programs/enroll/), open to individuals. GitHub's Mac machines can do it.
- **We conclude:** wait. No Mac has run DDayOS yet, so pay only after someone has tested it on one.

### What to change in the project

1. **The order of the release steps.** The Windows programs inside the base pack must be signed *before* `tools/make_release.py` computes the checksums. Today `release.yml` builds, packs and drafts in one run. Split it: build the Windows programs, sign, then pack.
   - By hand (Certum): the workflow stops with the unsigned programs as a download. The owner signs them with `signtool` and a timestamp, uploads them, and starts the second half. It must check that nothing but the signature changed.
   - In GitHub (SSL.com): the same job signs, inside a protected environment that needs the owner's approval. The secret then lives at GitHub.
2. **Sign all of these:** the wizard (setup and portable), `ddayos.exe`, `llama-server.exe` and every unsigned `.dll` beside it. Leave Kiwix alone, it has its own signature. A signature changes the file, so `manifest.lock` keeps the checksum of the original and the pack lists the signed one.
3. Tauri has a [place for a signing command](https://tauri.app/distribute/sign/windows/), so the installer and the program inside it are both signed.
4. After the first signed build, repeat the USB test with the Defender rule on, and write the result into MEASUREMENTS.md. Until then do not promise that signing solves it.
5. README: say that Smart App Control blocks unsigned programs without a "run anyway".

## 2. The key that signs releases

### Answer

- **Fix before making the key: the command in RELEASING.md makes a key that our wizard cannot read.** Since version 2.0.0 (5 December 2026) minisign makes a new kind of key by default. Add `-E`.
- **Keep minisign and an ordinary key file with a passphrase, made and used on a computer without network.** Add a **second key, the backup key**, made on the same day and stored somewhere else. No hardware key, no splitting.
- **Going back to an old signed list is not handled.** The wizard accepts any list the key has ever signed, however old.
- **Changing the key is not handled.** The wizard has exactly one key built in. Lost key: old wizards never see a new release. Stolen key: nothing can tell them.
- Both gaps are cheap to close **before the first release**, and awkward afterwards. The design is below.

### The new minisign

**Source:** the [release notes of 2.0.0](https://github.com/jedisct1/minisign/releases/tag/2.0.0): "New key pairs now use SLH-DSA", signatures go into `.minisig2`, and "`minisign -G -E` creates a new Ed25519 key pair". The newest is 2.0.1 of 8 December 2026.

**Checked in our code:** the wizard locks `minisign-verify` 0.2.5. Its source knows only the old kind (Ed25519) and returns `UnsupportedAlgorithm` for others. Support for the new kind came with 0.3; [0.3.2 is from 10 December 2026](https://crates.io/crates/minisign-verify/versions).
So a key made by following RELEASING.md with today's minisign ends in "The key in this wizard is damaged". `cargo test` would not notice, because its test uses its own old key. The file name would be wrong too: the wizard asks for `release.json.minisig`.

**We conclude:** stay with Ed25519 for now. The new kind protects against future quantum computers, which is no danger to a list that is replaced every few months. The new crate version is only two weeks old.

| minisign | Make the key | Sign |
|---|---|---|
| 2.0 or newer | `minisign -G -E -p ... -s ...` | `minisign -Sm release.json -s KEYFILE` |
| 0.12 or older (does not know `-E`) | `minisign -G -p ... -s ...` | the same |

Check in both cases: the public key must start with **`RW`**. `U0` is the new kind and will not work.

### How to keep the key

| Way | Theft | Loss | Work for each release | Verdict |
|---|---|---|---|---|
| **Key file with a passphrase, on a PC without network** | Needs the file and the passphrase | Covered by copies | Carry one small file there and back | **Choose this** |
| Hardware key (YubiKey) | Best: [the key cannot be read out](https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-intro.html) | For that very reason no copy. Needs a second one | Plug in, touch | minisign has no support. A [request from 2021](https://github.com/jedisct1/minisign/issues/100) ended with a prototype. We would need another signature format |
| Key split into parts (for example any 2 of 3) | One part is useless | One part may be lost | All parts come together on one PC each time | Too much for one person. Useful for a team |
| **Two whole keys: one for releases, one for backup** | The backup key can replace a stolen release key | The backup key can replace a lost one | None. The backup key stays in the drawer | **Add this** |

The PC without network can be any PC started from a DDayOS or Debian stick with the network cable out and Wi-Fi off. Then nothing of the key stays on that PC.

### What the wizard checks today

From `wizard/core/src/release.rs` and `wizard/app/src/main.rs`:

| Case | Handled? | Why |
|---|---|---|
| Changed list, wrong key, missing signature | **Yes** | Refused, with tests |
| Old signature style | **Yes** | `verify(..., false)` refuses it |
| Changed or damaged pack | **Yes** | Checksums come from the signed list |
| **An older list with its real signature** | **No** | `version` is shown but never compared. Nothing is remembered from last time |
| Someone keeps serving the same old list and hides new ones | **No** | The list has no date |
| **New key** | **No** | One `KEY`, built in when compiling |
| Stolen key | **No** | No way to cancel it |

How bad is it? The list comes over HTTPS from GitHub, so a stranger on the network cannot swap it. An attacker needs the project's GitHub account, or must give someone a folder to use with `--base`. Then an old release with known holes goes through as good. Not urgent, but real.

### Design A: no way back

1. `release.json` gets two required fields: `"serial": 12` (a whole number, one higher for each release) and `"made": "2027-01-15"`.
   `tools/make_release.py` writes them. The release workflow stops if the serial is not higher than that of the last published release.
2. The wizard has the serial of its own release built in (`LEAST`). A lower one is refused: "This release is older than your wizard."
3. The wizard remembers the highest serial it has accepted, **together with the key that signed it**, in its settings folder. Lower than that: refused, with both dates shown. The same number is fine.
4. An older release on purpose is possible only with `--allow-older` on the command line, never by a button.
5. If the list is over 12 months old by the PC's clock, the wizard says so and goes on. It is a warning only, because a wrong clock must not lock anyone out.
6. `manifest.json` on the stick keeps the serial. "Update a stick" (being built now on the branch `wizard-update`) should compare with it, and refuse to go back.

Why the key is remembered with the number: a thief could sign a list with a gigantic number, and then every honest later release would look old. After a key change, counting starts again. [The Update Framework](https://theupdateframework.github.io/specification/latest/) (5.3) has the same rule for the same reason.

### Design B: changing the key

Two public keys are built into the wizard: `release-key.pub` signs every release, `backup-key.pub` signs only a **key notice**.

```json
{ "format": 1, "number": 1, "made": "2027-06-01",
  "release_key": "RW... the new release key",
  "reason": "The first key was lost." }
```

1. The notice is `keys.json` with `keys.json.minisig`, signed by the **backup key**. It exists only after a change, and is then part of every later release.
2. The wizard asks for `keys.json` first. Not there: use the newest notice it has stored, or else its built-in key.
3. There: it must be signed by the built-in backup key, and `number` must not be lower than the one stored or built in. Then its `release_key` **replaces** the release key. The old one is no longer accepted.
4. If `keys.json` is there but wrong, stop. Never fall back to the old key.
5. Then check `release.json` with the key found this way, and apply design A.
6. The next wizard has the new release key and the notice number built in.

| What happened | What the owner does | Old wizards |
|---|---|---|
| Release key lost | Make a new one, sign a notice with the backup key | Go on working |
| Release key stolen | The same, at once. Delete bad releases, write a security notice on the project page | Refuse the thief's lists as soon as they have seen the notice |
| Backup key lost | Make a new backup key, put it into the next wizard | Go on working, but cannot take a later key change |
| Backup key stolen, or both keys lost | New wizard with two new keys, and tell people to download it | Must be replaced |

**What this cannot do:** a wizard that has never seen the notice, and is given a folder or a hijacked page without it, still trusts the stolen key. Only a new wizard helps then. A code-signed wizard (section 1) makes that swap safer.

**Tests to write:** older serial, same serial, serial older than the wizard, old list over 12 months, notice signed by the release key (refuse), notice with a lower number (refuse), old key after a notice (refuse), huge serial followed by a key change (accept), damaged notice (refuse).

### Step by step for the owner

Nothing here has been done. No key was made.

1. Get minisign for the offline PC and check its version with `minisign -v`.
2. Start a PC from a Linux stick. No cable, Wi-Fi off.
3. Make both keys, with **two different** strong passphrases:
   ```
   minisign -G -E -p release-key.pub -s ddayos-release.key
   minisign -G -E -p backup-key.pub  -s ddayos-backup.key
   ```
4. Look into both `.pub` files. The second line must start with `RW`.
5. Try them: sign any small file with each key, and check it with `minisign -Vm FILE -p release-key.pub`.
6. Copy `ddayos-release.key` to two USB sticks, and `ddayos-backup.key` to two other ones. Keep the backup key in **another building**.
7. Write both passphrases on paper, apart from the sticks. Without its passphrase a key is lost.
8. Carry only the two `.pub` files to the normal PC and put them into the repository.
9. Once a year: read both sticks of each key, and sign a test file with each.

### What to change in the project

1. RELEASING.md, step 1: add `-E`, the `RW` check and the second key. **Do this before the owner makes a key.**
2. The `key` job in `release.yml`: also stop if the key does not start with `RW`.
3. Designs A and B in the wizard. The fields must be in the format of the **first** release, because older wizards cannot be taught later.

## 3. Where to host the base pack and the map

### Answer

- **Base pack (about 2 GB): GitHub releases. Free, also for 10,000 downloads.** The plan as built is right.
- **Map: one copy per release in Cloudflare R2, about $1 to $3 a month,** nearly the same for 100 or 10,000 users, because R2 does not charge for downloads. It needs a payment card and a domain name at Cloudflare.
- **Until then nothing has to be paid.** Two of our assumptions about the map were wrong, in our favour:
  1. Protomaps **does** keep some old builds for years, so a map build can be pinned today.
  2. The whole world to zoom 14 is **about 70 GB, not over 100**.
- Internet Archive and torrents are good as an extra copy, not as the main source.

### The base pack

**Source:** [GitHub](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases): "Each file included in a release must be under 2 GiB. There is no limit on the total size of a release, nor bandwidth usage", and up to 1,000 files for one release.
The [rules](https://docs.github.com/en/site-policy/acceptable-use-policies/github-acceptable-use-policies) (part 9) still allow GitHub to slow down or suspend an account with "significantly excessive" use, without a number.

**We conclude:** 20 TB for 10,000 downloads is much for one project, but it is what releases are for. Have a second address ready, for example the same R2 bucket: its free 10 GB hold four to five base packs.

### The map

Read from the build of 20 December 2026 on Protomaps' server (only its directory, a few hundred kilobytes):

| World to zoom | 8 | 12 | 13 | **14** | 15 (whole file) |
|---|---|---|---|---|---|
| GB | 0.57 | 18 | 36 | **70** | 140.5 |

**Source:** [Protomaps](https://docs.protomaps.com/basemaps/downloads) keeps "all builds for the past week" **and "the latest build for each patch version"**. Their [list](https://build-metadata.protomaps.dev/builds.json) had 62 builds, the oldest from September 2023. It also has a BLAKE3 checksum for each new build.
They add that "hotlinking to these downloads are discouraged. Instead, you should copy the tileset to your own Cloud Storage."

**We conclude:** `20260811` (version 4.15.1) is the newest build that should stay. A build of version 4.15.2 becomes permanent only when 4.15.3 appears. Pinning such a build gives every user of a release the same map. But the wizard does exactly what Protomaps asks people not to do, so it should be a stopgap.

### Costs per month

Assumed: every user takes the base pack (2 GB) **or** one country at zoom 14 (about 2 GB, like India), so 100, 1,000 and 10,000 downloads are 0.2, 2 and 20 TB. The store holds the full 140.5 GB map. Prices without tax.

| Service | Storage | 100 | 1,000 | 10,000 | Remarks |
|---|---|---|---|---|---|
| **GitHub releases** | 0 | **0** | **0** | **0** | Under 2 GiB for one file, so not for the map |
| **Cloudflare R2** | [$0.0185 per GB from 1 January 2027](https://developers.cloudflare.com/r2/pricing/) ($0.015 before), 10 GB free | **$2.42** | **$2.42** | **$2.42 to 17** | Downloads free. 10 million reads a month free, then $0.36 per million. Zoom 14 only: about **$1.11** |
| Backblaze B2 | [$6.95 per TB](https://www.backblaze.com/cloud-storage/pricing), 10 GB free | $0.91 | $17 | $197 | Downloads free up to 3 times what is stored, then $0.01 per GB |
| Hetzner Object Storage | [6.49 euros, 1 TB of each included](https://www.hetzner.com/storage/object-storage/) | 6.49 | 7.49 | 25.49 euros | 1 euro for each further TB. Servers in Europe |
| bunny.net | [$0.01 per GB](https://bunny.net/pricing/storage/) | $2.40 | $11 | $101 | [Volume network](https://bunny.net/pricing/) at $0.005 per GB. Their Asian standard network costs $0.03 per GB |
| Internet Archive | 0 | 0 | 0 | 0 | See below |
| Hugging Face dataset | 0, "best-effort" | 0 | 0 | 0 | [Files under 200 GB](https://huggingface.co/docs/hub/storage-limits). [3,000 file requests in 5 minutes](https://huggingface.co/docs/hub/rate-limits) for one address. Meant for AI data |

- The upper R2 figure for 10,000 assumes 5,000 reads for each map. With 1,000 reads the free amount is enough. The real number has not been counted; the wizard joins reads up to 8 MiB.
- R2 needs [our own domain at Cloudflare](https://developers.cloudflare.com/r2/buckets/public-buckets/). Its free `r2.dev` address is "not intended for production". The price of a domain comes on top and was not looked up.
- Cloudflare's [terms](https://www.cloudflare.com/service-specific-terms-application-services/) forbid large files on the plain CDN, but name the developer platform, to which R2 belongs, as the right place.
- Keeping the old map while a new one is uploaded doubles the storage price for that time.

### Internet Archive and torrents

- **Internet Archive:** free, [at most 1 TB for one item, 500 GB recommended](https://help.archive.org/help/uploading-tips/). But "do not upload encrypted or executable files as these may be removed", and the base pack is full of programs. The map would be welcome in size. Speed was not measured.
- **Torrents:** no hosting cost, and a torrent can name normal web addresses as [a source that is always there](https://www.bittorrent.org/beps/bep_0019.html). But the wizard would need a torrent program inside, many networks block torrents, and cutting one country out of a 140 GB file does not suit them. Useful later for people who want the whole world map.

### What to change in the project

1. **Now, free:** let the signed list name a fixed map date. Pick a build that Protomaps keeps. Today the wizard looks for the newest day by itself, so two users of one release get different maps.
2. **Before many people use it:** copy the build to R2 and change the `maps` address in `tools/make_release.py`. The address is in the signed list, so handed-out wizards follow.
3. **Checksums for the map:** with a fixed build, the project can publish the checksum of every 4 MiB block. For 140 GB that is a list of about 1 MB. The wizard then reads whole blocks and proves every byte, instead of only checking samples. This needs one full read of the file for each release.
4. Correct in WIZARD-PLAN.md, section 6: "Maps cannot be pinned" and "over 100 GB".
5. Put a second base address into the wizard for the pack, tried when GitHub fails.

## 4. NVIDIA cards when booted (the open NVK driver)

### Answer

- **It should work on RTX 2000, 3000 and 4000 cards, at roughly half the speed of NVIDIA's own driver when writing answers, and much less when reading long text.** Nobody has published figures for Debian 13's own version. Ours will be slower than the published ones, because it is older.
- **RTX 5000 cards do not work at all with what Debian 13 ships.** Both the kernel and Mesa are too old.
- **GTX 900 and 1000 cards and older: use the processor.** The open driver cannot raise their clock speed.
- **Mesa from Debian's backports is the one change worth testing.** It has the matrix instructions that Debian 13's version lacks.

### What Debian 13 has, and what is needed

| Part | Debian 13 ships | Needed for | Debian 13 backports |
|---|---|---|---|
| Mesa (NVK) | [25.0.7](https://api.ftp-master.debian.org/madison?package=mesa&text=on) | Matrix instructions on RTX 2000 and newer, and RTX 5000 cards: [25.2](https://docs.mesa3d.org/relnotes/25.2.0.html) | **26.1.6** |
| Kernel | [6.12.117](https://api.ftp-master.debian.org/madison?package=linux-image-amd64&text=on) | RTX 5000 cards: 6.16. Checked in the kernel's source: the file for these chips (`gb202.c`) is missing in 6.15 and present in 6.16 | 7.3.8 |
| Firmware for the card's own controller (GSP) | Package `firmware-nvidia-graphics` 20250410 | Full clock speed on RTX 2000 and newer | 20261019 |

- **Good news on the firmware switch.** On RTX 2000 and 3000 the controller has to be [switched on by hand](https://nouveau.freedesktop.org/PowerManagement.html) in the original 6.12 kernel. Debian does it for us: its [6.12 configuration](https://salsa.debian.org/kernel-team/linux/-/raw/debian/6.12/trixie/debian/config/config) has `CONFIG_DRM_NOUVEAU_GSP_DEFAULT=y`. No boot option is needed.
- The [official table](https://nouveau.freedesktop.org/PowerManagement.html) shows changing the clock speed as "TODO" for the generations NV110 to NV130 (GTX 900 and 1000), and as done only with the controller firmware. That page calls itself a rough approximation.
- Today's NVK [supports](https://docs.mesa3d.org/drivers/nvk.html) GTX 600 and newer, and needs kernel 6.6. **The version in Debian 13 offers only RTX 2000 (with GTX 1600) to RTX 4000 by itself.**
  Read in its [source](https://gitlab.freedesktop.org/mesa/mesa/-/blob/mesa-25.0.7/src/nouveau/vulkan/nvk_physical_device.c): all others are refused unless a developer switch is set. So older cards already end up on the processor.

### Published speeds

| Test | Result against NVIDIA's own driver |
|---|---|
| [Phoronix, May 2026](https://www.phoronix.com/review/nvidia-nouveau-nvk-may2026/5): llama.cpp, RTX PRO 6000 Blackwell, Mesa 26.2 in development | At best near 70%, "more often than not" 50% or less |
| [Phoronix, Linux 7.0](https://www.phoronix.com/review/linux-70-nouveau/5): llama.cpp, Mesa 26.1 in development | Writing: more than half. Reading: "fell sharply behind" |
| [Phoronix, Linux 6.18](https://www.phoronix.com/review/nvidia-nvk-linux-618-mesa-26/5): llama.cpp, Qwen3 8B | Writing: not far behind. Reading: a "huge" gap, but several times faster than the version in Ubuntu 25.10 |
| [NVK developers, September 2025](https://indico.freedesktop.org/event/10/contributions/426/attachments/255/342/main.pdf): matrix instructions only, not llama.cpp | 20% at first, 70% then, 92% in a trial version |

- Phoronix prints its tables as pictures, so no tokens per second are given here.
- **Not found:** any llama.cpp figure for NVK on an RTX 3090, and any figure for Mesa 25.0.7.
- **Bug reports:** a search of llama.cpp's tracker for "nvk" gave 5 results, none about wrong answers or crashes with NVK. That may only mean that few people use it. Our llama.cpp version has no special case for NVK in its Vulkan code.

### What the stick should do by default

**We conclude:**

| Cards | Chip name in the list | Default when booted |
|---|---|---|
| GTX 600, 700, 900, 1000 | `GK`, `GM`, `GP` | **Processor.** Happens by itself with Mesa 25.0.7. With a newer Mesa our program must see to it |
| GTX 1600, RTX 2000 | `TU` | Try the card, keep it if the speed test is good |
| RTX 3000 | `GA` | Try the card |
| RTX 4000 | `AD` | Try the card |
| RTX 5000 | not shown with Debian 13's parts | Processor. Simple picture from the PC's firmware |

Try means: start llama.cpp on the card in its own process, with the time limits that exist already, and measure. **Measure reading too, not only writing.** Reading is where NVK is weak, and our chat puts up to 6,000 characters of documents into a question.

### What to change in the project

1. `host/`: include reading speed in the test. Today `speed()` in `engine.rs` writes 24 words after a very short question, so it cannot see NVK's weak side.
2. `host/`, together with a newer Mesa: a device with `(NVK GK`, `(NVK GM` or `(NVK GP` in its name counts as no card.
3. **Try Mesa 26.1.6 from backports** (`mesa-vulkan-drivers`, `libgl1-mesa-dri` and what they need) on one real PC with an RTX 2000 to 4000 card, against 25.0.7. It also changes the AMD and Intel drivers, so those need the boot tests again. [Backports](https://backports.debian.org/) are tested less than stable.
4. Leave the kernel at 6.12. The backports kernel would add RTX 5000 cards, but changes often. Perhaps later as a second boot entry.
5. Still open: a measurement on a real PC. The RTX 3090 PC used so far, started from the stick, would answer it.

## 5. The other open points in the spec

### 5a. The certificates that expired in 2026, and PCs that refuse the stick

**Answer: the expiry itself breaks nothing. But two groups of PCs refuse our stick with Secure Boot on, and one of them is growing.**

| What the PC trusts | Our stick (Debian's shim 16.1, signed twice) |
|---|---|
| 2011 certificate only (older PCs, never updated) | Starts, **except on some PCs with faulty firmware** (below) |
| 2011 and 2023 | Starts, with the same exception |
| 2023 third-party certificate only | Starts |
| **Only Windows' own certificates** | **Refused** until the owner switches on the third-party certificate. Our Hyper-V test showed exactly this |

**What the sources say**

- **The certificate for Linux loaders ended on 27 June 2026.** [Microsoft](https://techcommunity.microsoft.com/blog/LinuxandOpenSourceBlog/what-it-teams-need-to-know-about-linux-secure-boot-certificates-expiring-in-2026/4530725): "Expiration alone does not stop anything from booting", because the firmware does not look at the date. "There is also no current plan to revoke" it.
- Since 26 June Microsoft [signs only with the 2023 certificate](https://techcommunity.microsoft.com/blog/hardware-dev-center/signing-with-the-new-2023-microsoft-uefi-certificates-what-submitters-need-to-kn/4455787).
  **We conclude:** a future Debian shim made after that date can carry only the 2023 signature, and then old PCs without an update will refuse new DDayOS releases. Keep the shim 16.1 files.
- Debian 13 has the shim with both signatures since [version 1.51~1+deb13u1 of 22 June 2026](https://metadata.ftp-master.debian.org/changelogs/main/s/shim-signed/stable_changelog). This fits what we measured on our own file.

**Group 1: faulty firmware that cannot handle two signatures.** This is new and touches us directly.

| PC | Report |
|---|---|
| Asus K551 / S551 laptop | [Debian bug 1138983](https://bugs.debian.org/1138983), June 2026 |
| Lenovo ThinkCentre M73, also with the last firmware | [Debian bug 1142417](https://bugs.debian.org/1142417), July to November 2026: "Secure Boot Violation. Invalid signature detected" |
| An HP business PC (model not read) | [Proxmox forum](https://forum.proxmox.com/threads/secure-boot-violation-invalid-signature-detected-after-upgrading-to-proxmox-9-2.183779/), 2026 |

- On both Debian machines, the shim with **one** signature started, with either certificate. Debian keeps those single files in its [source package](https://sources.debian.org/src/shim-signed/1.51~1+deb13u1/): `shimx64.efi.signed.MS-2011` and `.MS-2023`.
- Debian has [thought about](https://bugs.debian.org/1139248) choosing by itself, but does nothing until more PCs are reported. It also keeps a list of such PCs; its wiki did not let us read the page by program.
- **We conclude:** these look like PCs from about 2013 to 2018, the very ones people keep as spare PCs. How many there are is not known.

**Group 2: PCs that ship without trust for the third-party certificate**

- "Secured-core" PCs: Microsoft [requires](https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/oem-highly-secure-11) "3rd party UEFI CA not trusted by default, with BIOS option for enabling trust". [Lenovo ThinkPads since 2022](https://www.theregister.com/2022/07/11/lenovo_secured_core/) are the best known.
- **New:** for PCs sold with Windows 11 25H2 or later, Microsoft's [guide for makers](https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/windows-secure-boot-key-creation-and-management-guidance) (1.6) names **only** "Windows UEFI CA 2023" as the normal content. The third-party certificates are an "alternative configuration" that makers "may" use for PCs meant to support Linux.
  **We conclude:** more and more new PCs will refuse the stick at first. What each maker really does was not found.
- Some PCs have [no such certificate built in at all](https://docs.matrix42.com/en_US/3604148_computer-does-not-boot-with-secure-boot-enabled), so there is no switch. There the owner must add the certificate by hand or switch Secure Boot off.

**What to change**

1. **Put the shim with one signature on the stick as well**, as a second start file in its own folder with its own copy of GRUB, for example `EFI/one-signature/`. Many PCs can start a chosen file from their firmware menu. Better: let the wizard ask "Did the PC say *Invalid signature*?" and swap the main file for the 2011 one.
2. README, "Boot from it": explain the two messages. "Invalid signature" on an **old** PC: use the other start file. On a **new** PC: switch on the third-party certificate. The name differs by maker, for example "Allow Microsoft 3rd Party UEFI CA" (Lenovo) or "Enable MS UEFI CA key" (HP), from [this list](https://docs.matrix42.com/en_US/3604148_computer-does-not-boot-with-secure-boot-enabled).
3. Warn about BitLocker there: changing these settings can make Windows ask for the recovery key. Look it up first.
4. Test plan: add one PC from before 2018 and one sold in 2026.
5. Record the shim version of every release. Watch for the first Debian shim with only the 2023 signature.

### 5b. Memtest86+ with Secure Boot

**Answer: it does not start while Secure Boot is on. And our boot menu has no memory test at all, although the spec lists one.**

- Debian: [bug 1032375](https://bugs.debian.org/1032375), "bad shim signature", open since 2023. The [request for a signature review](https://github.com/rhboot/shim-review/issues/314) is still open too. Debian 13 has version 7.20.
- The makers: "Memtest86+ v9.00 and newer are signed, [but not by Microsoft yet](https://www.memtest.org/)". Their notes for [9.10 of 3 December 2026](https://github.com/memtest86plus/memtest86plus/releases/tag/v9.10) say that talks with Microsoft go on.
- In our files: `memtest86+` is in `image/packages.list`, but `image/grub.cfg` has no entry for it, and the image is built with `--memtest none`. So the package is on the stick and cannot be started.

**What to change:** add a menu entry that GRUB shows only when Secure Boot is off (it already knows, by `$lockdown`), and otherwise a line that says why it is missing. Limine can start it too. If that is not worth the work, remove the package. When Microsoft signs it, take the new version.

### 5c. More than one partition on a stick in older Windows

**Answer: yes, older Windows shows only the first one. Windows 10 since version 1703 (April 2017) shows all.** Our order, with the data first, is right.

- [Günter Born, 2017](https://borncity.com/win/2017/04/22/windows-10-version-1703-usb-stick-multi-partition-support/): "In Windows versions prior to Version 1703, only the first partition will be recognized". No page by Microsoft was found. One [forum report](https://www.elevenforum.com/t/windows-11-only-allowing-access-to-first-partition-on-usb-sticks.18333/) says Windows 11 shows only the first, others there disagree.
- **We conclude** for today's Windows: it may give the boot partition a letter, and may offer to format the encrypted one, which it cannot read. The test plan already asks for that. **Not settled by reading:** whether our partition types prevent it.

### 5d. Intel Macs

**Answer: older ones probably yes; those with Apple's T2 chip only after changing two settings, and then with a USB keyboard and mouse.** Nobody has tried it with DDayOS.

| Mac | Start from the stick |
|---|---|
| Intel, before the T2 chip (roughly up to 2017) | No Secure Boot check. Hold [**Option**](https://support.apple.com/en-us/102603) while switching on and pick the stick. We conclude it should start; Wi-Fi may be missing |
| Intel with T2 ([list by Apple](https://support.apple.com/en-us/103265): MacBook Pro and Air 2018 to 2020, Mac mini 2018, iMac 2020, iMac Pro, Mac Pro 2019) | Off by default. In [Startup Security Utility](https://support.apple.com/en-us/102522) set "No Security" and allow external media |
| Apple silicon | No |

- On T2 Macs, the T2 Linux project says that Apple's check refuses ["even shim-signed GRUB"](https://wiki.t2linux.org/guides/preinstall/), and that ordinary Linux images need "an external USB keyboard and mouse".
- **What to change:** the table in the spec (done) and one line in the README. Do not promise it before a test.

### 5e. Not settled

| Point in the spec | Why |
|---|---|
| Unpacked program sizes, size of our host program for each system, file system overhead (section 3) | Can be measured in any finished build. This worktree has none |
| Licence questions (sections 9 and 10) | With a colleague |

## 6. Newer versions of the parts we pin

**Answer: almost everything is the newest version, and no known security hole was found in what we pin.** Compared on 24 December 2026. Nothing was changed.

How: the release pages of each project, the security pages of llama.cpp and wasmtime, and the [OSV database](https://osv.dev/) for all 704 Rust packages in our two lock files and the four JavaScript packages.
The programs in the live system come fresh from Debian with each build, so they were not compared one by one.

### Worth changing

| Part | Ours | Newest | Why |
|---|---|---|---|
| GitHub's build machine for the Linux wizard | `ubuntu-22.04` | `ubuntu-24.04` | [Ends on 17 April 2027](https://github.com/actions/runner-images/issues/14254), and fails on some days from 23 March. A newer one makes the AppImage need a newer Linux. Building in an old container keeps it running on older systems |
| Mesa in the live system | 25.0.7 (Debian 13) | 26.1.6 (Debian backports) | Faster NVIDIA, see section 4. Test first |
| Memtest86+ | 7.20 (Debian 13) | [9.20 of 16 December 2026](https://github.com/memtest86plus/memtest86plus/releases/tag/v9.20) | Newer memory and processors. Only useful once it is in the boot menu (5b) |

### Fine as they are

| Part | Ours | Note |
|---|---|---|
| wasmtime (our sandbox) | 52.0.1 | Newest. It [fixes three holes](https://github.com/bytecodealliance/wasmtime/releases/tag/v52.0.1), one rated high. A critical one was fixed on [4 December](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-wpp4-fx5c-2pjv). **Look here before every release**: it is the wall around programs the model writes |
| llama.cpp | b13633 | Newest is b13696, two days and 63 changes later. By their titles, none is a security fix for our use. The newest [published hole](https://github.com/ggml-org/llama.cpp/security/advisories) is from March and long fixed |
| kiwix-tools 4.0.0, Limine 12.12.0, MapLibre 6.23.1, pmtiles 4.5.0, basemaps 5.7.2, YoWASP clang | the same | Newest. Neither Kiwix's libraries nor Limine publish security notices on GitHub, so "none found" says little there |
| Tauri 2.13.1, rustls 0.23.49, ureq 3.6.0, age 0.13.0 | the same | Newest stable |
| GitHub actions (four) | the same | Newest |
| `minisign-verify` | 0.2.5 | 0.3.2 adds the new kind of key. Not needed, see section 2 |
| `basic-toml` 0.1.10 in `host/` | the same | [No longer maintained](https://rustsec.org/advisories/RUSTSEC-2026-0374.html), no known hole |

### Seen on the way

- **The live system is not built from a dated Debian snapshot,** although the spec (section 12) says so. `image/build-live.sh` takes whatever Debian offers that day. That gives the newest fixes, but the same image cannot be built twice.
- `SOURCES.md` in a release points to the Debian snapshot of **midnight on the build day**. A package that arrived later that day is not in it. Using the exact build time, or building from that very snapshot, closes the gap.
- Before a release, build the live system again: Debian fixed the [kernel on 16 December and sudo on 21 and 23 December](https://www.debian.org/security/).
