# Making a release

For the project owner. GitHub builds everything; only you can sign it.

## Once, before the first release

You make two keys on the same day: the **release key** signs every release, and the **backup key** stays in a drawer. It is needed only if the release key is lost or stolen.

1. On a computer you trust, best one started from a Linux stick with the network off, get [minisign](https://jedisct1.github.io/minisign/) and look at its version: `minisign -v`.
2. Make both keys, with **two different** strong passphrases:
   ```
   minisign -G -E -p release-key.pub -s ddayos-release.key
   minisign -G -E -p backup-key.pub -s ddayos-backup.key
   ```
   minisign 0.12 and older do not know `-E`. Leave it out there; they only make the right kind of key.
   With minisign 2.0 and newer it must be there. Without it you get a new kind of key (SLH-DSA), which the wizard cannot read.
3. Look into both `.pub` files. The second line must start with **`RW`**. Any other beginning, such as `U0`, is the wrong kind: delete the pair and make it again with `-E`.
4. Try both: sign any small file with each key and check it with `minisign -Vm FILE -p release-key.pub`. The signature must be in `FILE.minisig`. A `FILE.minisig2` means the wrong kind of key; giving it another name does not help.
5. Copy each `.key` file to two USB sticks of its own. Keep the backup key in another building. Write both passphrases on paper, apart from the sticks: without its passphrase a key is lost.
   The `.key` files must never be in this repository, on GitHub or in a chat.
6. Put your two `.pub` files in the place of `wizard/release-key.pub` and `wizard/backup-key.pub`, and commit them. Until then the wizard shows “Test build” and says that it has no backup key, and the release workflow stops.
7. Once a year: read both sticks of each key, and sign a test file with each.

## Each release

1. Set the version in `wizard/app/Cargo.toml` and `wizard/core/Cargo.toml`. In `wizard/release-numbers.json`, make `serial` one higher than in the last published release (the first one has 1). Run `cargo test` in `wizard/`, commit and push.
2. Push a tag with the same version: `git tag v0.1.0`, `git push origin v0.1.0`. The workflow *release* takes one to two hours and ends with a **draft** release.
3. Download `release.json` from the draft and sign it where the key is:
   ```
   minisign -Sm release.json -s ddayos-release.key
   ```
4. Upload `release.json.minisig` to the draft. It must have exactly this name.
5. Try the wizard from the draft on a real stick: put all files of the draft into one folder and start it with `--base FOLDER`. This PC then remembers the new number, and refuses the older published release until you publish.
6. Publish the draft. The wizard always uses the newest published release.

**Never go back.** Wizards refuse a release with a lower number than one they have used or came with. If a release is bad, publish a corrected one with a higher number. Do not just delete it: people who have its wizard could then use none.

GitHub takes less than 2 GiB for one file. The boot system is about 1.6 GB now; `tools/make_release.py` cuts anything above 1.9 GB into parts, and the wizard joins them.

## If the release key is lost or stolen

You need the backup key. Wizards already handed out follow a **key notice**, `keys.json`, signed with it.

1. On the offline PC make a new release key, as above. Write `keys.json` in a plain text editor. `number` is 1 the first time, and one higher each further time. `release_key` is the second line of the new `release-key.pub`:
   ```
   { "format": 1, "number": 1, "made": "2027-06-01",
     "release_key": "RW...",
     "reason": "The first key was lost." }
   ```
   Wizards show the reason. Sign it with the **backup** key: `minisign -Sm keys.json -s ddayos-backup.key`
2. If the key was **stolen**: delete releases that are not yours, and write a security notice on the project page. Compare `release.json` of the newest good release with your own copy, and sign it again with the new release key.
3. Try it: put `release.json`, `release.json.minisig`, `keys.json` and `keys.json.minisig` into one folder. `ddayos-stick make --image test.img --size 1000 --base FOLDER` with the **old** wizard must say that the project signs with a new key. That it then finds the image too small is right.
4. Upload all four files to the newest published release, in the place of the old ones, `keys.json` last. No new build is needed. For a minute wizards may refuse the release, which does no harm.
5. In the project: the new `wizard/release-key.pub`, then `wizard/keys.json`, `wizard/keys.json.minisig`, and `notice` in `wizard/release-numbers.json` with the number of the notice. Run `cargo test`. Every later release then contains the notice by itself. It must stay there for good: a wizard that has not seen it knows only the old key.

A wizard that has seen the notice refuses the old key from then on, even if the notice is taken away again. A wizard that has never seen it, and is given a folder or a page without it, still trusts the old key. Only a new wizard helps there.

**Backup key lost:** make a new one and put it into `wizard/backup-key.pub`. Leave `keys.json` and its signature as they are. Wizards handed out before go on working, but cannot follow a later change of the release key.
**Backup key stolen, or both keys lost:** make two new keys and a new wizard, and ask people on the project page to download it.
