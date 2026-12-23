#!/usr/bin/env python3
"""Turn a raw disk image into a dynamic VHDX file for Hyper-V. Empty blocks take no space. No administrator, no Docker.
usage: python tools/make_vhdx.py work/image/ddayos.img ddayos.vhdx      Refuses to overwrite a file."""
import os, struct, sys, uuid
MB = 1 << 20; BLOCK = 8 * MB
TABLE = []
for n in range(256):
    for _ in range(8): n = (n >> 1) ^ (0x82F63B78 if n & 1 else 0)
    TABLE.append(n)
def crc32c(b):
    c = 0xFFFFFFFF
    for x in b: c = (c >> 8) ^ TABLE[(c ^ x) & 255]
    return c ^ 0xFFFFFFFF
def sealed(b): return b[:4] + struct.pack("<I", crc32c(b)) + b[8:]   # the checksum field counts as zero
guid = lambda s: uuid.UUID(s).bytes_le

def make(src, dst):
    size = os.path.getsize(src)
    if size % 512 or not size: raise SystemExit("The image size is not a multiple of 512 bytes.")
    blocks = -(-size // BLOCK); ratio = (1 << 23) * 512 // BLOCK          # after this many blocks the table has one unused entry
    entries = blocks + (blocks - 1) // ratio; bat_len = -(-entries * 8 // MB) * MB; at = 3 * MB + bat_len; bat = [0] * entries; zero = bytes(BLOCK)
    with open(src, "rb") as f, open(dst, "xb") as o:
        o.write(b"vhdxfile" + "DDayOS".encode("utf-16le"))
        for i in range(blocks):
            b = f.read(BLOCK)
            if b == zero[:len(b)]: continue
            o.seek(at); o.write(b.ljust(BLOCK, b"\0")); bat[i + i // ratio] = at | 6; at += BLOCK
            if i % 128 == 0: print(f"\r  {i * 100 // blocks}%", end="", flush=True)
        o.seek(at); o.truncate()
        o.seek(3 * MB); o.write(struct.pack(f"<{entries}Q", *bat))
        items = [("CAA16737-FA36-4D43-B3B6-33F0AA44E76B", struct.pack("<II", BLOCK, 0), 4), ("2FA54224-CD1B-4876-B211-5DBED83BF4B8", struct.pack("<Q", size), 6),
                 ("BECA12AB-B2E6-4523-93EF-C309E000C746", uuid.uuid4().bytes_le, 6), ("8141BF1D-A96F-4709-BA47-F233A8FAAB5F", struct.pack("<I", 512), 6), ("CDA348C7-445D-4471-9CC9-E9885251C556", struct.pack("<I", 4096), 6)]
        table = struct.pack("<8sHH20x", b"metadata", 0, len(items)); values = b""
        for g, v, flags in items: table += guid(g) + struct.pack("<IIII", 65536 + len(values), len(v), flags, 0); values += v
        o.seek(2 * MB); o.write(table.ljust(65536, b"\0") + values)
        region = sealed((struct.pack("<4sIII", b"regi", 0, 2, 0) + guid("2DC27766-F623-4200-9D64-115E9BFD4A08") + struct.pack("<QII", 3 * MB, bat_len, 1)
                         + guid("8B7CA206-4790-4B9A-B8FE-575F050F886E") + struct.pack("<QII", 2 * MB, MB, 1)).ljust(65536, b"\0"))
        for p in (192, 256): o.seek(p * 1024); o.write(region)
        ids = uuid.uuid4().bytes_le + uuid.uuid4().bytes_le + bytes(16)
        for n, p in ((1, 64), (2, 128)): o.seek(p * 1024); o.write(sealed((struct.pack("<4sIQ", b"head", 0, n) + ids + struct.pack("<HHIQ", 0, 1, MB, MB)).ljust(4096, b"\0")))
        o.flush(); os.fsync(o.fileno())
    print(f"\r  100%. {os.path.getsize(dst) / 2**30:.1f} GiB in {dst}")
if __name__ == "__main__":
    if len(sys.argv) != 3: raise SystemExit(__doc__)
    make(*sys.argv[1:])
