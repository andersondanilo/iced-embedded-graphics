#!/usr/bin/env python3
"""Checks the flash size of a firmware against a budget.

Reads the sizes of the `.text` and `.rodata` sections of an ELF file
(32 or 64 bits, little endian) and fails if one exceeds its budget, so that
CI catches changes that make the library much larger on the ESP32-C2.

    tools/size-budget.py <elf> --text <bytes> --rodata <bytes>

Raise a budget on purpose, in the same change that needs it.
"""
import argparse
import struct
import sys


def sections(path):
    """Returns {section name: size} for an ELF file."""
    with open(path, "rb") as file:
        data = file.read()

    if data[:4] != b"\x7fELF":
        sys.exit(f"{path} is not an ELF file")

    is64 = data[4] == 2
    if data[5] != 1:
        sys.exit(f"{path} is not little endian")

    if is64:
        shoff, = struct.unpack_from("<Q", data, 0x28)
        shentsize, shnum, shstrndx = struct.unpack_from("<HHH", data, 0x3A)
        header = "<IIQQQQIIQQ"
    else:
        shoff, = struct.unpack_from("<I", data, 0x20)
        shentsize, shnum, shstrndx = struct.unpack_from("<HHH", data, 0x2E)
        header = "<IIIIIIIIII"

    headers = [
        struct.unpack_from(header, data, shoff + i * shentsize)
        for i in range(shnum)
    ]
    names_offset = headers[shstrndx][4]

    def name(offset):
        end = data.index(b"\0", names_offset + offset)
        return data[names_offset + offset:end].decode()

    sizes = {}
    for h in headers:
        sizes[name(h[0])] = sizes.get(name(h[0]), 0) + h[5]

    return sizes


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("elf")
    parser.add_argument("--text", type=int, required=True)
    parser.add_argument("--rodata", type=int, required=True)
    args = parser.parse_args()

    sizes = sections(args.elf)
    failed = False

    for section, budget in [(".text", args.text), (".rodata", args.rodata)]:
        size = sizes.get(section, 0)
        verdict = "ok" if size <= budget else "OVER BUDGET"
        print(f"{section:8} {size:>8} bytes of {budget:>8} ({verdict})")
        failed |= size > budget

    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
