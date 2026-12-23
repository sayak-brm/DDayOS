# Recovery tools against prepared, damaged disk IMAGES in a privileged container. No real disk is involved.
export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends testdisk gddrescue ntfs-3g dosfstools exfatprogs e2fsprogs par2 restic age sleuthkit 7zip dmsetup fdisk python3 ca-certificates >/dev/null 2>&1
cd /tmp; ok() { if eval "$2" >/dev/null 2>&1; then echo "PASS $1"; else echo "FAIL $1"; fi; }
python3 - <<'P'
import os,zlib,struct,random
random.seed(5); os.makedirs("in",exist_ok=True)
def png(w,h):
    raw=b"".join(b"\0"+random.randbytes(w*3) for _ in range(h)); c=lambda t,d:struct.pack(">I",len(d))+t+d+struct.pack(">I",zlib.crc32(t+d))
    return b"\x89PNG\r\n\x1a\n"+c(b"IHDR",struct.pack(">IIBBBBB",w,h,8,2,0,0,0))+c(b"IDAT",zlib.compress(raw))+c(b"IEND",b"")
for i in range(5): open(f"in/photo{i}.png","wb").write(png(200+i*40,150))
open("in/letter.txt","w").write("Important letter\n"*200)
P
sha256sum in/*.png | cut -d' ' -f1 | sort > want; mkdir -p m
for fs in vfat exfat ntfs ext4; do
  rm -f d.img; truncate -s 96M d.img; case $fs in vfat) mkfs.vfat d.img;; exfat) mkfs.exfat d.img;; ntfs) mkfs.ntfs -F -q d.img;; ext4) mkfs.ext4 -q d.img;; esac >/dev/null 2>&1
  case $fs in ntfs) ntfs-3g d.img m;; *) mount -o loop d.img m;; esac && cp in/* m/ && sync && rm m/*.png && sync; umount m; before=$(sha256sum d.img)
  [ $fs = vfat ] && cp d.img vfat.img; rm -rf out.*; photorec /log /d out /cmd d.img partition_none,options,mode_ext2,fileopt,everything,disable,png,enable,search >/dev/null 2>&1
  n=$(find out.* -name '*.png' -exec sha256sum {} + 2>/dev/null | cut -d' ' -f1 | sort -u | comm -12 - want | wc -l)
  ok "photorec: $n of 5 deleted photos back from $fs" "[ $n -ge 4 ]"; ok "photorec left the $fs image unchanged" '[ "$before" = "$(sha256sum d.img)" ]'
done
# lost partition table
rm -f p.img; truncate -s 200M p.img; printf 'label: gpt\nsize=80M\nsize=80M\n' | sfdisk -q p.img; L=$(losetup -fP --show p.img); for i in 1 2 3; do [ -e ${L}p1 ] && break; partx -a $L 2>/dev/null; sleep 1; done
if [ -e ${L}p1 ]; then mkfs.ext4 -q ${L}p1; mkfs.vfat ${L}p2 >/dev/null; losetup -d $L; else losetup -d $L; for k in "2048 ext4" "165888 vfat"; do set -- $k; x=$(losetup -f --show -o $(($1*512)) --sizelimit $((80*1048576)) p.img); mkfs.$2 $x >/dev/null 2>&1; losetup -d $x; done; fi
dd if=/dev/zero of=p.img bs=512 count=34 conv=notrunc status=none; dd if=/dev/zero of=p.img bs=512 seek=$((409600-34)) count=34 conv=notrunc status=none
testdisk /list p.img > t0 2>&1; testdisk /log /cmd p.img partition_gpt,analyze,search,list > t1 2>&1; ok "testdisk finds both lost partitions" "grep -aqiE 'Linux filesys|ext4' t1 testdisk.log && grep -aqiE 'FAT16|FAT32|MS Data|EFI System' t1 testdisk.log"
# failing disk: 64 bad sectors in the middle
truncate -s 32M s.img; python3 -c "
import random;random.seed(1);open('s.img','r+b').write(random.randbytes(32<<20))"; L=$(losetup -f --show s.img); printf '0 30000 linear %s 0\n30000 64 error\n30064 35472 linear %s 30064\n' $L $L | dmsetup create ddaybad --noudevsync; dmsetup mknodes; ls -l /dev/mapper/ddaybad
ddrescue -n /dev/mapper/ddaybad r.img r.map >/dev/null 2>&1; ddrescue -d -r1 /dev/mapper/ddaybad r.img r.map > dr 2>&1
good=$(cmp -l s.img r.img | wc -l); sleep 1; dmsetup remove --retry ddaybad; losetup -d $L; ok "ddrescue copied all but the bad 32 KiB ($good bytes differ)" "[ $good -gt 0 ] && [ $good -le 32768 ]"
# archives: repair data, backup, encryption
cp in/photo0.png a.png; par2 create -q -q -r20 a.par2 a.png; python3 -c "
b=bytearray(open('a.png','rb').read());b[5000:5400]=bytes(400);open('a.png','wb').write(b)"; par2 repair -q -q a.par2 >/dev/null; ok "par2 repairs a damaged file" 'cmp a.png in/photo0.png'
export RESTIC_PASSWORD=test-only; restic init -q -r rr >/dev/null && restic -q -r rr backup in >/dev/null && restic -q -r rr restore latest --target back >/dev/null; ok "restic backs up and restores" 'diff -r in back/in || diff -r in back/tmp/in'; f=$(find rr/data -type f -size +10k | head -1); chmod u+w $f; printf X | dd of=$f bs=1 seek=300 conv=notrunc status=none; ok "restic notices a damaged backup" '! restic -r rr check --read-data'
age-keygen -o k 2>/dev/null; age -r "$(age-keygen -y k)" -o l.age in/letter.txt; ok "age encrypts and decrypts" 'age -d -i k l.age | cmp - in/letter.txt'
7z a -bso0 x.7z in >/dev/null; ok "7-Zip archive tests clean" '7z t x.7z'; ok "Sleuth Kit lists deleted files" 'fls -rd vfat.img | grep -qi png'
