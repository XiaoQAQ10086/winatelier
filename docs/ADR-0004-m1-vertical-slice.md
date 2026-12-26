# ADR-0004: M1 vertical slice — process feature layering and idle policy

- Date: 2026-12-17
- Status: proposed (awaiting owner acceptance of the M1 test build)

## Decisions

1. **New crate `wa-feature-process`**: owns the M1 process feature and implements `wa_feature_api::Feature`
   (`process.list`, `process.set_priority`, `process.set_affinity`, `process.undo_last`).
   `wa-ui → wa-app → wa-feature-process → wa-engine/wa-win → wa-core`. The UI never calls Win32 directly.
2. **`wa-win` is still the only unsafe crate**: Toolhelp32 snapshot + OpenProcess/QueryFullProcessImageNameW,
   Get/SetPriorityClass, Get/SetProcessAffinityMask, GetProcessTimes, GetProcessMemoryInfo.
   Raw errors are `WinError(code)` with a Chinese message.
3. **`wa-engine::CpuSampler`**: CPU% = (Δkernel+user time) / elapsed / logical CPUs × 100, per-process.
   First sample after start reads 0 (no baseline).
4. **Rollback journal**: `data\rollback.json` next to the exe (JSON array of `ChangeRecord {id, time, pid, created,
   name, field, old_value, new_value, undone}`). Every successful change writes 原值→新值 *before* returning;
   `undo_last` verifies the `ProcessKey` (pid + creation FILETIME) so PID reuse cannot make us undo the wrong process.
   All changes are read-back-verified after the Win32 call.
5. **Idle CPU policy for M1**: auto refresh is **off by default** (full re-snapshot + view rebuild every 1 s
   measured >0.1% — breaks the red line). The toolbar has a manual 刷新 button and an opt-in
   「自动刷新 2 秒」 checkbox. Default-off 5×5 s measurement: idle 0.004%, WS 33.0 MB, private WS 16.1 MB,
   startup 21.5 ms, exit clean 5/5; 5-minute: idle 0.001%, WS 33.0 MB, private WS 16.1 MB, exit clean.
6. **Close handling**: two layers. (a) `iced::window::close_requests()` subscription → `Message::CloseRequested`
   → `iced::exit()` with `.exit_on_close_request(false)`; (b) after long-idle close turned out flaky:
   winit owns a **second visible top-level window** (`Winit Thread Event Target`) besides the main
   `Window Class`. After long idle `Process.MainWindowHandle` sometimes points at it. `wa-win::ensure_close_guard()`
   now subclasses **every visible top-level window** of the process (per-HWND previous-proc map via
   `Mutex<HashMap<isize,isize>>`); any `WM_CLOSE` calls `ExitProcess(0)` immediately (journal writes are
   synchronous, so nothing is lost). A 200 ms re-check thread re-installs the subclass if winit resets it
   (adds 1 thread → 25). Verified: posting WM_CLOSE to either window exits at once; final 5×5 + 300 s idle
   measurements both exit_clean with 0 residue.

## Consequences

- The process table is a hand-built column of `button` rows inside `scrollable` (iced 0.14 has no virtualized
  DataTable in the lean feature set — see ADR-0003). 108–128 rows in our snapshot were fine for M1.
- `WINATELIER_DEMO_SELECT=<pid>` is a small screenshot-test hook that pre-selects a row (no UI effect otherwise).
  `WINATELIER_TICK_MS` / `WINATELIER_AUTO_REFRESH` exist for the same kind of measurement experiments.
  `WINATELIER_CLOSE_GUARD_LOG=<file>` logs the guard install/WM_CLOSE line for debugging (off by default).
  `WINATELIER_NO_CLOSE_SUB` / `WINATELIER_DEBUG_LOG` are leftover diagnostic hooks (not needed normally).
- No `requireAdministrator` manifest yet; no i18n, tray, settings in M1.
