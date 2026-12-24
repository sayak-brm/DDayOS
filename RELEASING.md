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
6. Put your `release-key.pub` in the place of `wizard/release-key.pub` and commit it. Until then the wizard shows “Test build”, and the release workflow stops.

## Each release

1. Set the version in `wizard/app/Cargo.toml` and `wizard/core/Cargo.toml`, run `cargo test` in `wizard/`, commit and push.
2. Push a tag with the same version: `git tag v0.1.0`, `git push origin v0.1.0`. The workflow *release* takes one to two hours and ends with a **draft** release.
3. Download `release.json` from the draft and sign it where the key is:
   ```
   minisign -Sm release.json -s ddayos-release.key
   ```
4. Upload `release.json.minisig` to the draft. It must have exactly this name.
5. Try the wizard from the draft on a real stick: put all files of the draft into one folder and start it with `--base FOLDER`.
6. Publish the draft. The wizard always uses the newest published release.

GitHub takes less than 2 GiB for one file. The boot system is about 1.6 GB now; `tools/make_release.py` cuts anything above 1.9 GB into parts, and the wizard joins them.
