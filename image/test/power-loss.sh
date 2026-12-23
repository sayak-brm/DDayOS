#!/bin/bash
# Pull the stick 20 times in the middle of writing. In a privileged container with /w/ddayos-copy.img (file only). The device is cut off with device-mapper.
export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends dmsetup exfatprogs gdisk >/dev/null 2>&1; cd /w; I=ddayos-copy.img   # a COPY of ddayos.img: this test writes to it
mkdir -p /m
s=$(sgdisk -i 1 $I | awk '/First sector/{print $3}'); e=$(sgdisk -i 1 $I | awk '/Last sector/{print $3}'); L=$(losetup -f --show $I); n=$((e-s+1)); N=ddaypull
bs=$(sgdisk -i 2 $I | awk '/First sector/{print $3}'); sum_boot() { dd if=$I bs=1M skip=$((bs/2048)) count=2560 status=none | sha256sum; }; before=$(sum_boot)
dmsetup create $N --noudevsync --table "0 $n linear $L $s"; dmsetup mknodes; D=/dev/mapper/$N
mount $D /m; (cd /m && find . -type f -size -20M ! -path './my-files/*' ! -name SHA256SUMS -exec sha256sum {} + > /tmp/sums); umount /m; echo "$(wc -l < /tmp/sums) files watched"; bad=0; dirty=0; lost=0
for i in $(seq 20); do
  mount $D /m || { echo "round $i: cannot mount"; bad=$((bad+1)); break; }
  echo "kept $i" > /m/my-files/kept-$i.txt; sync
  (k=0; while :; do head -c $((RANDOM*40+1)) /dev/urandom > /m/my-files/w-$i-$k 2>/dev/null || break; [ $((k%5)) = 4 ] && rm -f /m/my-files/w-$i-$((k-2)); [ $((k%7)) = 0 ] && sync -f /m; k=$((k+1)); done) & W=$!
  sleep 0.$((RANDOM%9+1)); sleep $((RANDOM%2)); dmsetup suspend --nolockfs $N; dmsetup load $N --table "0 $n error"; dmsetup resume $N
  sleep 0.3; kill $W 2>/dev/null; wait $W 2>/dev/null; umount /m 2>/dev/null || umount -l /m; sleep 0.3
  dmsetup suspend --nolockfs $N; dmsetup load $N --table "0 $n linear $L $s"; dmsetup resume $N; blockdev --flushbufs $D
  fsck.exfat -n $D >/dev/null 2>&1 || dirty=$((dirty+1)); fsck.exfat -p $D >/tmp/f 2>&1; r=$?; [ $r -le 1 ] || { fsck.exfat -y $D >/tmp/f 2>&1; r=$?; }
  mount $D /m || { echo "round $i: not mountable after repair ($r)"; bad=$((bad+1)); continue; }
  (cd /m && sha256sum --quiet -c /tmp/sums) >/tmp/c 2>&1 || { bad=$((bad+1)); echo "round $i:"; head -3 /tmp/c; }
  for k in $(seq $i); do grep -q "kept $k" /m/my-files/kept-$k.txt 2>/dev/null || { lost=$((lost+1)); echo "round $i: kept-$k lost"; }; done
  rm -rf /m/my-files/w-*; umount /m
done
dmsetup remove --retry $N; losetup -d $L; [ "$before" = "$(sum_boot)" ] && echo "PASS boot partition unchanged after 20 cuts" || echo "FAIL boot partition changed"
echo "needed repair: $dirty of 20, saved files lost: $lost, rounds with damaged DDayOS files: $bad"; [ $bad = 0 ] && echo "PASS all DDayOS files intact" || echo "FAIL"
