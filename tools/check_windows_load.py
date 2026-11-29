"""Windows-only smoke load of our built DLL, without pretending to execute After Effects."""
from pathlib import Path
import ctypes, os, sys

def main():
    if os.name!='nt':raise SystemExit('Windows DLL execution requires Windows; this is not an AE check.')
    if len(sys.argv)!=2:raise SystemExit('Usage: check_windows_load.py path/to/GlitchTrace.aex')
    path=Path(sys.argv[1]).resolve(strict=True)
    kernel=ctypes.WinDLL('kernel32',use_last_error=True)
    kernel.LoadLibraryW.argtypes=[ctypes.c_wchar_p];kernel.LoadLibraryW.restype=ctypes.c_void_p
    kernel.FreeLibrary.argtypes=[ctypes.c_void_p];kernel.FreeLibrary.restype=ctypes.c_int
    handle=kernel.LoadLibraryW(str(path))
    if not handle:raise ctypes.WinError(ctypes.get_last_error())
    if not kernel.FreeLibrary(handle):raise ctypes.WinError(ctypes.get_last_error())
    print('PASS: Windows LoadLibrary/FreeLibrary only; not After Effects execution.')
if __name__=='__main__':main()
