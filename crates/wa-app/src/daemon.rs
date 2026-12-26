//! Single-instance GUI guard and wake-existing-window helper.
//!
//! Minimizing to the tray keeps the in-process engine running at ~0% idle CPU
//! with `EmptyWorkingSet` memory trimming, so no separate `--daemon` process
//! is needed.

use std::sync::{Mutex, OnceLock};

use wa_win::SingletonGuard;

const GUI_MUTEX: &str = "Local\\WinAtelier.Gui";
const GUI_SHOW_EVENT: &str = "Local\\WinAtelier.Gui.Show";

/// Keeps the GUI singleton mutex alive for the whole GUI process lifetime.
static GUI_GUARD: OnceLock<Mutex<Option<SingletonGuard>>> = OnceLock::new();

/// Try to claim `Local\WinAtelier.Gui`. Returns `false` when another GUI
/// instance already owns it (in which case the caller should wake that one
/// and exit instead of opening a second window + tray icon).
pub fn try_claim_gui_singleton() -> bool {
    let cell = GUI_GUARD.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        if guard.is_none() {
            *guard = wa_win::acquire_singleton(GUI_MUTEX);
        }
        return guard.is_some();
    }
    false
}

/// Claim `Local\WinAtelier.Gui` (idempotent). Called once at GUI startup.
pub fn hold_gui_singleton() {
    let _ = try_claim_gui_singleton();
}

/// Ask the already-running GUI to bring its main window to the front.
pub fn wake_existing_gui() -> bool {
    let _ = wa_win::reset_event(GUI_SHOW_EVENT);
    wa_win::signal_event(GUI_SHOW_EVENT)
}

/// Listen (blocking, zero CPU) for `Local\WinAtelier.Gui.Show` from a second
/// launch and surface the existing window. Called once by the GUI process.
pub fn spawn_show_listener() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let _ = wa_win::reset_event(GUI_SHOW_EVENT);
    let _ = std::thread::Builder::new()
        .name("wa-show-listener".into())
        .spawn(|| {
            loop {
                if wa_win::wait_event(GUI_SHOW_EVENT, u32::MAX) {
                    let _ = wa_win::present_main();
                }
            }
        });
}
