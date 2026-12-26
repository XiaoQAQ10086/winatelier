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
user32.GetWindowDC.restype = wt.HDC
user32.GetWindowDC.argtypes = [wt.HWND]
gdi32.CreateCompatibleDC.restype = wt.HDC
gdi32.CreateCompatibleDC.argtypes = [wt.HDC]
gdi32.CreateCompatibleBitmap.restype = wt.HBITMAP
gdi32.CreateCompatibleBitmap.argtypes = [wt.HDC, ctypes.c_int, ctypes.c_int]
gdi32.SelectObject.restype = wt.HGDIOBJ
gdi32.SelectObject.argtypes = [wt.HDC, wt.HGDIOBJ]
gdi32.GetDIBits.argtypes = [wt.HDC, wt.HBITMAP, wt.UINT, wt.UINT, ctypes.c_void_p, ctypes.c_void_p, wt.UINT]
user32.PrintWindow.argtypes = [wt.HWND, wt.HDC, wt.UINT]
user32.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wt.UINT]
user32.SetForegroundWindow.argtypes = [wt.HWND]
user32.ShowWindow.argtypes = [wt.HWND, ctypes.c_int]


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [
        ("biSize", wt.DWORD), ("biWidth", wt.LONG), ("biHeight", wt.LONG),
        ("biPlanes", wt.WORD), ("biBitCount", wt.WORD), ("biCompression", wt.DWORD),
        ("biSizeImage", wt.DWORD), ("biXPelsPerMeter", wt.LONG),
        ("biYPelsPerMeter", wt.LONG), ("biClrUsed", wt.DWORD), ("biClrImportant", wt.DWORD),
    ]


exe = sys.argv[1]
out = sys.argv[2]
env = os.environ.copy()
for arg in sys.argv[3:]:
    k, v = arg.split("=", 1)
    env[k] = v
p = subprocess.Popen([exe], env=env)
EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)


def find_window():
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
                best[0] = (hwnd, (r.left, r.top), w, h)
        return True

    user32.EnumWindows(EnumWindowsProc(cb), 0)
    return best[0]


deadline = time.time() + 15
found = None
while time.time() < deadline and p.poll() is None:
    found = find_window()
    if found:
        break
    time.sleep(0.2)
if not found:
    print("no visible main window (exited:", p.poll(), ")")
    p.terminate()
    sys.exit(1)
time.sleep(0.9)  # let the first frame settle
found = find_window() or found
hwnd, pos, w, h = found
if os.environ.get("WA_CAPTURE_SCREEN") == "1":
    SWP_NOSIZE = 0x0001
    SWP_NOMOVE = 0x0002
    SWP_SHOWWINDOW = 0x0040
    user32.SetWindowPos(hwnd, -1, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_SHOWWINDOW)
    time.sleep(0.8)
    from PIL import ImageGrab
    im = ImageGrab.grab(bbox=(pos[0], pos[1], pos[0] + w, pos[1] + h))
    im.save(out)
    print("screen grab", pos, (w, h))
    p.terminate()
    sys.exit(0)
hdc_win = user32.GetWindowDC(hwnd)
hdc = gdi32.CreateCompatibleDC(hdc_win)
bmp = gdi32.CreateCompatibleBitmap(hdc_win, w, h)
gdi32.SelectObject(hdc, bmp)
ok = user32.PrintWindow(hwnd, hdc, 2)
bi = BITMAPINFOHEADER()
bi.biSize = ctypes.sizeof(BITMAPINFOHEADER)
bi.biWidth = w
bi.biHeight = -h
bi.biPlanes = 1
bi.biBitCount = 32
bi.biCompression = 0
buf = ctypes.create_string_buffer(w * h * 4)
gdi32.GetDIBits(hdc, bmp, 0, h, buf, ctypes.byref(bi), 0)
im = Image.frombuffer("RGBA", (w, h), buf, "raw", "BGRA", 0, 1).convert("RGB")
im.save(out)
print("hwnd", hwnd, "pos", pos, "size", (w, h), "PrintWindow", ok)
p.terminate()
