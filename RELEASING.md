# Making a release

For the project owner. GitHub builds everything; only you can sign it.

## Once, before the first release

1. On a computer you trust, install [minisign](https://jedisct1.github.io/minisign/) and make the key. Choose a strong passphrase:
   ```
   minisign -G -p release-key.pub -s ddayos-release.key
   ```
2. Keep `ddayos-release.key` offline, with a copy in a second safe place. It must never be in this repository, on GitHub or in a chat.
   If it is lost, wizards already handed out cannot use new releases. If it is stolen, someone else could sign one.
3. Replace `wizard/release-key.pub` with your `release-key.pub` and commit it. Until then the wizard shows “Test build”, and the release workflow stops.

## Each release

1. Take the newest Debian: `python tools/snapshot_date.py newest`. The live system is built from the day in `image/snapshot-date`, so security fixes made later are **not** in it. The workflow stops if that day is more than 30 days ago.
   Then run `python build.py live`, `image` and `test`, and commit the file.
2. Set the version in `wizard/app/Cargo.toml` and `wizard/core/Cargo.toml`, run `cargo test` in `wizard/`, commit and push.
3. Push a tag with the same version: `git tag v0.1.0`, `git push origin v0.1.0`. The workflow *release* takes one to two hours and ends with a **draft** release.
4. Download `release.json` from the draft and sign it where the key is:
   ```
   minisign -Sm release.json -s ddayos-release.key
   ```
5. Upload `release.json.minisig` to the draft.
6. Try the wizard from the draft on a real stick: put all files of the draft into one folder and start it with `--base FOLDER`.
7. Check that `SOURCES.md` and `ddayos-sources.tar.00`, `.01` and so on are in the draft: the source code of the free programs inside. **Never delete them while the release is there** ([why](docs/LICENCES.md)).
8. Publish the draft. The wizard always uses the newest published release.

**Before 23 March 2027:** GitHub's `ubuntu-22.04`, which builds the wizard for Linux, goes away. The plan is written in `.github/workflows/wizard.yml`.

GitHub takes less than 2 GiB for one file. The boot system is about 1.6 GB now; `tools/make_release.py` cuts anything above 1.9 GB into parts, and the wizard joins them.

The step stops with a list when a part may not be published: a new part without a rule in `tools/licences.json`, a missing licence text, or a firmware package that may not be passed on. To see the same list at home:
```
python tools/licence_bundle.py work/folder --live work/live --audience base-pack
python tools/licence_bundle.py work/folder --live work/live --fetch-sources work/sources     (sizes only; add --download to fetch)
```
