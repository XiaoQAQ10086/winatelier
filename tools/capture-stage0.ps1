param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\target\release\winatelier.exe'),
    [string]$OutFile = (Join-Path $PSScriptRoot '..\docs\stage0-screenshot.png')
)

$ErrorActionPreference = 'Stop'
$src = @'
using System;
using System.Runtime.InteropServices;
public class WinAtelierCapture {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdcBlt, uint nFlags);
}
'@
Add-Type -TypeDefinition $src
Add-Type -AssemblyName System.Drawing

$p = Start-Process -FilePath $Exe -PassThru
try {
    Start-Sleep -Seconds 2
    $p.Refresh()
    $h = $p.MainWindowHandle
    if ($h -eq 0) { throw 'no main window' }
    $r = New-Object WinAtelierCapture+RECT
    [WinAtelierCapture]::GetWindowRect($h, [ref]$r) | Out-Null
    $w = $r.Right - $r.Left; $hgt = $r.Bottom - $r.Top
    $bmp = New-Object System.Drawing.Bitmap($w, $hgt)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $g.GetHdc()
    $ok = [WinAtelierCapture]::PrintWindow($h, $hdc, 2)
    $g.ReleaseHdc($hdc)
    $bmp.Save([IO.Path]::GetFullPath($OutFile), [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    Write-Host "PrintWindow=$ok saved=$OutFile ${w}x${hgt} title=$($p.MainWindowTitle)"
} finally {
    $p.CloseMainWindow() | Out-Null
    Start-Sleep -Milliseconds 300
    if (-not $p.HasExited) { $p.Kill() }
}
