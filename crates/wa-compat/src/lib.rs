//! wa-compat — OS build detection helpers and cross-version capability rules.
//!
//! Pure Rust (zero Win32 dependencies) so every crate and unit test can verify
//! Windows 10 vs Windows 11 compatibility deterministically.

/// The four states every cell of `docs/compat-matrix.md` uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportLevel {
    Supported,
    Degraded,
    Unsupported,
    Untested,
}

/// Baseline machine build (Windows 11 26H2, 10.0.26300).
pub const BASELINE_BUILD: u32 = 26300;
/// First Windows 11 build (21H2).
pub const WIN11_MIN_BUILD: u32 = 22000;
/// Windows 11 22H2 build.
pub const WIN11_22H2_BUILD: u32 = 22621;
/// Windows 11 23H2 build.
pub const WIN11_23H2_BUILD: u32 = 22631;

/// Declarative OS build requirement for any system tweak or switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsRequirement {
    /// Works across Windows 10 and Windows 11.
    AnyWin10Plus,
    /// Applies only on Windows 10 (`build < 22000`); ignored or removed on Windows 11.
    Win10Only,
    /// Applies only on Windows 11 (`build >= 22000`); absent on Windows 10.
    Win11Only,
    /// Requires Windows 11 22H2 or newer (`build >= 22621`).
    Win11_22H2Plus,
    /// Applies only on Windows 11 21H2–22H2 (`22000..=22621`, removed in 23H2+).
    Win11_21H2_22H2Only,
    /// Requires Windows 11 23H2 or newer (`build >= 22631`).
    Win11_23H2Plus,
    /// Applies up to a maximum OS build (inclusive).
    MaxBuild {
        max: u32,
        label_zh: &'static str,
        label_en: &'static str,
    },
    /// Requires at least a minimum OS build (inclusive).
    MinBuild {
        min: u32,
        label_zh: &'static str,
        label_en: &'static str,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompatOutcome {
    pub supported: bool,
    pub reason_zh: Option<String>,
    pub reason_en: Option<String>,
}

impl CompatOutcome {
    pub fn ok() -> Self {
        Self {
            supported: true,
            reason_zh: None,
            reason_en: None,
        }
    }

    pub fn unsupported(zh: impl Into<String>, en: impl Into<String>) -> Self {
        Self {
            supported: false,
            reason_zh: Some(zh.into()),
            reason_en: Some(en.into()),
        }
    }
}

/// Human-readable Windows generation label for an OS build number.
pub fn os_family_label(build: u32) -> &'static str {
    if build >= WIN11_MIN_BUILD {
        "Windows 11"
    } else {
        "Windows 10"
    }
}

/// Evaluate whether `req` is supported on `build`.
/// When `build == 0` (unknown / probe failed), fail open so we never wrongly
/// lock out a real machine.
pub fn check_requirement(req: OsRequirement, build: u32) -> CompatOutcome {
    if build == 0 {
        return CompatOutcome::ok();
    }
    match req {
        OsRequirement::AnyWin10Plus => CompatOutcome::ok(),
        OsRequirement::Win10Only => {
            if build < WIN11_MIN_BUILD {
                CompatOutcome::ok()
            } else {
                CompatOutcome::unsupported(
                    "仅 Win10 生效（Win11 已移除或忽略）",
                    "Windows 10 only (ignored on Windows 11)",
                )
            }
        }
        OsRequirement::Win11Only => {
            if build >= WIN11_MIN_BUILD {
                CompatOutcome::ok()
            } else {
                CompatOutcome::unsupported(
                    "仅 Win11 生效（当前为 Win10）",
                    "Windows 11 only (current OS is Windows 10)",
                )
            }
        }
        OsRequirement::Win11_22H2Plus => {
            if build >= WIN11_22H2_BUILD {
                CompatOutcome::ok()
            } else {
                CompatOutcome::unsupported(
                    "需 Win11 22H2 及以上版本",
                    "Requires Windows 11 22H2 or later",
                )
            }
        }
        OsRequirement::Win11_21H2_22H2Only => {
            if (WIN11_MIN_BUILD..=WIN11_22H2_BUILD).contains(&build) {
                CompatOutcome::ok()
            } else if build < WIN11_MIN_BUILD {
                CompatOutcome::unsupported(
                    "仅 Win11 21H2–22H2 生效（当前为 Win10）",
                    "Windows 11 21H2–22H2 only",
                )
            } else {
                CompatOutcome::unsupported(
                    "仅 Win11 21H2–22H2 生效（23H2+ 已移除聊天按钮）",
                    "Removed in Windows 11 23H2+",
                )
            }
        }
        OsRequirement::Win11_23H2Plus => {
            if build >= WIN11_23H2_BUILD {
                CompatOutcome::ok()
            } else {
                CompatOutcome::unsupported(
                    "需 Win11 23H2 及以上版本",
                    "Requires Windows 11 23H2 or later",
                )
            }
        }
        OsRequirement::MaxBuild {
            max,
            label_zh,
            label_en,
        } => {
            if build <= max {
                CompatOutcome::ok()
            } else {
                CompatOutcome::unsupported(label_zh, label_en)
            }
        }
        OsRequirement::MinBuild {
            min,
            label_zh,
            label_en,
        } => {
            if build >= min {
                CompatOutcome::ok()
            } else {
                CompatOutcome::unsupported(label_zh, label_en)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compat_matrix_distinguishes_win10_and_win11_builds() {
        // Win10 22H2 (19045)
        assert_eq!(os_family_label(19045), "Windows 10");
        assert!(check_requirement(OsRequirement::Win10Only, 19045).supported);
        assert!(!check_requirement(OsRequirement::Win11Only, 19045).supported);
        assert!(!check_requirement(OsRequirement::Win11_22H2Plus, 19045).supported);
        assert!(!check_requirement(OsRequirement::Win11_23H2Plus, 19045).supported);

        // Win11 21H2 (22000)
        assert_eq!(os_family_label(22000), "Windows 11");
        assert!(!check_requirement(OsRequirement::Win10Only, 22000).supported);
        assert!(check_requirement(OsRequirement::Win11Only, 22000).supported);
        assert!(!check_requirement(OsRequirement::Win11_22H2Plus, 22000).supported);
        assert!(check_requirement(OsRequirement::Win11_21H2_22H2Only, 22000).supported);

        // Win11 22H2 (22621)
        assert!(check_requirement(OsRequirement::Win11_22H2Plus, 22621).supported);
        assert!(check_requirement(OsRequirement::Win11_21H2_22H2Only, 22621).supported);
        assert!(!check_requirement(OsRequirement::Win11_23H2Plus, 22621).supported);

        // Win11 23H2 (22631) / 24H2 (26100) / 26H2 (26300)
        for b in [22631, 26100, 26300] {
            assert!(!check_requirement(OsRequirement::Win10Only, b).supported);
            assert!(check_requirement(OsRequirement::Win11Only, b).supported);
            assert!(check_requirement(OsRequirement::Win11_22H2Plus, b).supported);
            assert!(!check_requirement(OsRequirement::Win11_21H2_22H2Only, b).supported);
            assert!(check_requirement(OsRequirement::Win11_23H2Plus, b).supported);
        }

        // Unknown build fails open
        assert!(check_requirement(OsRequirement::Win11Only, 0).supported);
    }
}
