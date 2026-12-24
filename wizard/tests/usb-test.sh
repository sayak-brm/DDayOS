# The wizard on real (virtual) USB drives. In a privileged container: /w work volume with a DDayOS image $IMAGE, /rel release files with ddayos-stick and test.pub, /src this folder.
export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends qemu-system-x86 qemu-utils ovmf socat mtools dosfstools exfatprogs e2fsprogs fdisk >/dev/null 2>&1; cd /tmp
cp /usr/share/OVMF/OVMF_VARS_4M.ms.fd v.fd; truncate -s 64M t.img; mkfs.vfat -n DDAYTEST t.img >/dev/null; mcopy -i t.img /src/usb-guest.sh ::go.sh
truncate -s 3G rel.img; mkfs.ext4 -q -L RELEASE -d /rel rel.img; qemu-img create -q -f qcow2 -b "/w/$IMAGE" -F raw run.qcow2
rm -f /w/good.img; truncate -s 5G /w/good.img; for f in hard twin1 twin2; do truncate -s 6G $f.img; echo "precious $f" | dd of=$f.img conv=notrunc status=none; done
echo 'type=7' | sfdisk -q /w/good.img; l=$(losetup -f --show -o 1048576 /w/good.img); mkfs.exfat -q -L OLD $l; losetup -d $l
b64() { base64 -w0; }; U=$(printf '[Unit]\nAfter=multi-user.target\n[Service]\nType=oneshot\nExecStart=/bin/sh -c "sleep 20; mkdir -p /run/ddaytest; mount /dev/disk/by-label/DDAYTEST /run/ddaytest && exec sh /run/ddaytest/go.sh"\n' | b64); N=$(printf '[Unit]\nWants=ddaytest.service\n' | b64)
usb() { echo "-drive file=$1,format=raw,if=none,id=$2,file.locking=off -device usb-storage,drive=$2,serial=$3,removable=$4"; }
timeout ${LIMIT:-560} qemu-system-x86_64 -smbios "type=11,value=io.systemd.credential.binary:systemd.extra-unit.ddaytest.service=$U" -smbios "type=11,value=io.systemd.credential.binary:systemd.unit-dropin.multi-user.target=$N" -machine q35,smm=on,accel=kvm -global driver=cfi.pflash01,property=secure,value=on -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd -drive if=pflash,format=raw,unit=1,file=v.fd \
  -cpu host -m 5000 -smp 4 -device qemu-xhci,p2=8,p3=8 -drive file=run.qcow2,format=qcow2,if=none,id=u -device usb-storage,drive=u,bootindex=1,serial=LIVE0001,removable=on $(usb /w/good.img g GOOD0001 on) $(usb hard.img h HARD0001 off) $(usb twin1.img a TWIN0001 on) $(usb twin2.img b TWIN0001 on) \
  -device virtio-scsi-pci -drive file=t.img,format=raw,if=none,id=d -device scsi-hd,drive=d -drive file=rel.img,format=raw,if=none,id=r -device scsi-hd,drive=r -display none -vga virtio -nic none
mtype -i t.img ::log.txt
