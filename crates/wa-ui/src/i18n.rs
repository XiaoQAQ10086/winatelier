//! Lightweight Chinese / English UI localisation (zero allocations for static
//! labels, instant live switching without recreating the widget tree).

use std::cell::Cell;

use wa_app::{LanguageMode, ThemeMode};
use wa_core::{
    GpuPriority, IoPriority, MemoryPriority, PriorityClass, RuleValue, ThrottleLevel,
    WatchdogAction, WatchdogMetric,
};

thread_local! {
    static ENGLISH: Cell<bool> = const { Cell::new(false) };
}

pub fn set_english(en: bool) {
    ENGLISH.with(|c| c.set(en));
}

pub fn is_english() -> bool {
    ENGLISH.with(|c| c.get())
}

#[inline]
pub fn tr(zh: &'static str, en: &'static str) -> &'static str {
    if is_english() { en } else { zh }
}

pub fn resolve_english(mode: LanguageMode, system_prefers_zh: bool) -> bool {
    match mode {
        LanguageMode::Zh => false,
        LanguageMode::En => true,
        LanguageMode::System => !system_prefers_zh,
    }
}

pub fn priority_label(p: PriorityClass) -> &'static str {
    if is_english() {
        p.label_en()
    } else {
        p.label_zh()
    }
}

pub fn io_label(p: IoPriority) -> &'static str {
    if is_english() {
        p.label_en()
    } else {
        p.label_zh()
    }
}

pub fn mem_label(p: MemoryPriority) -> &'static str {
    if is_english() {
        p.label_en()
    } else {
        p.label_zh()
    }
}

pub fn gpu_label(p: GpuPriority) -> &'static str {
    if is_english() {
        p.label_en()
    } else {
        p.label_zh()
    }
}

pub fn throttle_label(t: ThrottleLevel) -> &'static str {
    if is_english() {
        t.label_en()
    } else {
        t.label_zh()
    }
}

pub fn watchdog_metric_label(m: WatchdogMetric) -> &'static str {
    if is_english() {
        m.label_en()
    } else {
        m.label_zh()
    }
}

pub fn rule_value_desc(v: &RuleValue) -> String {
    if is_english() {
        v.describe_en()
    } else {
        v.describe_zh()
    }
}

pub fn watchdog_action_desc(a: &WatchdogAction) -> String {
    if is_english() {
        a.describe_en()
    } else {
        a.describe_zh()
    }
}

pub fn theme_label(mode: ThemeMode) -> &'static str {
    if is_english() {
        mode.label_en()
    } else {
        mode.label_zh()
    }
}

pub fn lang_label(mode: LanguageMode) -> &'static str {
    if is_english() {
        mode.label_en()
    } else {
        mode.label_zh()
    }
}
