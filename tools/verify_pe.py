"""Check the actual Windows DLL exports, architecture and PiPL without loading it."""
import struct
import sys
from pathlib import Path

def verify(path, expected_version=None):
    if not __debug__:
        raise SystemExit("PE checks require Python without -O.")
    b = Path(path).read_bytes()
    def u16(p): return struct.unpack_from('<H', b, p)[0]
    def u32(p): return struct.unpack_from('<I', b, p)[0]
    assert b[:2] == b'MZ', 'Missing MZ header'
    pe = u32(0x3c)
    assert b[pe:pe+4] == b'PE\0\0', 'Missing PE signature'
    assert u16(pe+4) == 0x8664, 'Not x64'
    assert u16(pe+22) & 0x2000, 'Not a DLL'
    opt = pe+24
    assert u16(opt) == 0x20b, 'Not PE32+'
    sections = []
    for i in range(u16(pe+6)):
        p = opt+u16(pe+20)+i*40
        size, va, raw_size, raw = struct.unpack_from('<IIII', b, p+8)
        sections.append((va, max(size, raw_size), raw))
    def off(rva):
        for va, size, raw in sections:
            if va <= rva < va+size: return raw+rva-va
        raise AssertionError(f'RVA outside sections: {rva:x}')
    export = off(u32(opt+112))
    count = u32(export+24)
    names = off(u32(export+32))
    exported = []
    for i in range(count):
        start = off(u32(names+4*i))
        exported.append(b[start:b.index(b'\0', start)].decode('ascii'))
    assert 'EffectMain' in exported, exported
    assert 'PluginDataEntryFunction2' in exported, exported
    base = off(u32(opt+112+16))
    payloads = []
    seen = set()
    def walk(rel, path):
        if rel in seen or len(path) > 2:
            raise ValueError("Invalid PE resource tree")
        seen.add(rel)
        p = base+rel
        count = u16(p+12)+u16(p+14)
        for i in range(count):
            name, child = struct.unpack_from('<II', b, p+16+i*8)
            if name & 0x80000000:
                q = base+(name & 0x7fffffff)
                name = b[q+2:q+2+2*u16(q)].decode('utf-16le')
            if child & 0x80000000: walk(child & 0x7fffffff, path+[name])
            else:
                rva, size = struct.unpack_from('<II', b, base+child)
                payloads.append((path+[name], b[off(rva):off(rva)+size]))
    walk(0, [])
    pipl = [
        data
        for path, data in payloads
        if len(path) >= 2
        and isinstance(path[0], str)
        and path[0].upper() == 'PIPL'
        and path[1] == 16000
    ]
    assert pipl, 'Missing PiPL -> 16000 resource hierarchy'
    assert any(b'Nasaat GlitchTrace' in p for p in pipl), 'Wrong match name'
    assert any(b'GlitchTrace' in p for p in pipl), 'Wrong effect name'
    if expected_version:
        parts = [int(v) for v in expected_version.split('.')]
        assert len(parts) == 3
        native = parts + [0]
        version_data = [data for path, data in payloads if path[0] == 16]
        assert version_data, 'Missing Windows VERSIONINFO'
        found = False
        for data in version_data:
            pos = data.find(struct.pack('<I', 0xfeef04bd))
            if pos >= 0:
                ms, ls = struct.unpack_from('<II', data, pos + 8)
                found |= [ms >> 16, ms & 65535, ls >> 16, ls & 65535] == native
        assert found, 'Windows file version does not match Cargo'
        major, minor, patch = parts
        pf_version = ((major >> 3) & 15) << 26 | (major & 7) << 19 | minor << 15 | patch << 11 | 3 << 9
        matching = False
        for data in pipl:
            pos = data.find(b'MIB8REVe')
            if pos >= 0:
                matching |= struct.unpack_from('<I', data, pos + 16)[0] == pf_version
        assert matching, 'PiPL version does not match the numeric release mapping'
    if expected_version and tuple(parts) >= (4,2,0):
        def flag(key):
            values=[]
            for data in pipl:
                pos=data.find(b'MIB8'+key[::-1])
                if pos>=0: values.append(struct.unpack_from('<I',data,pos+16)[0])
            assert len(values)==1, 'Missing/ambiguous native flag property'
            return values[0]
        flags=flag(b'eGLO');flags2=flag(b'eGL2')
        assert flags & ((1<<1)|(1<<26)) == (1<<1)|(1<<26), 'Missing wide-time/UI flags'
        assert flags & (1<<25), 'Missing deep color support'
        assert not flags & (1<<10), 'Whole-image detection cannot be pixel independent'
        assert flags2 & ((1<<10)|(1<<12)) == (1<<10)|(1<<12), 'Missing SmartFX/float support'
        assert flags2 & (1<<17), 'Missing automatic temporal dependency tracking'
        if tuple(parts)>=(4,3,0):
            assert flags & (1<<2) and flags2 & 1, "Missing time-template dynamic flag capability"
        assert not flags2 & ((1<<25)|(1<<27)), 'Unexpected GPU/MFR flags'
    print(f'PASS: x64 DLL, EffectMain, registration entrypoint, GlitchTrace PiPL ({len(b):,} bytes); version {expected_version or "not requested"}')

if __name__ == '__main__':
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('path'); parser.add_argument('--version')
    args = parser.parse_args()
    verify(args.path, args.version)
