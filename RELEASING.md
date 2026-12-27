# Making a release

For the project owner. GitHub builds everything; only you can sign it.

## Once, before the first release

You make two keys on the same day: the **release key** signs every release, and the **backup key** stays in a drawer. It is needed only if the release key is lost or stolen.

You need a Windows PC that you can take off the network, and sticks: one to carry files, two for the release key, two for the backup key.

1. **On your normal PC**, put minisign 2.0.1 and the two scripts onto the carry stick. Here it is `X:`; use the letters that Windows gives your sticks. In PowerShell, in the folder of this project:
   ```
   $u = 'https://github.com/jedisct1/minisign/releases/download/2.0.1/minisign-2.0.1-win64.zip'
   Invoke-WebRequest -UseBasicParsing $u -OutFile $env:TEMP\minisign.zip
   (Get-FileHash $env:TEMP\minisign.zip).Hash -eq 'c96dba875b7b8ad9c0e5f1341182ee1854f03f8b0315dfd7faa39a9770297bf9'
   ```
   It must say **True**. Anything else: delete the file and stop. The number is the one GitHub shows for this file on the [release page](https://github.com/jedisct1/minisign/releases/tag/2.0.1). Then:
   ```
   Expand-Archive $env:TEMP\minisign.zip $env:TEMP\minisign -Force
   Copy-Item $env:TEMP\minisign\minisign-win64\x86_64\minisign.exe, tools\make-keys.ps1, tools\sign-release.ps1 X:\
   ```
   On a PC with an ARM processor take `aarch64` instead of `x86_64`. Both scripts check `minisign.exe` once more, and accept only this version.
2. **On the PC for the keys**, pull out the network cable and turn off Wi-Fi. Plug in the carry stick (here `X:`), a stick for the release key (`Y:`) and one for the backup key (`Z:`). Then, in PowerShell:
   ```
   powershell -NoProfile -ExecutionPolicy Bypass -File X:\make-keys.ps1 -ReleaseTo Y:\ -BackupTo Z:\
   ```
   minisign asks for a passphrase for each key: twice to make it, and once more to test it. Take **two different** strong ones and write them on paper. The script never sees them.
   It stops when the PC has a network, when a key is there already, and when a place is a git checkout, a network folder or the folder of a cloud program. It knows the common cloud programs, not every one.
3. Copy the folder `release-key` to a second stick, and `backup-key` to another one. Keep the backup key in another building, and the paper apart from the sticks: without its passphrase a key is lost.
   The `.key` files must never be in this repository, on GitHub or in a chat, and their sticks never in a PC with a network.
4. Take the carry stick back. The folder `bring-back` on it has the two `.pub` files, which are not secret.

**Without Windows**, for example on a PC started from a Linux stick, do the same by hand: `minisign -G -E -p release-key.pub -s ddayos-release.key`, and the same for `backup-key.pub` and `ddayos-backup.key`. The `-E` must be there (minisign 0.12 and older do not know it; leave it out there). The second line of each `.pub` file must start with **`RW`**. `U0` is a new kind of key (SLH-DSA), which the wizard cannot read. Sign a small file with each key and check it with `minisign -Vm FILE -p release-key.pub`.

5. Put your two `.pub` files in the place of `wizard/release-key.pub` and `wizard/backup-key.pub`, and commit them. Until then the wizard shows “Test build” and says that it has no backup key, and the release workflow stops.
6. Once a year: read both sticks of each key, and sign a test file with each.

## Each release

1. Take the newest Debian: `python tools/snapshot_date.py newest`. The live system is built from the day in `image/snapshot-date`, so security fixes made later are **not** in it. The workflow stops if that day is more than 30 days ago.
   Then run `python build.py live`, `image` and `test`, and commit the file.
2. Set the version in `wizard/app/Cargo.toml` and `wizard/core/Cargo.toml`. In `wizard/release-numbers.json`, make `serial` one higher than in the last published release (the first one has 1). Run `cargo test` in `wizard/`, commit and push.
3. Push a tag with the same version: `git tag v0.1.0`, `git push origin v0.1.0`. The workflow *release* takes one to two hours and ends with a **draft** release.
4. Download `release.json` and `SHA256SUMS.txt` from the draft onto the carry stick. On the PC without network, with a stick of the release key in it:
   ```
   powershell -NoProfile -ExecutionPolicy Bypass -File X:\sign-release.ps1 -KeyFolder Y:\release-key -File X:\release.json
   ```
   It shows version, number and checksum before minisign asks for the passphrase, and checks the signature afterwards. The checksum must be the one in `SHA256SUMS.txt`.
   By hand: `minisign -Sm release.json -s ddayos-release.key`.
5. Upload `release.json.minisig` to the draft. It must have exactly this name.
6. Try the wizard from the draft on a real stick: put all files of the draft into one folder and start it with `--base FOLDER`. This PC then remembers the new number, and refuses the older published release until you publish.
7. Check that `SOURCES.md` and `ddayos-sources.tar.00`, `.01` and so on are in the draft: the source code of the free programs inside. **Never delete them while the release is there** ([why](docs/LICENCES.md)).
8. Publish the draft. The wizard always uses the newest published release.

**Before 23 March 2027:** GitHub's `ubuntu-22.04`, which builds the wizard for Linux, goes away. The plan is written in `.github/workflows/wizard.yml`.

**Never go back.** Wizards refuse a release with a lower number than one they have used or came with. If a release is bad, publish a corrected one with a higher number. Do not just delete it: people who have its wizard could then use none.

GitHub takes less than 2 GiB for one file. The boot system is about 1.6 GB now; `tools/make_release.py` cuts anything above 1.9 GB into parts, and the wizard joins them.

The step stops with a list when a part may not be published: a new part without a rule in `tools/licences.json`, a missing licence text, or a firmware package that may not be passed on. To see the same list at home:
```
python tools/licence_bundle.py work/folder --live work/live --audience base-pack
python tools/licence_bundle.py work/folder --live work/live --fetch-sources work/sources     (sizes only; add --download to fetch)
```

## If the release key is lost or stolen

You need the backup key. Wizards already handed out follow a **key notice**, `keys.json`, signed with it.

1. On the offline PC make a new release key, as above, with `-ReleaseTo` only and on a new stick. Move the old `release-key.pub` out of `bring-back` first. Write `keys.json` in a plain text editor. `number` is 1 the first time, and one higher each further time. `release_key` is the second line of the new `release-key.pub`:
   ```
   { "format": 1, "number": 1, "made": "2027-06-01",
     "release_key": "RW...",
     "reason": "The first key was lost." }
   ```
   Wizards show the reason. Sign it with the **backup** key: `sign-release.ps1 -KeyFolder Z:\backup-key -File X:\keys.json`, started as above. By hand: `minisign -Sm keys.json -s ddayos-backup.key`
2. If the key was **stolen**: delete releases that are not yours, and write a security notice on the project page. Compare `release.json` of the newest good release with your own copy, and sign it again with the new release key.
3. Try it: put `release.json`, `release.json.minisig`, `keys.json` and `keys.json.minisig` into one folder. `ddayos-stick make --image test.img --size 1000 --base FOLDER` with the **old** wizard must say that the project signs with a new key. That it then finds the image too small is right.
4. Upload all four files to the newest published release, in the place of the old ones, `keys.json` last. No new build is needed. For a minute wizards may refuse the release, which does no harm.
5. In the project: the new `wizard/release-key.pub`, then `wizard/keys.json`, `wizard/keys.json.minisig`, and `notice` in `wizard/release-numbers.json` with the number of the notice. Run `cargo test`. Every later release then contains the notice by itself. It must stay there for good: a wizard that has not seen it knows only the old key.

A wizard that has seen the notice refuses the old key from then on, even if the notice is taken away again. A wizard that has never seen it, and is given a folder or a page without it, still trusts the old key. Only a new wizard helps there.

**Backup key lost:** make a new one and put it into `wizard/backup-key.pub`. Leave `keys.json` and its signature as they are. Wizards handed out before go on working, but cannot follow a later change of the release key.
**Backup key stolen, or both keys lost:** make two new keys and a new wizard, and ask people on the project page to download it.
