# Boot the stick image in QEMU with Secure Boot, once per step. In a privileged container; /w work volume with ddayos.img, /src image folder. Results go to /w/boot-test.
export DEBIAN_FRONTEND=noninteractive; # FIRMWARE: secure (UEFI with Secure Boot, default), uefi (without it) or bios (an old PC)
FIRMWARE=${FIRMWARE:-secure}; apt-get update -qq; apt-get install -y -qq --no-install-recommends qemu-system-x86 qemu-utils ovmf seabios socat netpbm mtools dosfstools >/dev/null 2>&1; cd /tmp
O=/usr/share/OVMF; case $FIRMWARE in
secure) cp $O/OVMF_VARS_4M.ms.fd v.fd; FW="-machine q35,smm=on,accel=kvm -global driver=cfi.pflash01,property=secure,value=on -drive if=pflash,format=raw,unit=0,readonly=on,file=$O/OVMF_CODE_4M.ms.fd -drive if=pflash,format=raw,unit=1,file=v.fd";;
uefi) cp $O/OVMF_VARS_4M.fd v.fd; FW="-machine q35,accel=kvm -drive if=pflash,format=raw,unit=0,readonly=on,file=$O/OVMF_CODE_4M.fd -drive if=pflash,format=raw,unit=1,file=v.fd";;
bios) FW="-machine q35,accel=kvm";; esac
 rm -f /tmp/t.img; truncate -s 64M /tmp/t.img; mkfs.vfat -n DDAYTEST /tmp/t.img >/dev/null; mcopy -i /tmp/t.img /src/test/ddaytest.sh ::
# The image holds no test code. The virtual machine hands systemd one extra unit (a "credential"); a real PC cannot do that by accident.
b64() { base64 -w0; }
UNIT=$(printf '[Unit]\nAfter=multi-user.target lightdm.service\n[Service]\nType=oneshot\nExecStart=/bin/sh -c "for i in 1 2 3 4 5 6 7 8 9 10; do [ -e /dev/disk/by-label/DDAYTEST ] && break; sleep 2; done; mkdir -p /run/ddaytest; mount /dev/disk/by-label/DDAYTEST /run/ddaytest && exec sh /run/ddaytest/ddaytest.sh"\n' | b64)
WANT=$(printf '[Unit]\nWants=ddaytest.service\n' | b64)
R=/w/boot-test-$(basename "${IMAGE:-ddayos.img}" .img)-$FIRMWARE; mkdir -p "$R"
S1="type=11,value=io.systemd.credential.binary:systemd.extra-unit.ddaytest.service=$UNIT"; S2="type=11,value=io.systemd.credential.binary:systemd.unit-dropin.multi-user.target=$WANT"
# The image itself is never changed: the machine writes to a throwaway layer on top.
qemu-img create -q -f qcow2 -b "/w/${IMAGE:-ddayos.img}" -F raw /tmp/run.qcow2
key() { for k in "$@"; do echo "sendkey $k" | socat - unix-connect:m >/dev/null; sleep 0.15; done; }
shot() { echo "screendump /tmp/s.ppm" | socat - unix-connect:m >/dev/null 2>&1; sleep 1; pnmtopng s.ppm > "$R/$1.png" 2>/dev/null; }
# Wait for what the screen should show, not for a fixed time: keys sent too early are lost. Brightness 0 to 255, the average of the picture.
bright() { echo "screendump /tmp/b.ppm" | socat - unix-connect:m >/dev/null 2>&1; sleep 0.5; pamsumm -mean -brief b.ppm 2>/dev/null || echo 0; }
until_screen() { # lowest and highest brightness, seconds. Twice in a row, so that a flicker does not count
  hit=0; for i in $(seq $3); do v=$(bright); if awk "BEGIN { exit !($v >= $1 && $v <= $2) }"; then hit=$((hit + 1)); [ $hit = 2 ] && return 0; else hit=0; fi; sleep 0.5; done; echo "the screen never showed what was expected (last brightness $v)"; return 1
}
go() { # step, menu downs, passphrase?, memory, image
  echo "$1 $FIRMWARE ${MENU:-grub}" > step.txt; mcopy -o -i /tmp/t.img step.txt ::
  qemu-system-x86_64 -smbios "$S1" -smbios "$S2" $FW -cpu host -m ${4:-8192} -smp 4 \
    -drive file=${5:-/tmp/run.qcow2},format=qcow2,if=none,id=u,file.locking=off -device qemu-xhci -device usb-storage,drive=u,bootindex=1 -device virtio-scsi-pci -drive file=/tmp/t.img,format=raw,if=none,id=d -device scsi-hd,drive=d -vga virtio -display none -nic none -monitor unix:m,server,nowait & Q=$!
  until_screen 8 60 40; sleep 1; case $1 in normal|menu) shot bootmenu;; esac; n=$2; while [ $n -gt 0 ]; do key down; n=$((n - 1)); done; key ret
  if [ "$3" = pass ]; then sleep 3; until_screen 0.02 6 60; sleep 1; shot "$1-ask"; for c in t u l i p minus a n c h o r minus v e l v e t minus c a n y o n; do key $c; done; key ret; fi
  for i in $(seq ${LIMIT:-90}); do kill -0 $Q 2>/dev/null || break; sleep 5; [ "$1" = look ] && shot "look-$i"; [ $i = 14 ] && shot "$1"; [ $i = 60 ] && shot "$1-late"; done
  if kill -0 $Q 2>/dev/null; then echo "step $1 did not finish"; shot "$1-stuck"; kill $Q; fi; wait $Q 2>/dev/null
}
for s in "$@"; do case $s in normal) go normal 0;; menu) go menu 0 "" 3000;; menu-safe) go menu 2 "" 3000;; tools) go tools 0;; look) go look 0;; save) go save 1 pass;; again) go again 1 pass;; clean) go clean 0;; cpu) go cpu 2;; large) LIMIT=500 go large 0 "" 14200;; esac; done
mtype -i /tmp/t.img ::log.txt | tee $R/boot-log.txt
