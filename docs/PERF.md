# WinAtelier performance red lines (v1.0)

Baseline machine: AMD Ryzen 7 7800X3D (8C/16T), 15.7 GB RAM, Windows 11 Pro 26H2 (10.0.26300).

| Metric | Red line |
|---|---:|
| Idle 5-minute average CPU | < 0.1% |
| Main process + tray private working set (Task Manager's default “Memory” column) | ≤ 50 MB |
| Cold start to interactive | ≤ 1 s |
| After exit | 0 process residue, 0 new handles/threads |

Numbers may be adjusted after the stage-0 measurement, **downward only**.

**Metric note (learned in stage 0):** Windows has two “working set” numbers.
The number Task Manager shows by default is **private working set** (`Get-Counter '\Process(winatelier)\Working Set - Private'`).
`Get-Process` `WorkingSet64` includes shared pages (D3D, common DLLs) and is about 3× larger.
We record **both**; the red line uses the Task Manager default (private working set) and the other is an auxiliary disclosure.

## How to measure

- Cold start: median of 30 runs; time from process start to a visible, responding main window.
- Working set: `Working Set - Private` of the main process + tray process tree after IDLE settle, and also report `WorkingSet64` (total, shared pages included).
- CPU: `Get-Process` CPU delta over 5 minutes ÷ elapsed ÷ logical CPU count; look for a flat, idle profile.
- Exit: after closing the window, process is gone and no new handle/thread survives.
- Timers: minimum interval 1 s; prefer event-driven refresh. No busy polling.

`tools/measure-stage0.ps1` implements the stage-0 measurement.
