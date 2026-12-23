# Boot the stick image in QEMU with Secure Boot, once per step. In a privileged container; /w work volume with ddayos.img, /src image folder. Results go to /w/boot-test.
export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends qemu-system-x86 qemu-utils ovmf socat netpbm mtools dosfstools >/dev/null 2>&1; cd /tmp
cp /usr/share/OVMF/OVMF_VARS_4M.ms.fd v.fd; rm -f /tmp/t.img; truncate -s 64M /tmp/t.img; mkfs.vfat -n DDAYTEST /tmp/t.img >/dev/null; mcopy -i /tmp/t.img /src/test/ddaytest.sh ::
# The image holds no test code. The virtual machine hands systemd one extra unit (a "credential"); a real PC cannot do that by accident.
b64() { base64 -w0; }
UNIT=$(printf '[Unit]\nAfter=multi-user.target lightdm.service\n[Service]\nType=oneshot\nExecStart=/bin/sh -c "for i in 1 2 3 4 5 6 7 8 9 10; do [ -e /dev/disk/by-label/DDAYTEST ] && break; sleep 2; done; mkdir -p /run/ddaytest; mount /dev/disk/by-label/DDAYTEST /run/ddaytest && exec sh /run/ddaytest/ddaytest.sh"\n' | b64)
WANT=$(printf '[Unit]\nWants=ddaytest.service\n' | b64)
mkdir -p /w/boot-test
S1="type=11,value=io.systemd.credential.binary:systemd.extra-unit.ddaytest.service=$UNIT"; S2="type=11,value=io.systemd.credential.binary:systemd.unit-dropin.multi-user.target=$WANT"
# The image itself is never changed: the machine writes to a throwaway layer on top.
qemu-img create -q -f qcow2 -b /w/ddayos.img -F raw /tmp/run.qcow2
key() { for k in "$@"; do echo "sendkey $k" | socat - unix-connect:m >/dev/null; sleep 0.15; done; }
shot() { echo "screendump /tmp/s.ppm" | socat - unix-connect:m >/dev/null 2>&1; sleep 1; pnmtopng s.ppm > "/w/boot-test/$1.png" 2>/dev/null; }
go() { # step, menu downs, passphrase?, memory, image
  echo "$1" > step.txt; mcopy -o -i /tmp/t.img step.txt ::
  qemu-system-x86_64 -smbios "$S1" -smbios "$S2" -machine q35,smm=on,accel=kvm -cpu host -m ${4:-8192} -smp 4 -global driver=cfi.pflash01,property=secure,value=on -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd -drive if=pflash,format=raw,unit=1,file=v.fd \
    -drive file=${5:-/tmp/run.qcow2},format=qcow2,if=none,id=u,file.locking=off -device qemu-xhci -device usb-storage,drive=u,bootindex=1 -device virtio-scsi-pci -drive file=/tmp/t.img,format=raw,if=none,id=d -device scsi-hd,drive=d -vga virtio -display none -nic none -monitor unix:m,server,nowait & Q=$!
  sleep 7; [ "$1" = normal ] && shot menu; n=$2; while [ $n -gt 0 ]; do key down; n=$((n - 1)); done; key ret
  if [ "$3" = pass ]; then sleep 25; shot "$1-ask"; for c in t u l i p minus a n c h o r minus v e l v e t minus c a n y o n; do key $c; done; key ret; fi
  for i in $(seq ${LIMIT:-90}); do kill -0 $Q 2>/dev/null || break; sleep 5; [ $i = 14 ] && shot "$1"; [ $i = 60 ] && shot "$1-late"; done
  if kill -0 $Q 2>/dev/null; then echo "step $1 did not finish"; shot "$1-stuck"; kill $Q; fi; wait $Q 2>/dev/null
}
for s in "$@"; do case $s in normal) go normal 0;; save) go save 1 pass;; again) go again 1 pass;; clean) go clean 0;; cpu) go cpu 2;; large) LIMIT=500 go large 0 "" 14200;; esac; done
mtype -i /tmp/t.img ::log.txt | tee /w/boot-test/boot-log.txt
