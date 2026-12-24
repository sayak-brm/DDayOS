#!/bin/sh
# Makes the signed files in tests/signed/ again. Needs minisign. TEST KEYS ONLY: they are made here, used once and thrown away,
# so nobody can sign with them later. They have nothing to do with the keys of the project.
set -eu
out=$(cd "$(dirname "$0")" && pwd)/${1:-signed}; t=$(mktemp -d); trap 'rm -rf "$t"' EXIT; mkdir -p "$out"; rm -f "$out"/*; cd "$t"
minisign -v | grep -q '^minisign 0\.' && kind= || kind=-E
for k in release1 release2 release3 backup1 backup2; do minisign -G -W $kind -p $k.pub -s $k.key >/dev/null; sed "1s/.*/untrusted comment: TEST KEY $k/" $k.pub > "$out/$k.pub"; done
key() { sed -n 2p $1.pub; }
sign() { minisign -S -W -s $2.key -m $1 -c 'signature by a TEST KEY' -t "test file $1" >/dev/null 2>&1; [ -s $1.minisig ]; cp $1 $1.minisig "$out/"; }
list() { printf '{"format":%s,"serial":%s,"made":"%s","version":"0.%s.0","boot":{"parts":[],"raw_size":0,"raw_sha256":""},"boot_mib":1,"bootmenu_at":0,"limine":{"mbr":"","stage2":"x","stage2_at":0},"pack":{"parts":[],"raw_size":0,"raw_sha256":""},"groups":[],"items":[],"presets":[],"regions":{},"maps":"","world_mb":0}\n' "${5:-1}" $2 "$3" $2 > $1.json; sign $1.json $4; }
notice() { printf '{ "format": %s, "number": %s, "made": "2027-06-01",\n  "release_key": "%s",\n  "reason": "A test." }\n' "${5:-1}" $2 "$3" > $1.json; sign $1.json $4; }
# lists: name, serial, day, key, format
list r1-3 3 2099-01-01 release1; list r1-5 5 2099-03-01 release1; list r1-5-old 5 2020-03-01 release1; list r1-huge 999999999 2099-04-01 release1; list r1-over 1000000001 2099-04-01 release1; list r1-zero 0 2099-04-01 release1
list r1-day 5 soon release1; list r1-format2 5 2099-03-01 release1 2; list r2-4 4 2099-02-01 release2; list r2-6 6 2099-05-01 release2; list r3-7 7 2099-06-01 release3
# notices: name, number, new key, signed by, format
notice n1 1 "$(key release2)" backup1; notice n1-other 1 "$(key release3)" backup1; notice n2 2 "$(key release3)" backup1; notice n1-by-release 1 "$(key release2)" release1; notice n1-by-backup2 1 "$(key release2)" backup2; notice n2-by-backup2 2 "$(key release3)" backup2
notice n1-format2 1 "$(key release2)" backup1 2; notice n1-newkind 1 "U0$(key release2 | cut -c3-)" backup1; notice n1-is-backup 1 "$(key backup1)" backup1; notice n0 0 "$(key release2)" backup1
ls "$out" | wc -l
