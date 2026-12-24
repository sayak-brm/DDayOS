"""Six made-up PCs for the tests: what their programs would print. Nothing here comes from a real PC. Every serial number, address and name is invented.
`secrets` lists what must never appear in a report."""
import json, textwrap
d = textwrap.dedent


def cpuinfo(name, cores, threads, flags, mhz): return "Architecture:             x86_64\nCPU(s):                   %d\nVendor ID:                x\nModel name:               %s\nThread(s) per core:       2\nCore(s) per socket:       %d\nSocket(s):                1\nCPU max MHz:              %s\nFlags:                    fpu sse4_2 %s\n" % (threads, name, cores, mhz, flags)
def meminfo(gib): k = int(gib * 1048576); return "MemTotal:       %d kB\nMemFree:        %d kB\nMemAvailable:   %d kB\n" % (k, k // 2, k * 7 // 10)
def dimm(size, kind, speed, serial): return d(f"""\
    Handle 0x0040, DMI type 17, 92 bytes
    Memory Device
    \tTotal Width: 64 bits
    \tSize: {size}
    \tForm Factor: SODIMM
    \tLocator: ChannelA-DIMM0
    \tType: {kind}
    \tSpeed: {speed}
    \tManufacturer: Samsung
    \tSerial Number: {serial}
    \tAsset Tag: 9876543210
    \tPart Number: M471A1K43DB1-CTD
    \tConfigured Memory Speed: {speed}
    """)
EMPTY = "Handle 0x0041, DMI type 17, 40 bytes\nMemory Device\n\tSize: No Module Installed\n\tSerial Number: Not Specified\n"
def disk(name, size, tran, parts, rota=False, rm=False, model="", serial="", wwn=""): return dict(name=name, type="disk", size=size, rota=rota, rm=rm, tran=tran, fstype=None, mountpoints=[None], model=model, serial=serial, wwn=wwn, children=parts)
def part(name, fs, label="", uuid="", mount=None, plabel=""): return dict(name=name, type="part", size=1 << 30, rota=False, rm=False, tran=None, fstype=fs, mountpoints=[mount], label=label, uuid=uuid, partlabel=plabel)
def stick(name, model="USB 3.2Gen1", mount="/media/ddayos"):
    return disk(name, 61530439680, "usb", [part(name + "1", "exfat", "DDAYOS", "AAAA-0001", mount, "ddayos-data"), part(name + "2", "vfat", "DDAYBOOT", "AAAA-0002", "/run/live/medium", "ddayos-boot"), part(name + "3", None, plabel="ddayos-saved")], rm=True, model=model, serial="STICKSERIAL0001")

GRUB = "BOOT_IMAGE=/live/vmlinuz boot=live components hostname=ddayos username=dday noswap live-media=/dev/disk/by-partlabel/ddayos-boot quiet"
LIMINE = "boot=live components hostname=ddayos username=dday noswap live-media=/dev/disk/by-partlabel/ddayos-boot quiet"
DB11 = "[key 1]\nSHA1 Fingerprint: 58:0a:6f:4c:c4:e4:b6:69:b9:eb:dc:1b:2b:3e:08:7b:80:d0:67:8d\n        Issuer: C=US, O=Microsoft Corporation, CN=Microsoft Root\n        Subject: C=US, CN=Microsoft Windows Production PCA 2011\n[key 2]\n        Subject: C=US, CN=Microsoft Corporation UEFI CA 2011\n"
DB23 = DB11 + "[key 3]\n        Subject: C=US, O=Microsoft Corporation, CN=Windows UEFI CA 2023\n[key 4]\n        Subject: C=US, O=Microsoft Corporation, CN=Microsoft UEFI CA 2023\n"
SS = "LISTEN 0 512 127.0.0.1:8789 0.0.0.0:*\nLISTEN 0 512 127.0.0.1:8790 0.0.0.0:*\nLISTEN 0 512 127.0.0.1:39417 0.0.0.0:*\n"
XRANDR = d("""\
    Screen 0: minimum 320 x 200, current {now}, maximum 16384 x 16384
    {out} connected primary {now}+0+0 (normal left inverted right x axis y axis) {mm}
       {best}     60.00{star1}+  59.93
       1024x768      60.04{star2}   60.00
    DP-1 disconnected (normal left inverted right x axis y axis)
    """)
def screen(out, best, now=None, mm="344mm x 194mm"): now = now or best; return XRANDR.format(out=out, best=best, now=now, mm=mm, star1="*" if now == best else " ", star2=" " if now == best else "*")


class FakePC:
    """Answers like report.sh's PC class, from the texts above."""
    def __init__(self, name, files, runs, links=None, secrets=(), expect=None): self.name, self.files, self.runs, self.links, self.secrets, self.expect, self.asked = name, files, runs, links or {}, list(secrets), expect or {}, []
    def read(self, path, limit=0): return self.files.get(path, "").strip("\0\n ")
    def exists(self, path): return any(k == path or k.startswith(path + "/") for k in list(self.files) + list(self.links))
    def real(self, path): return self.links.get(path, path)
    def glob(self, pattern):
        import re
        rx, out = re.compile("".join("[^/]*" if c == "*" else re.escape(c) for c in pattern) + r"(?=/|$)"), set()
        for k in list(self.files) + list(self.links):
            m = rx.match(k)
            if m: out.add(m.group())
        return sorted(out)
    def run(self, *a, limit=0, root=False):
        line = " ".join(a); self.asked.append(("sudo " if root else "") + line)
        best = max((k for k in self.runs if line.startswith(k)), key=len, default=None)
        return self.runs[best] if best else ""


def make(name, dmi, cpu, ram, dimms, cmdline, sb, db, lock, lspci, disks, src, net, vulkan="", x="", sound="", errors="", warnings="", boot="Startup finished in 6.312s (firmware) + 11.020s (loader) + 3.911s (kernel) + 14.007s (userspace) = 35.250s \n",
         failed="", stat="  812 0 41222 90 0 0 0 0 0 60 90", files=None, links=None, serial="", secrets=(), nmcli="", wifi="", ssids="", saved="", rfkill="", ip="", expect=None, info="", list_devices="", virt="none"):
    f = {"/proc/cmdline": cmdline, "/sys/kernel/security/lockdown": lock, "/proc/meminfo": meminfo(ram), "/proc/swaps": "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n", "/etc/hostname": "ddayos", "/proc/uptime": "212.40 800.1", "/run/ddayos-fsck.log": "/dev/sda1: clean. directories 40, files 512"}
    f.update({"/sys/class/dmi/id/" + k: v for k, v in dmi.items()})
    if sb is not None: f["/sys/firmware/efi/fw_platform_size"] = "64"
    for k in disks:
        if k["name"] != src[:-1]: f["/sys/block/%s/stat" % k["name"]] = stat
    f.update(files or {})
    ln = {"/dev/disk/by-partlabel/ddayos-boot": "/dev/" + src, "/sys/block/" + src[:-1]: "/sys/devices/pci0000:00/0000:00:14.0/usb2/2-1/2-1:1.0/host0/target0:0:0/0:0:0:0/block/" + src[:-1]}
    f["/sys/devices/pci0000:00/0000:00:14.0/usb2/2-1/speed"] = "5000"; f["/sys/devices/pci0000:00/0000:00:14.0/usb2/2-1/idVendor"] = "0781"; ln.update(links or {})
    for i, (kind, driver, mac) in enumerate(net):
        p = "/sys/class/net/" + ("wlp%ds0" % i if kind == "wifi" else "enp%ds0" % i); f[p + "/address"] = mac; f[p + "/device/uevent"] = ""; ln[p + "/device/driver"] = "/sys/bus/pci/drivers/" + driver; secrets = list(secrets) + [mac]
        if kind == "wifi": f[p + "/wireless/x"] = ""
    r = {"mokutil --sb-state": sb or "", "mokutil --db": db, "lscpu": cpu, "lspci -nnk": lspci, "dmidecode -t memory": "\n".join(dimms), "dmidecode -s system-serial-number": serial, "dmidecode -s baseboard-serial-number": "Default string", "systemd-detect-virt": virt, "uname -r": "6.12.122+deb13-amd64\n",
         "systemd-analyze time": boot, "vulkaninfo --summary": vulkan, "xrandr --current": x, "aplay -l": sound, "systemctl --failed": failed, "findmnt -nro SOURCE /run/live/medium": "/dev/" + src, "lsblk -nro PKNAME": src[:-1], "lsblk -J": json.dumps({"blockdevices": disks}),
         "nmcli -t -f TYPE,STATE device": nmcli, "nmcli -t -f SIGNAL device wifi list": wifi, "nmcli -t -e no -f SSID": ssids, "nmcli -t -e no -f NAME": saved, "rfkill": rfkill, "ip -o addr": ip, "ss -Hltn": SS,
         "journalctl -k -b -o cat --no-pager -p warning": warnings + errors, "journalctl -k -b -o cat --no-pager -p err": errors, "journalctl -k -b -o cat --no-pager": info + warnings + errors}
    if serial: secrets = list(secrets) + [serial]
    x = FakePC(name, f, r, ln, secrets, expect); x.list_devices = list_devices
    return x


PCS = [
    make("old laptop, 8 GB", dict(sys_vendor="LENOVO", product_name="20B7S0XX00", product_version="ThinkPad T440", board_vendor="LENOVO", board_name="20B7S0XX00", bios_version="GJETA4WW (2.54 )", bios_date="03/27/2020", chassis_type="10"),
        cpuinfo("Intel(R) Core(TM) i5-4300U CPU @ 1.90GHz", 2, 4, "avx avx2 fma f16c", "2900.0000"), 7.6, [dimm("8 GB", "DDR3", "1600 MT/s", "12FA88C1"), EMPTY], GRUB, "SecureBoot disabled\n", DB11, "[none] integrity confidentiality",
        d("""\
        00:02.0 VGA compatible controller [0300]: Intel Corporation Haswell-ULT Integrated Graphics Controller [8086:0a16] (rev 0b)
        \tSubsystem: Lenovo Device [17aa:220c]
        \tKernel driver in use: i915
        \tKernel modules: i915
        00:03.0 Audio device [0403]: Intel Corporation Haswell-ULT HD Audio Controller [8086:0a0c] (rev 0b)
        \tKernel driver in use: snd_hda_intel
        00:19.0 Ethernet controller [0200]: Intel Corporation Ethernet Connection I218-LM [8086:155a] (rev 04)
        \tKernel driver in use: e1000e
        \tKernel modules: e1000e
        00:1f.2 SATA controller [0106]: Intel Corporation 8 Series SATA Controller 1 [AHCI mode] [8086:9c03] (rev 04)
        \tKernel driver in use: ahci
        03:00.0 Network controller [0280]: Intel Corporation Wireless 7260 [8086:08b2] (rev 83)
        \tKernel driver in use: iwlwifi
        """),
        [disk("sda", 256060514304, "sata", [part("sda1", "vfat", "SYSTEM", "3A21-77F0"), part("sda2", "BitLocker", "", "", None, "Basic data partition"), part("sda3", "ntfs", "Priya Photos", "5E2C9B0A2C9AE07F")], model="SAMSUNG MZ7TE256", serial="S1K4NYAF907215", wwn="0x5002538844584d30"), stick("sdb")], "sdb2",
        [("ethernet", "e1000e", "28:d2:44:1a:2b:3c"), ("wifi", "iwlwifi", "5c:51:4f:99:88:77")], nmcli="wifi:disconnected\nethernet:unavailable\nloopback:connected (externally)\n", wifi="72\n48\n30\n", ssids="Sharma Family 5G\nTP-Link_9C2E\nJioFiber-xYz12\n", ip="1: lo inet 127.0.0.1/8\n2: enp0s0 inet 192.168.29.14/24 brd 192.168.29.255\n2: enp0s0 inet6 2405:201:abcd:1234::17/64 scope global\n",
        vulkan="==========\nDevices:\n========\nGPU0:\n\tapiVersion         = 1.2.303\n\tdeviceType         = PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU\n\tdeviceName         = Intel(R) HD Graphics 4400 (HSW GT2)\n\tdriverName         = Intel open-source Mesa driver\n\tdriverInfo         = Mesa 25.0.7-2\n\tdeviceUUID         = 8680160a-0b00-0000-0002-000000000000\n",
        x=screen("eDP-1", "1600x900"), sound="card 1: PCH [HDA Intel PCH], device 0: ALC292 Analog [ALC292 Analog]\n  Subdevices: 1/1\n", rfkill="wlan unblocked unblocked\nbluetooth unblocked unblocked\n",
        warnings="iwlwifi 0000:03:00.0: firmware: failed to load iwl-debug-yoyo.bin (-2)\n",
        errors='wlp1s0: authenticate with 5c:51:4f:99:88:78 (local address=5c:51:4f:99:88:77)\nwlp1s0: SSID "Sharma Family 5G" not usable\nusb 2-1: SerialNumber: 4C530001230807114405\nata1.00: failed command: READ FPDMA QUEUED S1K4NYAF907215\nata1.00: failed command: READ FPDMA QUEUED S1K4NYAF907215\n',
        serial="PF0ZK81Q", secrets=["S1K4NYAF907215", "5002538844584d30", "Priya", "Sharma", "TP-Link_9C2E", "JioFiber", "192.168.29", "2405:201", "4C530001230807114405", "STICKSERIAL0001", "12FA88C1", "5c:51:4f:99:88:78", "8680160a-0b00"],
        files={"/sys/class/power_supply/BAT0/type": "Battery", "/sys/class/power_supply/BAT0/capacity": "81", "/sys/class/power_supply/BAT0/status": "Discharging", "/sys/class/power_supply/BAT0/energy_full": "14500000", "/sys/class/power_supply/BAT0/energy_full_design": "23200000", "/sys/class/power_supply/BAT0/serial_number": "SB10F46463-771", "/sys/class/power_supply/AC/type": "Mains", "/sys/class/power_supply/AC/online": "0"},
        links={"/sys/class/drm/card0/device/driver": "/sys/bus/pci/drivers/i915"}, list_devices="Available devices:\n  Vulkan0: Intel(R) HD Graphics 4400 (HSW GT2) (5800 MiB, 5000 MiB free)\n",
        expect=dict(secure_boot="off", menu="GRUB", lockdown="none", ram=7782, dimms=1, cards=["i915"], wifi="pass", inside=1, newer=False, portable=True, on_mains=False, health=62, untouched="pass", sound="pass", cores=2, third_party=True, vulkan=1, firmware=["iwl-debug-yoyo.bin"], usb=5000)),

    make("new laptop with an NPU, 16 GB", dict(sys_vendor="ASUSTeK COMPUTER INC.", product_name="Vivobook S 14 S5406SA_S5406SA", product_version="1.0", board_vendor="ASUSTeK COMPUTER INC.", board_name="S5406SA", bios_version="S5406SA.311", bios_date="02/10/2026", chassis_type="10"),
        cpuinfo("Intel(R) Core(TM) Ultra 7 258V", 8, 8, "avx avx2 fma f16c avx_vnni", "4800.0000"), 15.2, [dimm("8 GB", "LPDDR5", "8533 MT/s", "00000000"), dimm("8 GB", "LPDDR5", "8533 MT/s", "00000000")], GRUB + " persistence persistence-encryption=lukslabel", "SecureBoot enabled\n", DB23, "none [integrity] confidentiality",
        d("""\
        00:02.0 VGA compatible controller [0300]: Intel Corporation Lunar Lake [Intel Arc Graphics 130V / 140V] [8086:64a0] (rev 04)
        \tKernel driver in use: xe
        \tKernel modules: xe
        00:0b.0 Processing accelerators [1200]: Intel Corporation Lunar Lake NPU [8086:643e] (rev 04)
        \tKernel driver in use: intel_vpu
        \tKernel modules: intel_vpu
        00:14.3 Network controller [0280]: Intel Corporation BE201 320MHz [8086:a840] (rev 10)
        \tKernel driver in use: iwlwifi
        \tKernel modules: iwlwifi
        00:1f.3 Multimedia audio controller [0401]: Intel Corporation Lunar Lake-M HD Audio Controller [8086:a828] (rev 10)
        \tKernel driver in use: sof-audio-pci-intel-lnl
        01:00.0 Non-Volatile memory controller [0108]: Micron Technology Inc 2500 NVMe SSD (DRAM-less) [1344:5416] (rev 01)
        \tKernel driver in use: nvme
        """),
        [disk("nvme0n1", 1024209543168, "nvme", [part("nvme0n1p1", "vfat", "SYSTEM", "9C11-AA02"), part("nvme0n1p3", "BitLocker"), part("nvme0n1p4", "ntfs", "Windows RE tools", "7ACE44E2CE4498A1")], model="Micron 2500", serial="243148D0E1F2", wwn="eui.000000000000000100a075243148d0e1"), stick("sda")], "sda2",
        [("wifi", "iwlwifi", "a0:b3:39:11:22:33")], nmcli="wifi:connected\nwifi-p2p:disconnected\nloopback:connected (externally)\n", wifi="88\n88\n61\n20\n", ssids="Café Luna\nCafé Luna\nNETGEAR77\n\n", saved="Café Luna\nlo\n", ip="2: wlp0s0 inet 10.42.7.133/20 scope global\n2: wlp0s0 inet6 fe80::a2b3:39ff:fe11:2233/64 scope link\n",
        vulkan="GPU0:\n\tapiVersion         = 1.4.305\n\tdeviceType         = PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU\n\tdeviceName         = Intel(R) Arc(tm) Graphics 130V (LNL)\n\tdriverName         = Intel open-source Mesa driver\n\tdriverInfo         = Mesa 25.0.7-2\nGPU1:\n\tdeviceName         = llvmpipe (LLVM 19.1.7, 256 bits)\n\tdriverName         = llvmpipe\n",
        x="", sound="card 0: sofsoundwire [sof-soundwire], device 0: Jack Out (*) []\ncard 0: sofsoundwire [sof-soundwire], device 2: Speaker (*) []\n", rfkill="wlan blocked unblocked\n",
        warnings="iwlwifi 0000:00:14.3: Direct firmware load for iwlwifi-bz-b0-fm-c0-94.ucode failed with error -2\nsnd_soc_cs42l43: Unable to load firmware cirrus/cs42l43.bin (-2)\n", errors="ACPI BIOS Error (bug): Could not resolve symbol [\\_SB.PC00.XHCI.RHUB.HS14], AE_NOT_FOUND (20240827/dswload2-162)\niwlwifi 0000:00:14.3: Failed to connect to Café Luna at 10.42.0.1\n",
        serial="S4N0CV12M345678", secrets=["243148D0E1F2", "100a075243148d0e1", "Café Luna", "NETGEAR77", "10.42.", "fe80::a2b3"],
        files={"/sys/class/power_supply/BAT0/type": "Battery", "/sys/class/power_supply/BAT0/capacity": "100", "/sys/class/power_supply/BAT0/status": "Full", "/sys/class/power_supply/BAT0/charge_full": "4700000", "/sys/class/power_supply/BAT0/charge_full_design": "4840000", "/sys/class/power_supply/ADP0/type": "Mains", "/sys/class/power_supply/ADP0/online": "1"},
        links={"/sys/class/drm/card0/device/driver": "/sys/bus/pci/drivers/xe"}, list_devices="Available devices:\n  Vulkan0: Intel(R) Arc(tm) Graphics 130V (LNL) (11200 MiB, 10800 MiB free)\n",
        expect=dict(secure_boot="on", menu="GRUB", lockdown="integrity", ram=15564, dimms=2, cards=["xe"], wifi="pass", inside=1, newer=True, portable=True, on_mains=True, health=97, untouched="pass", sound="pass", cores=8, third_party=True, npu=True, vulkan=1, firmware=["iwlwifi-bz-b0-fm-c0-94.ucode", "cirrus/cs42l43.bin"], entry="with saved data", usb=5000)),

    make("NVIDIA desktop, 32 GB", dict(sys_vendor="Micro-Star International Co., Ltd.", product_name="MS-7C91", product_version="1.0", board_vendor="Micro-Star International Co., Ltd.", board_name="MAG B550 TOMAHAWK (MS-7C91)", bios_version="A.F0", bios_date="08/12/2023", chassis_type="3"),
        cpuinfo("AMD Ryzen 5 5600X 6-Core Processor", 6, 12, "avx avx2 fma f16c", "4650.2920"), 31.3, [dimm("16 GB", "DDR4", "3200 MT/s", "A1B2C3D4"), dimm("16 GB", "DDR4", "3200 MT/s", "A1B2C3D5")], GRUB, "SecureBoot enabled\n", DB11, "none [integrity] confidentiality",
        d("""\
        01:00.0 Non-Volatile memory controller [0108]: Samsung Electronics Co Ltd NVMe SSD Controller SM981/PM981/PM983 [144d:a808]
        \tKernel driver in use: nvme
        2a:00.0 Ethernet controller [0200]: Realtek Semiconductor Co., Ltd. RTL8125 2.5GbE Controller [10ec:8125] (rev 04)
        \tKernel driver in use: r8169
        2d:00.0 VGA compatible controller [0300]: NVIDIA Corporation GA106 [GeForce RTX 3060 Lite Hash Rate] [10de:2504] (rev a1)
        \tSubsystem: Micro-Star International Co., Ltd. [MSI] Device [1462:397d]
        \tKernel driver in use: nouveau
        \tKernel modules: nouveau
        2d:00.1 Audio device [0403]: NVIDIA Corporation GA106 High Definition Audio Controller [10de:228e] (rev a1)
        \tKernel driver in use: snd_hda_intel
        """),
        [disk("nvme0n1", 500107862016, "nvme", [part("nvme0n1p1", "vfat"), part("nvme0n1p2", "ntfs", "GAMES-DRIVE", "D09C3E559C3E3672")], serial="S4EVNX0N123456"), disk("sda", 4000787030016, "sata", [part("sda1", "ext4", "backup-anil", "1f0c2b6e-93a4-4a6e-8f7e-aa11bb22cc33")], rota=True, serial="WD-WCC7K0XXXX12"), stick("sdb")], "sdb2",
        [("ethernet", "r8169", "d8:bb:c1:0a:0b:0c")], nmcli="ethernet:connected\n", ip="2: enp0s0 inet 192.168.1.77/24\n", saved="Wired connection 1\n",
        vulkan="GPU0:\n\tapiVersion         = 1.4.305\n\tdeviceType         = PHYSICAL_DEVICE_TYPE_DISCRETE_GPU\n\tdeviceName         = NVIDIA GeForce RTX 3060 (NVK GA106)\n\tdriverName         = NVK\n\tdriverInfo         = Mesa 25.0.7-2\n\tdeviceUUID         = 10de2504-0000-0000-2d00-000000000000\n",
        x=screen("DP-2", "2560x1440", mm="597mm x 336mm"), sound="card 0: NVidia [HDA NVidia], device 3: HDMI 0 [Dell U2720Q]\n", info="nouveau 0000:2d:00.0: gsp: RM version: 535.113.01\n",
        errors="nouveau 0000:2d:00.0: gsp: rc engn:00000001 chid:24 type:69 scope:1 part:233\nnouveau 0000:2d:00.0: gsp: rc engn:00000001 chid:25 type:69 scope:1 part:233\nEXT4-fs (sda1): recovery of 1f0c2b6e-93a4-4a6e-8f7e-aa11bb22cc33 needed, last mounted on /home/anil/backup\n", serial="To be filled by O.E.M.",
        secrets=["S4EVNX0N123456", "WD-WCC7K0XXXX12", "GAMES-DRIVE", "anil", "192.168.1.77", "1f0c2b6e", "A1B2C3D4", "10de2504-0000"], links={"/sys/class/drm/card0/device/driver": "/sys/bus/pci/drivers/nouveau"},
        list_devices="Available devices:\n  Vulkan0: NVIDIA GeForce RTX 3060 (NVK GA106) (12288 MiB, 11900 MiB free)\n",
        expect=dict(secure_boot="on", menu="GRUB", lockdown="integrity", ram=32051, dimms=2, cards=["nouveau"], wifi="unknown", inside=2, newer=False, portable=False, on_mains=True, untouched="pass", sound="pass", cores=6, third_party=True, vulkan=1, nvidia=True, firmware=[], usb=5000)),

    make("AMD desktop, 16 GB, started with Limine", dict(sys_vendor="Gigabyte Technology Co., Ltd.", product_name="B650M DS3H", product_version="-CF", board_vendor="Gigabyte Technology Co., Ltd.", board_name="B650M DS3H", bios_version="F31", bios_date="11/06/2025", chassis_type="3"),
        cpuinfo("AMD Ryzen 7 9700X 8-Core Processor", 8, 16, "avx avx2 fma f16c avx512f avx512_vnni", "5581.0000"), 15.5, [dimm("16 GB", "DDR5", "5600 MT/s", "80CE0424")], LIMINE, "SecureBoot disabled\nPlatform is in Setup Mode\n", "", "[none] integrity confidentiality",
        d("""\
        03:00.0 VGA compatible controller [0300]: Advanced Micro Devices, Inc. [AMD/ATI] Navi 33 [Radeon RX 7600/7600 XT/7600M XT/7600S/7700S / PRO W7600] [1002:7480] (rev cf)
        \tKernel driver in use: amdgpu
        \tKernel modules: amdgpu
        07:00.0 Ethernet controller [0200]: Realtek Semiconductor Co., Ltd. RTL8111/8168/8211/8411 PCI Express Gigabit Ethernet Controller [10ec:8168] (rev 16)
        \tKernel driver in use: r8169
        0d:00.0 VGA compatible controller [0300]: Advanced Micro Devices, Inc. [AMD/ATI] Granite Ridge [Radeon Graphics] [1002:13c0] (rev c1)
        \tKernel driver in use: amdgpu
        0d:00.6 Audio device [0403]: Advanced Micro Devices, Inc. [AMD] Ryzen HD Audio Controller [1022:15e3]
        \tKernel driver in use: snd_hda_intel
        """),
        [disk("nvme0n1", 2000398934016, "nvme", [part("nvme0n1p1", "vfat"), part("nvme0n1p2", "crypto_LUKS", uuid="0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9")], serial="50026B7686A1B2C3"), stick("sda")], "sda2",
        [("ethernet", "r8169", "10:ff:e0:44:55:66")], nmcli="ethernet:connected\n", ip="2: enp0s0 inet 172.16.4.9/16\n", x=screen("HDMI-A-1", "3840x2160", "1024x768", "697mm x 392mm"), sound="card 1: Generic [HD-Audio Generic], device 0: ALC897 Analog [ALC897 Analog]\n",
        vulkan="GPU0:\n\tapiVersion         = 1.4.305\n\tdeviceName         = AMD Radeon RX 7600 (RADV NAVI33)\n\tdriverName         = radv\n\tdriverInfo         = Mesa 25.0.7-2\nGPU1:\n\tapiVersion         = 1.4.305\n\tdeviceName         = AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO)\n\tdriverName         = radv\n\tdriverInfo         = Mesa 25.0.7-2\n",
        failed="ddayos-example.service loaded failed failed Example\nmedia-Old\\x20Backup.mount loaded failed failed /media/Old Backup\n", stat="812 0 41222 90 3 0 24 0 0 60 90", secrets=["50026B7686A1B2C3", "0b1c2d3e-4f50", "172.16.4.9"],
        links={"/sys/class/drm/card0/device/driver": "/sys/bus/pci/drivers/amdgpu", "/sys/class/drm/card1/device/driver": "/sys/bus/pci/drivers/amdgpu"}, list_devices="Available devices:\n  Vulkan0: AMD Radeon RX 7600 (RADV NAVI33) (8176 MiB, 8000 MiB free)\n  Vulkan1: AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO) (7900 MiB, 7800 MiB free)\n",
        expect=dict(secure_boot="off", menu="Limine", lockdown="none", ram=15872, dimms=1, cards=["amdgpu", "amdgpu"], wifi="unknown", inside=1, newer=True, portable=False, on_mains=True, untouched="fail", sound="pass", cores=8, vulkan=2, screen="fail", failed=2, firmware=[], usb=5000)),

    make("laptop without Wi-Fi firmware, 8 GB", dict(sys_vendor="HP", product_name="HP 15s-fq5xxx", product_version="Type1ProductConfigId", board_vendor="HP", board_name="8A2F", bios_version="F.24", bios_date="06/02/2023", chassis_type="10"),
        cpuinfo("12th Gen Intel(R) Core(TM) i3-1215U", 6, 8, "avx avx2 fma f16c avx_vnni", "4400.0000"), 7.5, [dimm("8 GB", "DDR4", "3200 MT/s", "E3F1A2B4")], GRUB, "SecureBoot enabled\n", DB11.split("[key 2]")[0], "none [integrity] confidentiality",
        d("""\
        00:02.0 VGA compatible controller [0300]: Intel Corporation Alder Lake-UP3 GT1 [UHD Graphics] [8086:46b3] (rev 0c)
        \tKernel driver in use: i915
        00:0e.0 RAID bus controller [0104]: Intel Corporation Volume Management Device NVMe RAID Controller [8086:9a0b]
        \tKernel driver in use: vmd
        00:1f.3 Audio device [0403]: Intel Corporation Alder Lake PCH-P High Definition Audio Controller [8086:51c8] (rev 01)
        \tKernel modules: snd_hda_intel, snd_sof_pci_intel_tgl
        01:00.0 Network controller [0280]: Realtek Semiconductor Co., Ltd. RTL8852CE PCIe 802.11ax Wireless Network Controller [10ec:c852] (rev 01)
        \tSubsystem: Hewlett-Packard Company Device [103c:88e5]
        \tKernel modules: rtw89_8852ce
        """),
        [disk("nvme0n1", 512110190592, "nvme", [part("nvme0n1p3", "BitLocker")], serial="FJB4N61161050AB1C"), stick("sda")], "sda2", [], nmcli="loopback:connected (externally)\n", x=screen("eDP-1", "1920x1080"), sound="",
        warnings="rtw89_8852ce 0000:01:00.0: firmware: failed to load rtw89/rtw8852c_fw-2.bin (-2)\nrtw89_8852ce 0000:01:00.0: Direct firmware load for rtw89/rtw8852c_fw-2.bin failed with error -2\n", errors="rtw89_8852ce 0000:01:00.0: failed to request firmware\nhid-generic: hostname: PRIYA-LAPTOP user=priya\n",
        serial="5CD3141592", secrets=["FJB4N61161050AB1C", "E3F1A2B4", "PRIYA-LAPTOP", "priya"], files={"/sys/class/power_supply/BAT1/type": "Battery", "/sys/class/power_supply/BAT1/capacity": "55", "/sys/class/power_supply/BAT1/status": "Charging", "/sys/class/power_supply/ACAD/type": "Mains", "/sys/class/power_supply/ACAD/online": "1"},
        links={"/sys/class/drm/card1/device/driver": "/sys/bus/pci/drivers/i915"}, list_devices="Available devices:\n  Vulkan0: Intel(R) UHD Graphics (ADL GT2) (5700 MiB, 5100 MiB free)\n",
        expect=dict(secure_boot="on", menu="GRUB", lockdown="integrity", ram=7680, dimms=1, cards=["i915"], wifi="fail", inside=1, newer=False, portable=True, on_mains=True, untouched="pass", sound="fail", cores=6, third_party=False, vulkan=0, firmware=["rtw89/rtw8852c_fw-2.bin"], usb=5000)),

    make("PC without a graphics driver, 16 GB", dict(sys_vendor="Dell Inc.", product_name="XPS 8960", product_version="", board_vendor="Dell Inc.", board_name="0R6PCT", bios_version="2.14.0", bios_date="09/09/2025", chassis_type="3"),
        cpuinfo("Intel(R) Core(TM) i7-14700", 20, 28, "avx avx2 fma f16c avx_vnni", "5400.0000"), 15.4, [dimm("16 GB", "DDR5", "5600 MT/s", "8C1F0F55")], GRUB + " nomodeset ddayos.cpu", "SecureBoot enabled\n", DB23, "none [integrity] confidentiality",
        d("""\
        01:00.0 VGA compatible controller [0300]: NVIDIA Corporation Device [10de:2f04] (rev a1)
        \tSubsystem: Dell Device [1028:0abc]
        02:00.0 Ethernet controller [0200]: Realtek Semiconductor Co., Ltd. Killer E3000 2.5GbE Controller [10ec:3000] (rev 06)
        \tKernel driver in use: r8169
        """),
        [disk("nvme0n1", 1000204886016, "nvme", [part("nvme0n1p1", "vfat")], serial="CN0PM9A1TEST77"), stick("sda")], "sda2", [("ethernet", "r8169", "ac:1a:3d:77:88:99")], nmcli="ethernet:unavailable\n", x=screen("Virtual-1", "1024x768"), errors="simple-framebuffer: no native driver\nsd 1:0:0:0: [sdc] Serial No: ZX81TEST0042 wwn-0x5000c500a1b2c3d4\n",
        serial="8XK2PQ3", secrets=["CN0PM9A1TEST77", "8C1F0F55", "ZX81TEST0042", "5000c500a1b2c3d4"], list_devices="Available devices:\n", boot="Startup finished in 1min 2.100s (firmware) + 900ms (loader) + 3.9s (kernel) + 21.5s (userspace) = 1min 28.4s \n",
        expect=dict(secure_boot="on", menu="GRUB", lockdown="integrity", ram=15769, dimms=1, cards=[None], wifi="unknown", inside=1, newer=True, portable=False, on_mains=True, untouched="pass", sound="fail", cores=20, third_party=True, vulkan=0, nvidia=True, entry="safe graphics, processor only", driver="fail", firmware=[], firmware_s=62.1, usb=5000)),
]
