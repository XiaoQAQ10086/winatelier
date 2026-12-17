//! wa-app — composition root that will own the Feature registry and AppCtx.
//! Stage 0: empty skeleton.

pub struct AppCtx;

pub fn feature_title(feature: &dyn wa_feature_api::Feature) -> &'static str {
    feature.title_zh()
}

pub fn is_high_priority(class: wa_core::PriorityClass) -> bool {
    matches!(
        class,
        wa_core::PriorityClass::High | wa_core::PriorityClass::Realtime
    )
}
