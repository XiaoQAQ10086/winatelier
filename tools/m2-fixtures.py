#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""WinAtelier M2 test fixtures (isolated, idempotent, no admin required).

Creates a self-contained fake application under:

    HKCU\\Software\\WinAtelierTest\\<case>\\...      (registry objects)
    %TEMP%\\WinAtelierTest\\<case>\\...              (files, shortcuts, scripts)

and can remove every object it created again. Nothing outside the test root is
touched; the only exception is a single value in HKCU\\...\\CurrentVersion\\Run
named ``WinAtelierTest_<case>`` whose data points into the fixture directory
(cleanup removes it only when the data still points there).

Usage:
    python tools/m2-fixtures.py create  [--case NAME] [--root DIR] [--no-run]
    python tools/m2-fixtures.py cleanup [--case NAME] [--root DIR]
    python tools/m2-fixtures.py status  [--case NAME] [--root DIR]
    python tools/m2-fixtures.py list

The command prints one JSON object describing what exists / was created.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import winreg

REG_PARENT = r"Software\WinAtelierTest"
RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
DEFAULT_CASE = "default"

FAKE_APP_NAME = "WinAtelier 夹具程序"
FAKE_APP_VERSION = "1.2.3"
FAKE_APP_PUBLISHER = "WinAtelier Test Publisher"
FAKE_MSI_CODE = "{11111111-2222-3333-4444-555555555555}"
FAKE_MSI_NAME = "WinAtelier 夹具 MSI 程序"


def case_names(case: str) -> dict:
    assert case and all(c.isalnum() or c in "-_" for c in case), "case name: letters/digits/-/_ only"
    return {
        "case": case,
        "reg_path": REG_PARENT + "\\" + case,
        "run_value": "WinAtelierTest_" + case,
        "run_data": None,  # filled by create()
    }


def default_root(case: str) -> str:
    return os.path.join(os.environ.get("TEMP") or os.environ.get("TMP") or ".", "WinAtelierTest", case)


# ---------------------------------------------------------------------------
# registry helpers
# ---------------------------------------------------------------------------

def reg_create(hive, path: str):
    return winreg.CreateKeyEx(hive, path, 0, winreg.KEY_ALL_ACCESS | winreg.KEY_WOW64_64KEY)


def reg_set(hive, path: str, values: dict, view: int = winreg.KEY_WOW64_64KEY):
    key = winreg.CreateKeyEx(hive, path, 0, winreg.KEY_ALL_ACCESS | view)
    with key:
        for name, value in values.items():
            if isinstance(value, tuple):
                data, kind = value
            else:
                kind = winreg.REG_SZ if isinstance(value, str) else (
                    winreg.REG_DWORD if isinstance(value, int) else winreg.REG_BINARY)
                data = value
            winreg.SetValueEx(key, name, 0, kind, data)


