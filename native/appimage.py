"""Build a Type 2 AppImage on a Windows cross-build host or a Linux host."""
import argparse
import hashlib
import struct
import time
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BLOCK = 131072
NONE = (1 << 64) - 1


def pack(fmt, *values):
    return struct.pack("<" + fmt, *values)


def metadata(data):
    # Single uncompressed 8 KiB SquashFS metadata block.
    if not 0 < len(data) <= 8192:
        raise ValueError("Metadata block too large")
    return pack("H", len(data) | 0x8000) + data


def filesystem(files):
    """Flat SquashFS 4.0 volume, no fragments, uid/gid 0, zlib file blocks."""
    now = int(time.time())
    image = bytearray(96)
    inodes = bytearray()
    directory = bytearray(pack("III", len(files)-1, 0, 1))
    for number, name in enumerate(sorted(files), 1):
        data, mode = files[name]
        encoded = name.encode()
        directory += pack("HhHH", len(inodes), number-1, 2, len(encoded)-1) + encoded
        inodes += pack("HHHHII", 2, mode, 0, 0, now, number)
        inodes += pack("IIII", len(image), 0xffffffff, 0, len(data))
        for start in range(0, len(data), BLOCK):
            block = data[start:start+BLOCK]
            compressed = zlib.compress(block, 7)
            if len(compressed) >= len(block):
                image += block
                inodes += pack("I", len(block) | 0x1000000)
            else:
                image += compressed
                inodes += pack("I", len(compressed))
    root = len(inodes)
    total = len(files)+1
    inodes += pack("HHHHII", 1, 0o755, 0, 0, now, total)
    inodes += pack("IIHHI", 0, 2, len(directory)+3, 0, total+1)
    inode_start = len(image)
    image += metadata(inodes)
    dir_start = len(image)
    image += metadata(directory)
    ids = len(image)
    image += metadata(pack("I", 0))
    id_table = len(image)
    image += pack("Q", ids)
    image[:96] = pack("5I6H8Q", 0x73717368, total, now, BLOCK, 0, 1, 17,
                      0x211, 1, 4, 0, root, len(image), id_table, NONE,
                      inode_start, dir_start, ids, NONE)
    image.extend(bytes(-len(image) % 4096))
    return image


def build():
    cli = argparse.ArgumentParser()
    cli.add_argument("binary", type=Path)
    cli.add_argument("runtime", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    runtime = args.runtime.read_bytes()
    app = args.binary.read_bytes()
    for elf in (runtime, app):
        if elf[:6] != b"\x7fELF\x02\x01" or elf[18:20] != b"\x3e\x00":
            raise ValueError("Expected x86-64 Linux executables")
    if runtime[8:11] != b"AI\x02":
        raise ValueError("Expected a Type 2 AppImage runtime")
    icon = (ROOT/"branding/desktop.png").read_bytes()
    files = {
        "AppRun": (app, 0o755),
        ".DirIcon": (icon, 0o644),
        "snote-reader.png": (icon, 0o644),
        "snote-reader.desktop": (b"""[Desktop Entry]
Type=Application
Name=SNote Reader
Comment=Read and sync Samsung Notes exports and PDFs
Exec=AppRun %f
Icon=snote-reader
Terminal=false
Categories=Office;Viewer;
MimeType=application/pdf;
""", 0o644),
        "SDOCX-LICENSE.txt": ((ROOT.parent/"sdocx-sdocx-wasm-v1.2.0/LICENSE").read_bytes(), 0o644),
        "README.txt": ((ROOT/"native/LINUX.md").read_bytes(), 0o644),
    }
    output = args.output
    output.write_bytes(runtime + filesystem(files))
    output.chmod(0o755)
    print(hashlib.sha256(output.read_bytes()).hexdigest(), output.name)


if __name__ == "__main__":
    build()
