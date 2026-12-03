#!/usr/bin/env python3
"""Compresse le binaire de l'image dRAMe (remplace UPX, environ 4 Ko de moins).

    tools/pack.py <elf statique> <dossier pack/>
    tools/pack.py --strip <elf>       (après la compilation de pack/)

Aplatit les segments du programme en une image mémoire, la compresse en LZMA brut
précédé du filtre x86 de xz (les adresses relatives des call/jmp deviennent
absolues : plus de répétitions), avec les meilleurs réglages, puis écrit `payload.bin` et
`src/params.rs` pour le décompresseur `pack/` qui sera lié autour.
"""
import lzma
import struct
import sys


def flatten(elf):
    assert elf[:4] == b"\x7fELF" and elf[4] == 2, "ELF 64 bits attendu"
    entry, phoff = struct.unpack_from("<QQ", elf, 24)
    phentsize, phnum = struct.unpack_from("<HH", elf, 54)
    loads = []
    for i in range(phnum):
        p_type, flags, off, vaddr, _, filesz, memsz, _ = struct.unpack_from(
            "<IIQQQQQQ", elf, phoff + i * phentsize)
        if p_type == 1:
            loads.append((vaddr, off, filesz, memsz, flags))
    base = min(v for v, *_ in loads) & ~0xFFF
    end = max(v + m for v, _, _, m, _ in loads)
    image = bytearray(end - base)
    for vaddr, off, filesz, _, _ in loads:
        image[vaddr - base:vaddr - base + filesz] = elf[off:off + filesz]
    # Pages de code (exécutables) : remises en lecture + exécution après décompression.
    text_end = max(v + f for v, _, f, _, fl in loads if fl & 1)
    return base, entry, image, (text_end - base) & ~0xFFF


def compress(data, lc):
    opts = {"id": lzma.FILTER_LZMA1, "preset": 9 | lzma.PRESET_EXTREME,
            "lc": lc, "lp": 0, "pb": 0, "nice_len": 273, "dict_size": 1 << 20}
    return lzma.compress(data, format=lzma.FORMAT_RAW,
                         filters=[{"id": lzma.FILTER_X86}, opts])


def strip(path):
    """Retire les en-têtes de sections et tout ce qui suit le dernier segment :
    le noyau n'utilise que les en-têtes de programme."""
    b = bytearray(open(path, "rb").read())
    phoff, = struct.unpack_from("<Q", b, 32)
    phnum, = struct.unpack_from("<H", b, 56)
    end = max(sum(struct.unpack_from("<Q", b, phoff + i * 56 + o)[0] for o in (8, 32))
              for i in range(phnum))
    struct.pack_into("<Q", b, 40, 0)
    struct.pack_into("<HH", b, 60, 0, 0)
    open(path, "wb").write(b[:end])
    print(f"{path} : {len(b)} → {end} octets")


def main():
    if sys.argv[1] == "--strip":
        return strip(sys.argv[2])
    elf, out = open(sys.argv[1], "rb").read(), sys.argv[2]
    base, entry, image, text_len = flatten(elf)
    lc, payload = min(((lc, compress(bytes(image), lc)) for lc in range(5)),
                      key=lambda t: len(t[1]))
    open(f"{out}/payload.bin", "wb").write(payload)
    open(f"{out}/src/params.rs", "w").write(
        "// Généré par tools/pack.py.\n"
        f"pub const BASE: usize = {base:#x};\n"
        f"pub const SIZE: usize = {len(image)};\n"
        f"pub const TEXT_LEN: usize = {text_len:#x};\n"
        f"pub const ENTRY: usize = {entry:#x};\n"
        f"pub const LC: u32 = {lc};\n")
    print(f"image {len(image)} o, compressée {len(payload)} o (lc={lc}), "
          f"base {base:#x}, entrée {entry:#x}")


if __name__ == "__main__":
    main()
