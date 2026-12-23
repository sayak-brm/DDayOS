# Build a DDayOS stick IMAGE FILE in a privileged container. Never given a real drive: it refuses block devices.
# /esp boot files (from build-live.sh), /data DDayOS folder, /src this folder, /w output folder. $1 = output file, $2 = size in bytes (default: 92.5% of a 32 GB stick)
set -e; out=$1; size=${2:-29599203328}; [ -b "$out" ] && { echo "refusing a real drive"; exit 1; }
export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends gdisk dosfstools exfatprogs mount util-linux >/dev/null 2>&1
# Work on a native Linux file system. Writing through a loop device straight onto a Windows or Mac folder shared by
# Docker once lost 632 KiB without any error, so there the image is made inside Docker and copied out afterwards.
final=$out; case $(stat -f -c %T "$(dirname "$out")") in ext2/ext3|xfs|btrfs|zfs) ;; *) mkdir -p /build; out=/build/$(basename "$final"); echo "building inside Docker (needs about 22 GB there), then copying out";; esac
rm -f "$out" "$final.sha256"; truncate -s "$size" "$out"
if losetup -j "$out" | grep -q .; then echo "Another build still uses this image. Wait for it to end."; exit 1; fi
trap 'r=$?; set +e; umount /mnt/b /mnt/d 2>/dev/null; losetup -j "$out" | cut -d: -f1 | while read -r l; do losetup -d "$l"; done; exit $r' EXIT INT TERM
M=1048576; boot=$((2560 * M)); saved=$((2048 * M)); data=$(((size - boot - saved - 4 * M) / M * M))
used=$(du -sbL /data | cut -f1); [ $((data - used)) -ge $((2100 * M)) ] || { echo "TOO BIG: the contents take $((used / M)) MiB, and this stick size allows $((data / M - 2100)) MiB with 2 GiB left for files. Leave something out or use a larger --stick."; exit 1; }
e=$(du -sb /esp | cut -f1); [ $((boot - e)) -ge $((200 * M)) ] || { echo "TOO BIG: the boot files take $((e / M)) MiB of $((boot / M))."; exit 1; }
sgdisk -Z "$out" >/dev/null 2>&1 || true
sgdisk -a 2048 -n 1:1M:+$((data / M))M -t 1:0700 -c 1:ddayos-data -n 2:0:+2560M -t 2:ef00 -c 2:ddayos-boot -n 3:0:+2048M -t 3:8309 -c 3:ddayos-saved "$out" >/dev/null
sgdisk -A 3:set:62 -A 3:set:63 "$out" >/dev/null   # Windows: hide, no drive letter, so it does not offer to format it
sgdisk -v "$out" | tail -1; sgdisk -p "$out" | tail -4
part() { o=$(sgdisk -i $1 "$out" | awk '/First sector/ { print $3 }'); e=$(sgdisk -i $1 "$out" | awk '/Last sector/ { print $3 }'); losetup -f --show -o $((o * 512)) --sizelimit $(((e - o + 1) * 512)) "$out"; }
v=$(part 3); dd if=/dev/zero of="$v" bs=1M count=64 conv=fsync status=none; losetup -d "$v"   # the saved area must look empty
b=$(part 2); mkfs.vfat -F 32 -n DDAYBOOT "$b" >/dev/null; mkdir -p /mnt/b /mnt/d; mount "$b" /mnt/b
cp -r /esp/EFI /esp/live /mnt/b/; for v in /mnt/b/live/vmlinuz-*; do mv "$v" /mnt/b/live/vmlinuz; done; for v in /mnt/b/live/initrd.img-*; do mv "$v" /mnt/b/live/initrd.img; done
touch /mnt/b/live/ddayos-boot; cp /src/boot.png /mnt/b/live/boot.png; for d in EFI/debian EFI/boot boot/grub; do mkdir -p /mnt/b/$d; cp /src/grub.cfg /mnt/b/$d/grub.cfg; done
(cd /mnt/b && find . -type f ! -name SHA256SUMS -exec sha256sum {} + > SHA256SUMS); df -h /mnt/b | tail -1; umount /mnt/b; losetup -d "$b"
d=$(part 1); mkfs.exfat -q -L DDAYOS "$d"; mount "$d" /mnt/d;  cp -r /data/. /mnt/d/; free=$(df -B1 --output=avail /mnt/d | tail -1); df -h /mnt/d | tail -1; umount /mnt/d; losetup -d "$d"
echo "free on the data partition: $((free / M)) MiB"; [ "$free" -ge $((2048 * M)) ] || { echo "TOO FULL: less than 2 GiB left"; exit 1; }
# Read everything back from the image, not from memory, before calling it good.
echo "checking every file in the image"; sync; echo 3 > /proc/sys/vm/drop_caches 2>/dev/null || true
b=$(part 2); mount -o ro "$b" /mnt/b; (cd /mnt/b && sha256sum --quiet -c SHA256SUMS); umount /mnt/b; losetup -d "$b"
d=$(part 1); fsck.exfat -n "$d" >/dev/null; mount -o ro "$d" /mnt/d; (cd /mnt/d && sha256sum --quiet -c SHA256SUMS); echo "$(wc -l < /mnt/d/SHA256SUMS) files are right"; umount /mnt/d; losetup -d "$d"
echo "making the checksum"; sum=$(sha256sum "$out" | cut -d' ' -f1)
if [ "$out" != "$final" ]; then echo "copying out"; cp --sparse=never "$out" "$final.part"; mv "$final.part" "$final"; fi
echo "$sum  $(basename "$final")" > "$final.sha256"; echo IMAGE READY
