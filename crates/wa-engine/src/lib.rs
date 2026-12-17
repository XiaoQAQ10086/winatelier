//! wa-engine — sampler, rule runner, rollback journal. Stage 0: empty skeleton.

pub fn priority_label(class: wa_core::PriorityClass) -> &'static str {
    class.label()
}
