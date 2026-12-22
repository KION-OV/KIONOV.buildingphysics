"""Check the real Windows loader and all image resources against the shipped ICO."""
import ctypes as ct
from ctypes import wintypes as w
from pathlib import Path
import struct
import sys


def check(exe):
    assets = Path(__file__).resolve().parents[1] / 'assets'
    ico = (assets / 'Icon.ico').read_bytes()
    png = (assets / 'Icon.png').read_bytes()
    assert struct.unpack_from('>II', png, 16) == (512, 512)
    assert png[25] == 6  # RGBA
    dll = ct.WinDLL('kernel32', use_last_error=True)
    dll.LoadLibraryExW.restype = w.HMODULE
    dll.FindResourceW.restype = w.HRSRC
    dll.LoadResource.restype = w.HGLOBAL
    dll.LockResource.restype = ct.c_void_p
    lib = w.HMODULE(dll.LoadLibraryExW(str(exe.resolve()), None, 2))
    if not lib.value:
        raise ct.WinError(ct.get_last_error())

    def resource(kind, index):
        slot = w.HRSRC(dll.FindResourceW(lib, index, kind))
        if not slot.value:
            raise ct.WinError(ct.get_last_error())
        handle = w.HGLOBAL(dll.LoadResource(lib, slot))
        addr = dll.LockResource(handle)
        assert addr
        return ct.string_at(addr, dll.SizeofResource(lib, slot))

    try:
        group = resource(14, 1)
        assert group[:6] == ico[:6] == struct.pack('<HHH', 0, 1, 18)
        sizes = []
        for i in range(18):
            record = group[6+14*i:20+14*i]
            entry = ico[6+16*i:22+16*i]
            assert record[:12] == entry[:12]
            size, offset = struct.unpack_from('<II', entry, 8)
            index, = struct.unpack_from('<H', record, 12)
            assert resource(3, index) == ico[offset:offset+size]
            assert entry[0] == entry[1]
            sizes.append(entry[0] or 256)
        assert sizes == [16,20,24,28,30,32,36,40,44,48,56,60,64,72,80,96,128,256]
        print('RT_GROUP_ICON and RT_ICON OK', sizes)
    finally:
        dll.FreeLibrary(lib)


if __name__ == '__main__':
    check(Path(sys.argv[1]))
