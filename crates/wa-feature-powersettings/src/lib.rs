//! Power plans (M4): a clean-room Rust re-implementation of PowerSettingsExplorer
//! plus two extra capabilities — creating custom power plans and locking the
//! active plan.
//!
//! Architecture:
//! - `wa_win::power` — the only `unsafe` layer (safe `powrprof` wrappers).
//! - this crate — model, pure formatters (registry value types, detail text),
//!   XML export/import, `powercfg` script generation, transactional service
//!   with rollback journal, and the plan-lock watchdog.
//! - `wa-app` re-exports this crate as `power`; `wa-ui` never calls Win32.
//!
//! Writes require an elevated process, snapshot the previous values *before*
//! writing, verify by reading back, and roll back automatically on failure.
//! Imported XML and hidden-attribute changes follow the same transaction path.

pub mod format;
pub mod lock;
pub mod model;
pub mod script;
pub mod service;
pub mod xml;

pub use lock::spawn_lock_watchdog;
pub use model::*;
pub use service::{
    ApplyReport, ImportReport, ImportValidation, Journal, JournalEntry, PortableConfigPreview,
    PowerService, build_export_groups, effective_index, read_index, validate_import,
};
pub use wa_win::power::PowerGuid;
