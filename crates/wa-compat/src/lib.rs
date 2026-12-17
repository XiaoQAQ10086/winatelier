//! wa-compat — the lowest layer: OS build detection and the capability matrix.
//!
//! Stage 0 skeleton only. The real probes land with the first feature.

/// The four states every cell of docs/compat-matrix.md uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportLevel {
    Supported,
    Degraded,
    Unsupported,
    Untested,
}

/// Baseline machine build (Windows 11 26H2, 10.0.26300).
pub const BASELINE_BUILD: u32 = 26300;
