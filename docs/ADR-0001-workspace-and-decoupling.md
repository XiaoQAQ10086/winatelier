# ADR-0001: Workspace layout and the decoupling contract

- Date: 2026-12-17
- Status: accepted (owner delegated the technical choice)

## Decision

1. Every feature is its own crate under `crates/wa-feature-*`; it registers commands/events only through `wa-feature-api`.
2. `wa-ui` never calls Win32 directly; it goes through `wa-app` / `wa-core` traits.
3. Dependencies are one-way: `wa-ui → wa-app → wa-feature-api → wa-feature-* → wa-compat → wa-win → windows-sys/windows`. `wa-core` is OS-free and testable without a UI.
4. Every module can be enabled/disabled independently.
5. A third-party plugin SDK is deferred past v1.

## Workspace (stage 0 skeleton)

```
wa-core           pure data types / rule model (no Windows deps)
wa-feature-api    Feature contract
wa-compat         version detection + capability matrix (lowest layer)
wa-win            the only unsafe layer (Win32 wrappers) — empty in stage 0
wa-engine         sampler / rule runner / rollback journal — empty in stage 0
wa-app            composition root — empty in stage 0
wa-ui             GPUI window (stage 0 spike)
```
