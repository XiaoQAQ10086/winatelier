"""Scroll smoothness probe: sends real wheel messages to the process list and
reports CPU time spent per frame, then captures the scrolled window."""
import ctypes
import ctypes.wintypes as wt
import os
import subprocess
import sys
import time
from PIL import Image

# winatelier.exe requires elevation (release manifest): relaunch this script
# as administrator when needed, then continue transparently.
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _elevate import ensure_elevated

ensure_elevated()

ctypes.windll.shcore.SetProcessDpiAwareness(2)
user32 = ctypes.windll.user32
gdi32 = ctypes.windll.gdi32
kernel32 = ctypes.windll.kernel32
user32.GetWindowDC.restype = wt.HDC
user32.GetWindowDC.argtypes = [wt.HWND]
user32.PrintWindow.argtypes = [wt.HWND, wt.HDC, wt.UINT]
user32.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wt.UINT]
user32.SetForegroundWindow.argtypes = [wt.HWND]
user32.ShowWindow.argtypes = [wt.HWND, ctypes.c_int]
user32.PostMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
kernel32.OpenProcess.restype = wt.HANDLE
kernel32.OpenProcess.argtypes = [wt.DWORD, wt.BOOL, wt.DWORD]
kernel32.GetProcessTimes.argtypes = [wt.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
gdi32.CreateCompatibleDC.restype = wt.HDC
gdi32.CreateCompatibleDC.argtypes = [wt.HDC]
gdi32.CreateCompatibleBitmap.restype = wt.HBITMAP
gdi32.CreateCompatibleBitmap.argtypes = [wt.HDC, ctypes.c_int, ctypes.c_int]
gdi32.SelectObject.restype = wt.HGDIOBJ
gdi32.SelectObject.argtypes = [wt.HDC, wt.HGDIOBJ]
gdi32.GetDIBits.argtypes = [wt.HDC, wt.HBITMAP, wt.UINT, wt.UINT, ctypes.c_void_p, ctypes.c_void_p, wt.UINT]


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [
        ("biSize", wt.DWORD), ("biWidth", wt.LONG), ("biHeight", wt.LONG),
        ("biPlanes", wt.WORD), ("biBitCount", wt.WORD), ("biCompression", wt.DWORD),
        ("biSizeImage", wt.DWORD), ("biXPelsPerMeter", wt.LONG),
        ("biYPelsPerMeter", wt.LONG), ("biClrUsed", wt.DWORD), ("biClrImportant", wt.DWORD),
    ]


def cpu_time(handle):
    t = [wt.FILETIME() for _ in range(4)]
    kernel32.GetProcessTimes(handle, ctypes.byref(t[0]), ctypes.byref(t[1]), ctypes.byref(t[2]), ctypes.byref(t[3]))
    # kernel + user time (previously only kernel time was counted, which made
    # the probe report near-zero numbers for a CPU-bound UI thread).
    k = (t[2].dwHighDateTime << 32) | t[2].dwLowDateTime
    u = (t[3].dwHighDateTime << 32) | t[3].dwLowDateTime
    return (k + u) / 1e7


def capture(hwnd, w, h):
    hdc_win = user32.GetWindowDC(hwnd)
    hdc = gdi32.CreateCompatibleDC(hdc_win)
    bmp = gdi32.CreateCompatibleBitmap(hdc_win, w, h)
    gdi32.SelectObject(hdc, bmp)
    user32.PrintWindow(hwnd, hdc, 2)
    bi = BITMAPINFOHEADER()
    bi.biSize = ctypes.sizeof(BITMAPINFOHEADER)
    bi.biWidth = w
    bi.biHeight = -h
    bi.biPlanes = 1
    bi.biBitCount = 32
    bi.biCompression = 0
    buf = ctypes.create_string_buffer(w * h * 4)
    gdi32.GetDIBits(hdc, bmp, 0, h, buf, ctypes.byref(bi), 0)
    return Image.frombuffer("RGBA", (w, h), buf, "raw", "BGRA", 0, 1).convert("RGB")


exe = sys.argv[1]
out = sys.argv[2]
n = int(sys.argv[3]) if len(sys.argv) > 3 else 30
env = os.environ.copy()
env["WINATELIER_THEME"] = "light"
p = subprocess.Popen([exe], env=env)
time.sleep(4.0)
EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)
best = [None]


def cb(hwnd, lparam):
    pid = wt.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    if pid.value == p.pid and user32.IsWindowVisible(hwnd):
        r = wt.RECT()
        user32.GetWindowRect(hwnd, ctypes.byref(r))
        w = r.right - r.left
        h = r.bottom - r.top
        if w > 200 and (best[0] is None or w * h > best[0][2] * best[0][3]):
            best[0] = (hwnd, r.left, r.top, w, h)
    return True


user32.EnumWindows(EnumWindowsProc(cb), 0)
hwnd, left, top, w, h = best[0]
user32.ShowWindow(hwnd, 9)
user32.SetWindowPos(hwnd, -1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040)
user32.SetForegroundWindow(hwnd)
time.sleep(1.0)
# park cursor over the list
cx, cy = left + 500, top + 500
user32.SetCursorPos(cx, cy)
time.sleep(0.6)
handle = kernel32.OpenProcess(0x1000, False, p.pid)
c0 = cpu_time(handle)
t0 = time.perf_counter()
for i in range(n):
    delta = -120 * 3
    wparam = ((delta & 0xFFFF) << 16)
    lparam = ((cy & 0xFFFF) << 16) | (cx & 0xFFFF)
    user32.PostMessageW(hwnd, 0x020A, wparam, lparam)
    time.sleep(0.016)
time.sleep(0.5)
t1 = time.perf_counter()
c1 = cpu_time(handle)
elapsed = t1 - t0
print(f"wheel msgs={n} elapsed={elapsed:.2f}s cpu={c1 - c0:.3f}s -> {(c1 - c0) / n * 1000:.2f} ms CPU per wheel tick")
capture(hwnd, w, h).save(out)
p.terminate()
