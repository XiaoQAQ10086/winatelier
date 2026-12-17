# ADR-0003: UI stack — iced 0.14 + tiny-skia (lean renderer)

- Date: 2026-12-17
- Status: accepted by owner: “改用 iced”
- Supersedes: ADR-0002 (GPUI 0.3)

## Decision

`wa-ui` uses **iced 0.14.0** with `default-features = false` and exactly:

```toml
iced = { version = "0.14.0", default-features = false, features = ["tiny-skia", "crisp", "thread-pool"] }
```

The default wgpu renderer is NOT enabled. `tiny-skia` is the software renderer; this is the low-memory configuration.
We do not use GPUI, GPUI Kit, egui, WebView, Tauri.

## Why

The UI bakeoff (docs/UI-BAKEOFF.md, same machine, same 980x600 one-line window) measured:

- iced 0.14 + tiny-skia lean: **21.9 MB WorkingSet64 / 7.8 MB private WS / 3.59 MB exe / 24 threads**
- GPUI 0.3 baseline: 58.0-61.0 MB WS -> fails the 50 MB red line
- egui 0.38 best (glow lean): 78.8 MB -> does not beat GPUI
- iced default wgpu build: 134 MB -> never use the default feature set
- pure Win32: 10.1 MB but would mean writing layout/text/theme/IME/accessibility from scratch

iced plus tiny-skia is the only UI framework option that meets the ≤50 MB red line while staying a real modern-UI toolkit.
iced is pure Rust, MIT, its Elm Model/Message/update/view structure fits the decoupling contract; Chinese text renders via system font fallback.

## Consequences

- `wa-ui/Cargo.toml` depends on `iced` only (no gpui / gpui_platform).
- Stage 0 screen rewritten in iced: same four cards, Chinese text, iced 0.14 in header.
- Latest release is iced 0.14.0 (2025-12-07; no newer release yet as of 2026-12-17) -> stability risk; watch it.
- No built-in virtualized DataTable -> M1's process table must be built on iced's canvas/list ourselves.
- Use tiny-skia only; enabling `wgpu` puts memory back to 134 MB.
