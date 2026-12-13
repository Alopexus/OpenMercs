"""Read a file out of the reference guest's disk image, without mounting it.

Mounting the VHD needs elevation and gives the host a writable handle on the
same disk the emulator uses. This opens the image read-only and walks the
structures itself, so it cannot modify the guest and needs no privileges.

Supports dynamic and fixed VHDs, an MBR partition table, and FAT16 or FAT32.
That covers the Windows 98 reference machine; nothing here is general.

**The emulator must be closed.** A running 86Box caches guest writes, so a file
written moments earlier may not be on the disk yet. This script cannot detect
that and will happily return a stale file.

Usage:
  python read_guest_file.py <disk.vhd> --list [\\PATH]
  python read_guest_file.py <disk.vhd> <\\PATH\\TO\\FILE> <output>
"""
import os
import struct
import sys

SECTOR = 512


class Vhd:
    """Read-only sector access to a fixed or dynamic VHD."""

    def __init__(self, path):
        self.fh = open(path, "rb")
        self.size = os.path.getsize(path)
        self.fh.seek(-SECTOR, os.SEEK_END)
        footer = self.fh.read(SECTOR)
        if footer[:8] != b"conectix":
            raise ValueError("not a VHD: footer cookie missing")
        self.disk_type = struct.unpack_from(">I", footer, 60)[0]
        self.logical = struct.unpack_from(">Q", footer, 48)[0]
        self.bat = None
        if self.disk_type == 3:
            head_off = struct.unpack_from(">Q", footer, 16)[0]
            self.fh.seek(head_off)
            head = self.fh.read(1024)
            if head[:8] != b"cxsparse":
                raise ValueError("dynamic VHD without a sparse header")
            bat_off = struct.unpack_from(">Q", head, 16)[0]
            entries = struct.unpack_from(">I", head, 28)[0]
            self.block_size = struct.unpack_from(">I", head, 32)[0]
            self.sectors_per_block = self.block_size // SECTOR
            self.bitmap_sectors = max(
                1, ((self.sectors_per_block // 8) + SECTOR - 1) // SECTOR)
            self.fh.seek(bat_off)
            raw = self.fh.read(entries * 4)
            self.bat = struct.unpack(f">{entries}I", raw)
        elif self.disk_type != 2:
            raise ValueError(f"unsupported VHD disk type {self.disk_type}")

    def read_sector(self, lba):
        if self.bat is None:
            self.fh.seek(lba * SECTOR)
            return self.fh.read(SECTOR)
        block, within = divmod(lba, self.sectors_per_block)
        if block >= len(self.bat) or self.bat[block] == 0xFFFFFFFF:
            return b"\0" * SECTOR          # unallocated block reads as zero
        start = (self.bat[block] + self.bitmap_sectors + within) * SECTOR
        self.fh.seek(start)
        data = self.fh.read(SECTOR)
        return data if len(data) == SECTOR else data.ljust(SECTOR, b"\0")

    def read(self, lba, count):
        return b"".join(self.read_sector(lba + i) for i in range(count))


class Fat:
    """FAT16 or FAT32 within one MBR partition."""

    def __init__(self, vhd):
        self.vhd = vhd
        mbr = vhd.read_sector(0)
        if mbr[510:512] != b"\x55\xaa":
            raise ValueError("no MBR signature")
        self.start = None
        for i in range(4):
            e = 446 + i * 16
            kind = mbr[e + 4]
            lba = struct.unpack_from("<I", mbr, e + 8)[0]
            if kind and lba:
                self.start = lba
                self.kind = kind
                break
        if self.start is None:
            raise ValueError("no partition found")

        bpb = vhd.read_sector(self.start)
        self.bytes_per_sector = struct.unpack_from("<H", bpb, 0x0B)[0]
        self.sectors_per_cluster = bpb[0x0D]
        reserved = struct.unpack_from("<H", bpb, 0x0E)[0]
        self.num_fats = bpb[0x10]
        root_entries = struct.unpack_from("<H", bpb, 0x11)[0]
        fat16_size = struct.unpack_from("<H", bpb, 0x16)[0]
        fat32_size = struct.unpack_from("<I", bpb, 0x24)[0]
        self.fat_size = fat16_size or fat32_size
        self.is32 = fat16_size == 0
        self.fat_start = self.start + reserved
        root_sectors = ((root_entries * 32) + self.bytes_per_sector - 1) \
            // self.bytes_per_sector
        self.root_start = self.fat_start + self.num_fats * self.fat_size
        self.data_start = self.root_start + root_sectors
        self.root_cluster = struct.unpack_from("<I", bpb, 0x2C)[0] \
            if self.is32 else None
        self.root_sectors = root_sectors

    def cluster_lba(self, cluster):
        return self.data_start + (cluster - 2) * self.sectors_per_cluster

    def next_cluster(self, cluster):
        if self.is32:
            off = cluster * 4
            sec = self.fat_start + off // self.bytes_per_sector
            val = struct.unpack_from(
                "<I", self.vhd.read_sector(sec),
                off % self.bytes_per_sector)[0] & 0x0FFFFFFF
            return None if val >= 0x0FFFFFF8 or val < 2 else val
        off = cluster * 2
        sec = self.fat_start + off // self.bytes_per_sector
        val = struct.unpack_from("<H", self.vhd.read_sector(sec),
                                 off % self.bytes_per_sector)[0]
        return None if val >= 0xFFF8 or val < 2 else val

    def chain(self, cluster):
        seen = set()
        while cluster is not None:
            if cluster in seen:
                raise ValueError("cluster chain loops")
            seen.add(cluster)
            yield cluster
            cluster = self.next_cluster(cluster)

    def read_dir(self, cluster):
        """Yield (name, attr, first_cluster, size) for one directory."""
        if cluster is None:                      # FAT16 fixed root
            data = self.vhd.read(self.root_start, self.root_sectors)
        else:
            data = b"".join(
                self.vhd.read(self.cluster_lba(c), self.sectors_per_cluster)
                for c in self.chain(cluster))
        for o in range(0, len(data), 32):
            e = data[o:o + 32]
            if len(e) < 32 or e[0] == 0x00:
                return
            if e[0] == 0xE5 or e[11] == 0x0F:    # deleted, or long-name part
                continue
            stem = e[0:8].decode("ascii", "replace").rstrip()
            ext = e[8:11].decode("ascii", "replace").rstrip()
            name = f"{stem}.{ext}" if ext else stem
            first = (struct.unpack_from("<H", e, 0x14)[0] << 16) \
                | struct.unpack_from("<H", e, 0x1A)[0]
            yield name, e[11], first, struct.unpack_from("<I", e, 0x1C)[0]

    def resolve(self, path):
        parts = [p for p in path.replace("/", "\\").split("\\") if p]
        cluster = self.root_cluster if self.is32 else None
        entry = None
        for i, part in enumerate(parts):
            found = None
            for name, attr, first, size in self.read_dir(cluster):
                if name.upper() == part.upper():
                    found = (name, attr, first, size)
                    break
            if found is None:
                raise FileNotFoundError("\\".join(parts[:i + 1]))
            entry = found
            if i < len(parts) - 1:
                cluster = found[2]
        return cluster, entry

    def read_file(self, path):
        _cluster, entry = self.resolve(path)
        _name, attr, first, size = entry
        if attr & 0x10:
            raise IsADirectoryError(path)
        out = bytearray()
        for c in self.chain(first):
            out += self.vhd.read(self.cluster_lba(c), self.sectors_per_cluster)
            if len(out) >= size:
                break
        return bytes(out[:size])


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if not args:
        print(__doc__)
        return 2
    vhd = Vhd(args[0])
    fat = Fat(vhd)
    print(f"VHD type {vhd.disk_type}, logical {vhd.logical:,} bytes")
    print(f"partition type 0x{fat.kind:02X} at LBA {fat.start}, "
          f"FAT{'32' if fat.is32 else '16'}, "
          f"{fat.sectors_per_cluster} sectors/cluster")

    if "--list" in sys.argv:
        where = args[1] if len(args) > 1 else "\\"
        cluster = fat.root_cluster if fat.is32 else None
        if where.strip("\\/"):
            _c, entry = fat.resolve(where)
            cluster = entry[2]
        print(f"\n{where}")
        for name, attr, _first, size in fat.read_dir(cluster):
            tag = "<DIR>" if attr & 0x10 else f"{size:>10}"
            print(f"  {tag}  {name}")
        return 0

    if len(args) < 3:
        print(__doc__)
        return 2
    data = fat.read_file(args[1])
    with open(args[2], "wb") as fh:
        fh.write(data)
    print(f"\nread {args[1]} -> {args[2]} ({len(data):,} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
