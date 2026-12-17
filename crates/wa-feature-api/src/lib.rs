//! wa-feature-api — the contract every feature module implements.
//!
//! Stage 0: contract only. The real command/event registry arrives in M1.

use wa_core::PriorityClass;

/// Stable feature id, kebab-case: e.g. `process`, `uninstall`, `startup`.
pub type FeatureId = &'static str;

/// A command a feature exposes to the UI.
#[derive(Clone, Copy, Debug)]
pub struct CommandDef {
    pub id: &'static str,
    pub title_zh: &'static str,
    pub title_en: &'static str,
}

/// A feature module (independent crate, opt-in toggle, no direct Win32 from UI).
pub trait Feature: Send + Sync {
    fn id(&self) -> FeatureId;
    fn title_zh(&self) -> &'static str;
    fn title_en(&self) -> &'static str;
    fn commands(&self) -> &'static [CommandDef] {
        &[]
    }
}

/// A sample of the tiny OS-neutral API surface the UI may use in stage 0.
pub fn priority_label(class: PriorityClass) -> &'static str {
    class.label()
}
