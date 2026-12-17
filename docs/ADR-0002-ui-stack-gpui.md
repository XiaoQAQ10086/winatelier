# ADR-0002: UI stack — official GPUI (no GPUI Kit)

- Date: 2026-12-17
- Status: **superseded by ADR-0003** — accepted by owner (“UI 用最新的 GPUI，不用 kit”), then replaced the same day after the UI bakeoff

## Decision

Use the official `gpui` crate from zed-industries (0.3.0 on crates.io, Apache-2.0,
published 2026-12-09) plus its `gpui_platform` layer, directly. No GPUI Kit, no
egui, no Iced, no WebView.

## Why

- Owner's explicit choice: latest GPUI, not GPUI Kit.
- GPUI is the GPU-accelerated framework behind Zed: declarative Rust views,
  retained state, flexbox styling, accessibility, virtualized lists.
- Apache-2.0, consistent with WinAtelier's MIT OR Apache-2.0 licensing.

## Risks to measure in stage 0

- idle memory / cold start against the performance red lines (docs/PERF.md)
- Chinese text rendering and IME
- Win10 1507 compatibility (GPUI says Windows 10 or later — must be measured)
- GPUI is pre-1.0: pin 0.3.0 and expect breaking changes.

Fallback if the gate fails: come back to the owner before switching (egui 0.36 considered earlier).