def reg_read(hive, path: str, name: str):
    try:
        with winreg.OpenKeyEx(hive, path, 0, winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as key:
            data, _ = winreg.QueryValueEx(key, name)
            return data
    except OSError:
        return None


def reg_delete_tree(hive, path: str) -> bool:
    """Delete a registry key and its subtree; returns True when something was removed."""
    try:
        winreg.OpenKeyEx(hive, path, 0, winreg.KEY_READ | winreg.KEY_WOW64_64KEY).Close()
    except OSError:
        return False

    def _delete(p: str):
        try:
            with winreg.OpenKeyEx(hive, p, 0, winreg.KEY_ALL_ACCESS | winreg.KEY_WOW64_64KEY) as key:
                subs = []
                i = 0
                while True:
                    try:
                        subs.append(winreg.EnumKey(key, i))
                        i += 1
                    except OSError:
                        break
        except OSError:
            return
        for s in subs:
            _delete(p + "\\" + s)
        try:
            winreg.DeleteKeyEx(hive, p, winreg.KEY_WOW64_64KEY, 0)
        except OSError:
            pass

    _delete(path)
    return True


def reg_delete_value(hive, path: str, name: str) -> bool:
    try:
        with winreg.OpenKeyEx(hive, path, 0, winreg.KEY_SET_VALUE | winreg.KEY_WOW64_64KEY) as key:
            winreg.DeleteValue(key, name)
            return True
    except OSError:
        return False


# ---------------------------------------------------------------------------
# filesystem helpers
# ---------------------------------------------------------------------------

def write_text(path: str, text: str, encoding: str = "utf-8", newline: str = "\r\n"):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    data = text.replace("\r\n", "\n").replace("\n", newline)
    with open(path, "w", encoding=encoding, newline="") as f:
        f.write(data)


def make_shortcut(lnk_path: str, target: str, arguments: str = "", working_dir: str = "",
                  description: str = "", icon: str = "") -> bool:
    """Create a .lnk through the WScript.Shell COM object (no extra packages)."""
    os.makedirs(os.path.dirname(lnk_path), exist_ok=True)
    if os.path.exists(lnk_path):
        os.remove(lnk_path)
    ps = (
        "$w = New-Object -ComObject WScript.Shell; "
        "$s = $w.CreateShortcut($env:WA_LNK); "
        "$s.TargetPath = $env:WA_TARGET; "
        "$s.Arguments = $env:WA_ARGS; "
        "$s.WorkingDirectory = $env:WA_WORKDIR; "
        "$s.Description = $env:WA_DESC; "
        + ("$s.IconLocation = $env:WA_ICON; " if icon else "")
        + "$s.Save()"
    )
    env = dict(os.environ)
    env.update({
        "WA_LNK": lnk_path,
        "WA_TARGET": target,
        "WA_ARGS": arguments,
        "WA_WORKDIR": working_dir,
        "WA_DESC": description,
        "WA_ICON": icon,
    })
    flags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    r = subprocess.run(
        ["powershell", "-NoProfile", "-NonInteractive", "-Command", ps],
        env=env, capture_output=True, text=True, creationflags=flags,
    )
    return r.returncode == 0 and os.path.exists(lnk_path)


def remove_path(path: str) -> bool:
    if not os.path.exists(path):
        return False
    try:
        if os.path.isdir(path):
            shutil.rmtree(path)
        else:
            os.remove(path)
        return True
    except OSError:
        return False


# ---------------------------------------------------------------------------
# fixture definition
# ---------------------------------------------------------------------------

FAKE_UNINSTALL_CMD = r"""@echo off
rem WinAtelier M2 fixture uninstaller. Safe to run: only writes markers next to itself.
rem Usage: fake_uninstall.cmd [--exit N] [--sleep S] [--marker NAME] [/quiet fail|slow]
setlocal EnableExtensions
set "EXITCODE=0"
set "SLEEP=0"
set "MARKER=uninstall_marker.txt"
:parse
if "%~1"=="" goto run
if /i "%~1"=="--exit" (set "EXITCODE=%~2" & shift & shift & goto parse)
if /i "%~1"=="--sleep" (set "SLEEP=%~2" & shift & shift & goto parse)
if /i "%~1"=="--marker" (set "MARKER=%~2" & shift & shift & goto parse)
if /i "%~1"=="/quiet" (shift & goto parse)
if /i "%~1"=="fail" (set "EXITCODE=9" & shift & goto parse)
if /i "%~1"=="slow" (set "SLEEP=3" & shift & goto parse)
shift
goto parse
:run
if not "%WA_FIXTURE_EXIT%"=="" set "EXITCODE=%WA_FIXTURE_EXIT%"
if not "%WA_FIXTURE_SLEEP%"=="" set "SLEEP=%WA_FIXTURE_SLEEP%"
if %SLEEP% GTR 0 timeout /t %SLEEP% /nobreak >nul
>"%~dp0%MARKER%" echo uninstalled %DATE% %TIME% args=%*
>"%~dp0last_exit_code.txt" echo %EXITCODE%
exit /b %EXITCODE%
"""

FAKE_INSTALL_CMD = r"""@echo off
rem WinAtelier M2 fixture installer for install-monitor tests.
rem Copies a few files under the fixture root and writes HKCU keys only.
setlocal EnableExtensions
set "ROOT=%~dp0"
set "APP=%ROOT%Installed\FakeInstalledApp"
if not exist "%APP%" mkdir "%APP%"
>"%APP%\fakeinstalled.exe" echo fake exe %RANDOM%
>"%APP%\readme.txt" echo installed by fixture
if not exist "%ROOT%InstalledData" mkdir "%ROOT%InstalledData"
>"%ROOT%InstalledData\settings.ini" echo [main]>nul
>>"%ROOT%InstalledData\settings.ini" echo name=FakeInstalledApp
reg add "HKCU\Software\WinAtelierTest\__CASE__\InstalledApp" /v DisplayName /t REG_SZ /d "WinAtelier 夹具安装程序" /f >nul
reg add "HKCU\Software\WinAtelierTest\__CASE__\InstalledApp" /v Version /t REG_SZ /d "1.0" /f >nul
exit /b 0
"""


def _app_keys(meta: dict, root: str) -> list:
    reg_path = meta["reg_path"]
    uninstall = reg_path + "\\Uninstall"
    fake_cmd = os.path.join(root, "fake_uninstall.cmd")
    fake_exe = os.path.join(root, "FakeApp", "fakeapp.exe")
    items = []

    # 1. Classic uninstall entry pointing at our fake uninstaller.
    items.append((uninstall + "\\FakeApp", {
        "DisplayName": FAKE_APP_NAME,
        "DisplayVersion": FAKE_APP_VERSION,
        "Publisher": FAKE_APP_PUBLISHER,
        "Comments": "WinAtelier 夹具测试项（可安全删除）",
        "InstallDate": "20261201",
        "EstimatedSize": (20480, winreg.REG_DWORD),
        "InstallLocation": os.path.join(root, "FakeApp") + "\\",
        "DisplayIcon": fake_exe + ",0",
        "UninstallString": '"' + fake_cmd + '"',
        "QuietUninstallString": '"' + fake_cmd + '" /quiet',
        "ModifyPath": '"' + fake_cmd + '" --modify',
        "URLInfoAbout": "https://example.invalid/fakeapp",
        "NoModify": (0, winreg.REG_DWORD),
        "NoRepair": (1, winreg.REG_DWORD),
    }))
    # 2. MSI-style entry (WindowsInstaller=1) with a fake product code.
    items.append((uninstall + "\\" + FAKE_MSI_CODE, {
        "DisplayName": FAKE_MSI_NAME,
        "DisplayVersion": "4.5.6",
        "Publisher": FAKE_APP_PUBLISHER,
        "InstallDate": "20261115",
        "EstimatedSize": (1024, winreg.REG_DWORD),
        "WindowsInstaller": (1, winreg.REG_DWORD),
        "UninstallString": "MsiExec.exe /I" + FAKE_MSI_CODE,
        "ModifyPath": "MsiExec.exe /I" + FAKE_MSI_CODE,
        "InstallLocation": os.path.join(root, "FakeMsi") + "\\",
    }))
    # 3. System component (hidden from the main list, shown in components mode).
    items.append((uninstall + "\\FakeSystemComponent", {
        "DisplayName": "WinAtelier 夹具系统组件",
        "DisplayVersion": "1.0",
        "Publisher": "WinAtelier Test Publisher",
        "SystemComponent": (1, winreg.REG_DWORD),
        "EstimatedSize": (64, winreg.REG_DWORD),
    }))
    # 4. Child/update entry.
    items.append((uninstall + "\\FakeChildUpdate", {
        "DisplayName": "WinAtelier 夹具子更新",
        "ParentKeyName": "FakeApp",
        "ParentDisplayName": FAKE_APP_NAME,
        "Publisher": FAKE_APP_PUBLISHER,
    }))
    # 5. Entry without UninstallString.
    items.append((uninstall + "\\FakeNoUninstall", {
        "DisplayName": "WinAtelier 夹具无卸载器",
        "DisplayVersion": "0.1",
        "Publisher": "WinAtelier Test Publisher",
        "InstallDate": "20260101",
    }))
    # 6. Fake app data key referenced by leftover scans.
    items.append((reg_path + "\\AppData", {
        "": "WinAtelier fixture app data",
        "AppName": "FakeApp",
        "InstallPath": os.path.join(root, "FakeApp"),
        "Counter": (7, winreg.REG_DWORD),
    }))
    # 7. Fake startup registration under the isolated test root (always safe).
    items.append((reg_path + "\\Startup\\Run", {
        "WinAtelierFixture": '"' + fake_exe + '" --startup',
    }))
    return items


def create(case: str, root: str, with_run: bool = True) -> dict:
    meta = case_names(case)
    root = os.path.abspath(root)

    # Idempotent: clean anything from a previous run first.
    cleaned = cleanup(case, root, quiet=True)

    os.makedirs(root, exist_ok=True)
    app_dir = os.path.join(root, "FakeApp")
    os.makedirs(os.path.join(app_dir, "data"), exist_ok=True)
    os.makedirs(os.path.join(app_dir, "EmptyNested", "Inner"), exist_ok=True)
    os.makedirs(os.path.join(app_dir, "subdir"), exist_ok=True)
    os.makedirs(os.path.join(root, "AppDataRoaming", "FakeApp"), exist_ok=True)
    os.makedirs(os.path.join(root, "StartMenu"), exist_ok=True)
    os.makedirs(os.path.join(root, "Desktop"), exist_ok=True)
    os.makedirs(os.path.join(root, "ProgramData", "FakeApp"), exist_ok=True)

    fake_exe = os.path.join(app_dir, "fakeapp.exe")
    write_text(fake_exe, "MZ WinAtelier fixture placeholder (not a real executable)\n")
    write_text(os.path.join(app_dir, "data", "readme.txt"), "WinAtelier fixture data file.\n")
    with open(os.path.join(app_dir, "data", "cache.bin"), "wb") as f:
        f.write(bytes(range(256)) * 8)
    write_text(os.path.join(app_dir, "subdir", "keep.txt"), "keep me\n")
    write_text(os.path.join(root, "AppDataRoaming", "FakeApp", "settings.ini"), "[main]\nuser=fake\n")
    write_text(os.path.join(root, "ProgramData", "FakeApp", "machine.dat"), "programdata\n")
    write_text(os.path.join(root, "fake_uninstall.cmd"), FAKE_UNINSTALL_CMD, encoding="gbk")
    write_text(
        os.path.join(root, "install_fake_app.cmd"),
        FAKE_INSTALL_CMD.replace("__CASE__", case),
        encoding="gbk",
    )

    shortcuts = []
    lnk_good = os.path.join(root, "StartMenu", "WinAtelier 夹具程序.lnk")
    if make_shortcut(lnk_good, fake_exe, "--startup", app_dir, "WinAtelier 夹具程序"):
        shortcuts.append(lnk_good)
    lnk_broken = os.path.join(root, "Desktop", "WinAtelier 坏快捷方式.lnk")
    if make_shortcut(lnk_broken, os.path.join(app_dir, "missing_target.exe"), "", app_dir, "指向不存在目标的测试快捷方式"):
        shortcuts.append(lnk_broken)

    reg_items = _app_keys(meta, root)
    for sub, values in reg_items:
        reg_set(winreg.HKEY_CURRENT_USER, sub, values)

    run_created = False
    if with_run:
        run_data = '"' + fake_exe + '" --startup'
        reg_set(winreg.HKEY_CURRENT_USER, RUN_KEY, {meta["run_value"]: run_data})
        meta["run_data"] = run_data
        run_created = True

    manifest = {
        "case": case,
        "root": root,
        "reg_path": meta["reg_path"],
        "run_key": RUN_KEY if run_created else None,
        "run_value": meta["run_value"] if run_created else None,
        "run_data": meta["run_data"],
        "fake_exe": fake_exe,
        "fake_uninstall": os.path.join(root, "fake_uninstall.cmd"),
        "install_script": os.path.join(root, "install_fake_app.cmd"),
        "shortcuts": shortcuts,
    }
    with open(os.path.join(root, "_fixture_manifest.json"), "w", encoding="utf-8") as f:
        json.dump(manifest, f, ensure_ascii=False, indent=2)
    out = status(case, root)
    out["cleaned_before_create"] = cleaned
    return out


def cleanup(case: str, root: str, quiet: bool = False) -> dict:
    meta = case_names(case)
    root = os.path.abspath(root)
    removed = {"registry_root": False, "run_value": False, "root_dir": False}
    manifest = {}
    mpath = os.path.join(root, "_fixture_manifest.json")
    if os.path.exists(mpath):
        try:
            with open(mpath, "r", encoding="utf-8") as f:
                manifest = json.load(f)
        except Exception:
            manifest = {}

    removed["registry_root"] = reg_delete_tree(winreg.HKEY_CURRENT_USER, meta["reg_path"])

    # The Run value is removed only if it still points into the fixture root.
    run_data = reg_read(winreg.HKEY_CURRENT_USER, RUN_KEY, meta["run_value"])
    if run_data is not None:
        try:
            points_to_fixture = root.lower() in str(run_data).lower()
        except Exception:
            points_to_fixture = False
        if points_to_fixture or manifest.get("run_value") == meta["run_value"]:
            removed["run_value"] = reg_delete_value(winreg.HKEY_CURRENT_USER, RUN_KEY, meta["run_value"])

    if os.path.isdir(root):
        # Clear read-only flags that files may have picked up.
        for dirpath, dirnames, filenames in os.walk(root):
            for n in filenames + dirnames:
                p = os.path.join(dirpath, n)
                try:
                    os.chmod(p, 0o666)
                except OSError:
                    pass
        removed["root_dir"] = remove_path(root)

    if quiet:
        return removed
    result = status(case, root)
    result["removed"] = removed
    return result


def status(case: str, root: str) -> dict:
    meta = case_names(case)
    root = os.path.abspath(root)
    reg_subkeys = []
    try:
        with winreg.OpenKeyEx(winreg.HKEY_CURRENT_USER, meta["reg_path"], 0,
                              winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as key:
            i = 0
            while True:
                try:
                    reg_subkeys.append(winreg.EnumKey(key, i))
                    i += 1
                except OSError:
                    break
    except OSError:
        pass
    uninstall = []
    try:
        with winreg.OpenKeyEx(winreg.HKEY_CURRENT_USER, meta["reg_path"] + "\\Uninstall", 0,
                              winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as key:
            i = 0
            while True:
                try:
                    sub = winreg.EnumKey(key, i)
                    i += 1
                except OSError:
                    break
                try:
                    with winreg.OpenKeyEx(key, sub, 0, winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as sk:
                        name, _ = winreg.QueryValueEx(sk, "DisplayName")
                except OSError:
                    name = None
                uninstall.append({"subkey": sub, "display_name": name})
    except OSError:
        pass
    files = []
    for dirpath, dirnames, filenames in os.walk(root):
        rel = os.path.relpath(dirpath, root)
        for n in sorted(filenames):
            files.append(os.path.join(rel, n).replace("\\", "/") if rel != "." else n)
    files.sort()
    run_data = reg_read(winreg.HKEY_CURRENT_USER, RUN_KEY, meta["run_value"])
    return {
        "case": case,
        "root": root,
        "reg_path": "HKCU\\" + meta["reg_path"],
        "registry_exists": bool(reg_subkeys) or reg_read(winreg.HKEY_CURRENT_USER, meta["reg_path"], "AppName") is not None,
        "reg_subkeys": reg_subkeys,
        "uninstall_entries": uninstall,
        "run_value_present": run_data is not None,
        "root_exists": os.path.isdir(root),
        "files": files,
    }


def list_cases() -> dict:
    base = os.environ.get("TEMP") or os.environ.get("TMP") or "."
    found = []
    try:
        with winreg.OpenKeyEx(winreg.HKEY_CURRENT_USER, REG_PARENT, 0,
                              winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as key:
            i = 0
            while True:
                try:
                    found.append(winreg.EnumKey(key, i))
                    i += 1
                except OSError:
                    break
    except OSError:
        pass
    roots = []
    base_dir = os.path.join(base, "WinAtelierTest")
    if os.path.isdir(base_dir):
        roots = sorted(os.listdir(base_dir))
    return {"registry_cases": sorted(found), "temp_cases": roots}


def main(argv=None) -> int:
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except Exception:
            pass
    ap = argparse.ArgumentParser(description="WinAtelier M2 test fixtures")
    ap.add_argument("command", choices=["create", "cleanup", "status", "list"])
    ap.add_argument("--case", default=DEFAULT_CASE)
    ap.add_argument("--root", default=None)
    ap.add_argument("--no-run", action="store_true", help="do not create the HKCU Run value")
    args = ap.parse_args(argv)
    root = args.root or default_root(args.case)

    if args.command == "create":
        out = create(args.case, root, with_run=not args.no_run)
    elif args.command == "cleanup":
        out = cleanup(args.case, root)
    elif args.command == "status":
        out = status(args.case, root)
    else:
        out = list_cases()
    print(json.dumps(out, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
