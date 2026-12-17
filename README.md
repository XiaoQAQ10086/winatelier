# WinAtelier · Windows 工坊

> Open-source, portable Windows optimization toolbox, written in Rust.
> 开源、免费、绿色便携的 Windows 优化工具箱。

Status: **Stage 0 — foundation / UI spike** (2026-12-17).

- License: MIT OR Apache-2.0
- Platform: Windows 10 1507–22H2 x64, Windows 11 21H2+ x64
- UI: GPUI — the official `gpui` 0.3 crate from zed-industries (no GPUI Kit)
- Docs: [docs/ROADMAP-v1.1.md](docs/ROADMAP-v1.1.md)
- Stage 0 report: [docs/STAGE0.md](docs/STAGE0.md) · [screenshot](docs/stage0-screenshot.png)
- UI bakeoff (egui vs iced vs Win32): [docs/UI-BAKEOFF.md](docs/UI-BAKEOFF.md)

## Build (stage 0)

```powershell
cargo build --release -p wa-ui
.\target\release\winatelier.exe
```

See [docs/STAGE0.md](docs/STAGE0.md) for the gate result and [docs/PERF.md](docs/PERF.md) for the measurement protocol.
