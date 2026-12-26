"""Re-exec the calling script with an elevated token.

winatelier.exe carries a `requireAdministrator` manifest (release builds), so
any automation that launches it must run elevated.  Import this helper and
call `ensure_elevated()` right after argument parsing:

    from _elevate import ensure_elevated
    ensure_elevated()

When the current process is already elevated the call is a no-op.  Otherwise
it relaunches `python <script> <same args>` through UAC (ShellExecuteExW
"runas"), waits for it, mirrors its stdout/stderr and exits with its code.
"""
import ctypes
import ctypes.wintypes as wt
import os
import sys
import tempfile

_SEE_MASK_NOCLOSEPROCESS = 0x00000040
_INFINITE = 0xFFFFFFFF


class _SHELLEXECUTEINFOW(ctypes.Structure):
    _fields_ = [
        ("cbSize", wt.DWORD),
        ("fMask", ctypes.c_ulong),
        ("hwnd", wt.HWND),
        ("lpVerb", wt.LPCWSTR),
        ("lpFile", wt.LPCWSTR),
        ("lpParameters", wt.LPCWSTR),
        ("lpDirectory", wt.LPCWSTR),
        ("nShow", ctypes.c_int),
        ("hInstApp", wt.HINSTANCE),
        ("lpIDList", ctypes.c_void_p),
        ("lpClass", wt.LPCWSTR),
        ("hkeyClass", wt.HKEY),
        ("dwHotKey", wt.DWORD),
        ("hIconOrMonitor", wt.HANDLE),
        ("hProcess", wt.HANDLE),
    ]


def ensure_elevated():
    """Return immediately when admin; otherwise run this script elevated and exit."""
    if ctypes.windll.shell32.IsUserAnAdmin():
        return
    if os.environ.get("_WA_ELEVATED_CHILD") == "1":
        return
    script = os.path.abspath(sys.argv[0])
    out = os.path.join(tempfile.gettempdir(), f"wa-elev-{os.getpid()}.log")
    bat = os.path.join(tempfile.gettempdir(), f"wa-elev-{os.getpid()}.cmd")
    quote = lambda a: '"' + a.replace('"', '\\"') + '"'  # noqa: E731
    cmd = " ".join(quote(p) for p in [sys.executable, script, *sys.argv[1:]])
    with open(bat, "w", encoding="mbcs") as f:
        f.write("@echo off\r\nchcp 65001 >nul\r\n")
        f.write("set PYTHONIOENCODING=utf-8\r\n")
        f.write(f'cd /d "{os.getcwd()}"\r\n')
        f.write(f'set _WA_ELEVATED_CHILD=1\r\n{cmd} > "{out}" 2>&1\r\n')

    shell32 = ctypes.windll.shell32
    kernel32 = ctypes.windll.kernel32
    shell32.ShellExecuteExW.argtypes = [ctypes.POINTER(_SHELLEXECUTEINFOW)]
    shell32.ShellExecuteExW.restype = wt.BOOL
    kernel32.WaitForSingleObject.argtypes = [wt.HANDLE, wt.DWORD]
    kernel32.GetExitCodeProcess.argtypes = [wt.HANDLE, ctypes.POINTER(wt.DWORD)]
    kernel32.CloseHandle.argtypes = [wt.HANDLE]

    info = _SHELLEXECUTEINFOW()
    info.cbSize = ctypes.sizeof(_SHELLEXECUTEINFOW)
    info.fMask = _SEE_MASK_NOCLOSEPROCESS
    info.lpVerb = "runas"
    info.lpFile = "cmd.exe"
    info.lpParameters = f'/c "{bat}"'
    info.lpDirectory = os.getcwd()
    info.nShow = 0
    if not shell32.ShellExecuteExW(ctypes.byref(info)):
        sys.exit(f"elevation failed (error {ctypes.get_last_error()})")
    kernel32.WaitForSingleObject(info.hProcess, _INFINITE)
    code = wt.DWORD()
    kernel32.GetExitCodeProcess(info.hProcess, ctypes.byref(code))
    kernel32.CloseHandle(info.hProcess)
    try:
        with open(out, "r", encoding="utf-8", errors="replace") as f:
            sys.stdout.write(f.read())
        os.remove(out)
    except OSError:
        pass
    try:
        os.remove(bat)
    except OSError:
        pass
    sys.exit(code.value)
