# Open items, answered by reading

Desk research, 24 and 25 December 2026. Every web page below was read on those days. Nothing was bought, signed up for or tested.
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
| **Certum Open Source, cloud** | **Appears so.** No country list found; passport accepted | [49 euros](https://shop.certum.eu/open-source-code-signing-on-simplysign.html), 1 year | [Automatic check, or photos with a passport](https://support.certum.eu/en/code-signing-required-documents/), plus the address of a public project that names the person. The shop says 1 to 5 days | Trust grows | Helps | No official way. People [type the one-time code by script](https://engineered.at/articles/how-to-automate-signing-your-windows-app-with-certum-s-simplysign-app). Signing by hand on the owner's PC is simple |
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
- **Certum does not allow commercial use** of the open source kind. Certum gives no worldwide list, so whether India is accepted is not confirmed. Ask their support before paying.
- **SignPath's terms do not fit the whole stick.** They say "only sign software artifacts built from their own source code". `ddayos.exe` and the wizard fit. `llama-server.exe` and its libraries are built by llama.cpp, whose release workflow [does not sign them](https://github.com/ggml-org/llama.cpp/blob/master/.github/workflows/release.yml), so they would stay blocked by the USB rule.
- **A disk writing tool can be in the Store.** Rufus is [there](https://apps.microsoft.com/detail/9pc3h3v7q9ch), and its [package file](https://github.com/pbatard/rufus/blob/master/res/appstore/RufusAppxManifest.xml) asks for the `allowElevation` permission. Microsoft reviews that permission, so approval is not certain. A good second step, because it removes the warning completely.

### macOS in short

- Without Apple's check ("notarisation"), a downloaded program only starts after the user goes to [System Settings, Privacy & Security, Open Anyway](https://support.apple.com/en-us/102445). An Apple engineer confirms that [the old way by Control-click ended with macOS 15](https://developer.apple.com/forums/thread/768376).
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
