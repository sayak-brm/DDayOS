# Decisions for the owner

24 December 2026. Reasons and sources: [OPEN-ITEMS.md](OPEN-ITEMS.md). Nothing here has been bought, signed up for or made.

| # | Decision | Recommended answer | Cost | What waits for it |
|---|---|---|---|---|
| 1 | **Make the release keys** | Yes: **two** keys, one for releases and one for backup, on a PC without network. Use `minisign -G -E`; without `-E` today's minisign makes a key that our wizard cannot read | 0, and four USB sticks for copies | **Every release** |
| 2 | **Protection against old lists, and a way to change the key** | Yes, build both **before** the first release. Wizards already handed out cannot learn it later | Work only | The first release |
| 3 | **Publish the base pack on GitHub** | Yes | 0, for any number of downloads | The first release |
| 4 | **Sign the Windows programs** | Yes: Certum Open Source certificate. First ask their support whether they accept India. If not: SSL.com | 49 euros a year. SSL.com: about $309 a year | Smart App Control and the Defender USB rule. A first test release can go out unsigned, with a warning |
| 4a | Your legal name is then visible in every signed program. Is that fine? | Your choice. The free SignPath service shows its own name instead, but only after a first release, and it cannot sign the chat program | 0 | Number 4 |
| 5 | **The map** | Now: name one fixed Protomaps build in each release. Before many people use it: our own copy at Cloudflare R2 | Now 0. Later about $3 a month, a domain name and a payment card at Cloudflare | Nothing now. A wide announcement |
| 6 | **Second start file for older PCs** that say "Invalid signature" | Yes. It is Debian's own file with one signature | Work only, about 5 MB on the stick (*estimate*) | Starting on some PCs from about 2013 to 2018 |
| 7 | **Try it on real PCs** | One from before 2018, one sold in 2026, and the RTX 3090 PC | Your time | Any promise that it starts on real PCs, and the NVIDIA speed |
| 8 | Apple's check for the Mac programs | Not now. First someone must run them on a Mac | $99 a year | Mac users without a warning |

**Order:** 2, then 1, 3 and a first test release. 4 at the same time, because the certificate takes days. Then 7.

**If you do only one thing now:** do not make a key with the old instructions in RELEASING.md. The right steps are in [section 2](OPEN-ITEMS.md#step-by-step-for-the-owner).
