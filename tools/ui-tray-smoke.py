"""Tray smoke test: close hides to tray, tray menu open restores, tray quit exits 0.

Usage: python tools/ui-tray-smoke.py [exe] [screenshot_out]
"""
import ctypes
import ctypes.wintypes as wt
import atexit
import os
import subprocess
import sys
import time

from PIL import ImageGrab

# winatelier.exe requires elevation (release manifest): relaunch this script
# as administrator when needed, then continue transparently.
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _elevate import ensure_elevated

ensure_elevated()

ctypes.windll.shcore.SetProcessDpiAwareness(2)
user32 = ctypes.windll.user32
user32.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wt.UINT]
user32.SetForegroundWindow.argtypes = [wt.HWND]
user32.ShowWindow.argtypes = [wt.HWND, ctypes.c_int]
user32.SendMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
user32.SendMessageW.restype = wt.LPARAM
user32.PostMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
EnumWindowsProc = ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)

TRAY_TITLE = "WinAtelier Tray"
MAIN_PREFIX = "WinAtelier ·"
WM_COMMAND = 0x0111
WM_CLOSE = 0x0010
MENU_OPEN = 1
MENU_QUIT = 2


def list_windows(pid):
    out = []

    def cb(hwnd, lparam):
        p = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(p))
        if p.value == pid:
            r = wt.RECT()
            user32.GetWindowRect(hwnd, ctypes.byref(r))
            buf = ctypes.create_unicode_buffer(128)
            user32.GetWindowTextW(hwnd, buf, 128)
            out.append((hwnd, buf.value, user32.IsWindowVisible(hwnd) != 0,
                        r.left, r.top, r.right - r.left, r.bottom - r.top))
        return True

    user32.EnumWindows(EnumWindowsProc(cb), 0)
    return out


def main():
    exe = sys.argv[1] if len(sys.argv) > 1 else r"D:\AI Work\WinAtelier\target\release\winatelier.exe"
    shot = sys.argv[2] if len(sys.argv) > 2 else None
    env = os.environ.copy()
    env["WINATELIER_THEME"] = "light"
    env.pop("WINATELIER_EXIT_ON_CLOSE", None)
    p = subprocess.Popen([exe], env=env)
    atexit.register(lambda: p.poll() is None and p.terminate())
    time.sleep(3.0)
    wins = list_windows(p.pid)
    main = [w for w in wins if w[1].startswith(MAIN_PREFIX) and w[2]][0]
    hwnd, left, top, w, h = main[0], main[3], main[4], main[5], main[6]
    assert any(x[1] == TRAY_TITLE for x in wins), "tray host window missing"

    # Click the custom close (x) caption button with real mouse input.
    user32.ShowWindow(hwnd, 9)
    user32.SetWindowPos(hwnd, -1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040)
    time.sleep(0.5)
    user32.SetCursorPos(left + w - 12 - 26, top + 29)
    time.sleep(0.2)
    user32.mouse_event(0x0002, 0, 0, 0, 0)
    time.sleep(0.06)
    user32.mouse_event(0x0004, 0, 0, 0, 0)
    time.sleep(0.8)
    wins = list_windows(p.pid)
    assert p.poll() is None, "process exited on close (should hide to tray)"
    assert not any(x[1].startswith(MAIN_PREFIX) and x[2] for x in wins), "main window still visible"
    tray_hwnd = [x for x in wins if x[1] == TRAY_TITLE][0][0]

    # Tray menu "open" (WM_COMMAND id=1): window must come back.
    user32.SendMessageW(tray_hwnd, WM_COMMAND, MENU_OPEN, 0)
    time.sleep(0.9)
    wins = list_windows(p.pid)
    assert any(x[1].startswith(MAIN_PREFIX) and x[2] for x in wins), "tray open did not show window"
    if shot:
        user32.SetWindowPos(hwnd, -1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040)
        time.sleep(0.5)
        ImageGrab.grab(bbox=(left, top, left + w, top + h)).save(shot)

    # WM_CLOSE (Alt+F4 / taskbar path, handled by close guard) also hides.
    user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
    time.sleep(0.7)
    wins = list_windows(p.pid)
    assert p.poll() is None, "process exited on WM_CLOSE"
    assert not any(x[1].startswith(MAIN_PREFIX) and x[2] for x in wins), "WM_CLOSE did not hide"

    # Tray menu "quit" (WM_COMMAND id=2): real exit with code 0.
    user32.SendMessageW(tray_hwnd, WM_COMMAND, MENU_QUIT, 0)
    time.sleep(1.0)
    if p.poll() is None:
        p.terminate()
        raise SystemExit("tray quit did not exit the process")
    print("tray smoke OK: hide on X, hide on WM_CLOSE, open from tray, quit -> exit", p.returncode)
    assert p.returncode == 0, f"unexpected exit code {p.returncode}"


if __name__ == "__main__":
    main()
