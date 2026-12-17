# WinAtelier compatibility matrix (skeleton)

Status: **all cells untested** until a VM/real run is recorded. Untested = ❓.

Supported families: Windows 10 1507 (10240) → 22H2 (19045) x64; Windows 11 21H2 (22000) → 26H2 (26300) x64.

Legend: ✅ supported · ⚠️ degraded · ❌ not supported · ❓ untested

| Capability | Win10 1507 | Win10 22H2 | Win11 21H2 | Win11 26H2 (baseline) |
|---|---|---|---|---|
| App launches / GPUI window | ❓ | ❓ | ❓ | ❓ |
| Process enumeration | ❓ | ❓ | ❓ | ❓ |
| Priority class changes | ❓ | ❓ | ❓ | ❓ |
| CPU affinity changes | ❓ | ❓ | ❓ | ❓ |

Rules:
- Read the real build with `RtlGetVersion`; use runtime capability probes; never hard-code the version alone.
- Every capability has a chain: preferred → fallback → unavailable.
- New APIs are loaded dynamically via `GetProcAddress`; never statically imported.
- Every matrix cell must be measured in a VM or real machine before turning green.
