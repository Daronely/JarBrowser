import json
import struct
import sys
from pathlib import Path


def imports(path):
    data = Path(path).read_bytes()
    if data[:2] != b"MZ":
        raise ValueError("Missing DOS executable header")
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\0\0":
        raise ValueError("Missing PE signature")
    machine, sections = struct.unpack_from("<HH", data, pe + 4)
    optional_size = struct.unpack_from("<H", data, pe + 20)[0]
    optional = pe + 24
    if machine != 0x8664 or struct.unpack_from("<H", data, optional)[0] != 0x20B:
        raise ValueError("Expected Windows x64 PE32+ executable")
    if struct.unpack_from("<H", data, optional + 68)[0] != 2:
        raise ValueError("Expected Windows GUI subsystem")
    section_table = optional + optional_size
    ranges = []
    for index in range(sections):
        off = section_table + 40 * index
        size, rva, raw_size, raw_offset = struct.unpack_from("<IIII", data, off + 8)
        ranges.append((rva, max(size, raw_size), raw_offset))

    def offset(rva):
        for start, size, raw in ranges:
            if start <= rva < start + size:
                return raw + rva - start
        raise ValueError(f"Unmapped RVA: {rva:x}")

    def directory(index, entry_size, name_field):
        rva, size = struct.unpack_from("<II", data, optional + 112 + 8 * index)
        if not rva:
            return []
        result = []
        pos = offset(rva)
        for delta in range(0, size, entry_size):
            entry = data[pos + delta:pos + delta + entry_size]
            if not any(entry):
                break
            name_rva = struct.unpack_from("<I", entry, name_field)[0]
            name_pos = offset(name_rva)
            result.append(data[name_pos:data.index(b"\0", name_pos)].decode("ascii"))
        return result

    return sorted(set(directory(1, 20, 12) + directory(13, 32, 4)))


if __name__ == "__main__":
    libraries = imports(sys.argv[1])
    prohibited = [name for name in libraries if name.lower().startswith(("webview2loader", "vcruntime", "msvcp", "libgcc", "libwinpthread"))]
    print(json.dumps({"architecture": "x64", "subsystem": "Windows GUI", "imports": libraries}, indent=2))
    if prohibited:
        raise SystemExit("Single-file check failed: " + ", ".join(prohibited))
    print("PASS: no external WebView2 loader, VC runtime, or MinGW companion DLL imports")
