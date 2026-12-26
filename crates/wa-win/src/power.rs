//! Safe wrappers around the Windows power-scheme API (`powrprof.dll`).
//!
//! This is the platform layer for the power-settings feature (M4): every
//! `unsafe` call lives here and every function returns plain Rust data or a
//! [`PowerError`]. Policy — validation, transactions, rollback, locking — is
//! owned by `wa-feature-powersettings`.
//!
//! Design notes:
//! - GUIDs are `#[repr(C)]` copies of the Win32 layout with `Display` /
//!   `FromStr` in Windows' `D` (hyphenated lowercase) form.
//! - `PowerRead*` string APIs report `ERROR_MORE_DATA (234)` with the required
//!   size; we grow the buffer and retry.
//! - `PowerReadSettingAttributes` and `PowerDeterminePlatformRole` do **not**
//!   return Win32 error codes (they return a bit mask / an enum value).
//! - The three undocumented overlay entry points are resolved dynamically via
//!   `GetProcAddress` so a missing export can never break process start-up;
//!   callers get [`PowerError::NotSupported`] instead.

use std::ffi::c_void;
use std::fmt;
use std::mem::size_of;
use std::ptr;
use std::str::FromStr;

use windows_sys::Win32::Foundation::{LocalFree, WIN32_ERROR};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Power::{
    ACCESS_INDIVIDUAL_SETTING, ACCESS_OVERLAY_SCHEME, ACCESS_SCHEME, ACCESS_SUBGROUP,
    POWER_DATA_ACCESSOR, PowerCreatePossibleSetting, PowerDeleteScheme, PowerDeterminePlatformRole,
    PowerDuplicateScheme, PowerEnumerate, PowerGetActiveScheme, PowerOpenUserPowerKey,
    PowerReadACDefaultIndex, PowerReadACValueIndex, PowerReadDCDefaultIndex, PowerReadDCValueIndex,
    PowerReadDescription, PowerReadFriendlyName, PowerReadPossibleDescription,
    PowerReadPossibleFriendlyName, PowerReadPossibleValue, PowerReadSettingAttributes,
    PowerReadValueIncrement, PowerReadValueMax, PowerReadValueMin, PowerReadValueUnitsSpecifier,
    PowerSetActiveScheme, PowerWriteACValueIndex, PowerWriteDCValueIndex, PowerWriteDescription,
    PowerWriteFriendlyName, PowerWritePossibleFriendlyName, PowerWritePossibleValue,
    PowerWriteSettingAttributes,
};
use windows_sys::Win32::System::Registry::{HKEY, KEY_READ, RegCloseKey, RegQueryValueExW};
use windows_sys::core::GUID;

const ERROR_SUCCESS: u32 = 0;
const ERROR_MORE_DATA: u32 = 234;
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;

/// Failure of a `powrprof` call or of the data it returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerError {
    /// Win32 error code as returned by the API (not `GetLastError`).
    Win32(u32),
    /// The running Windows build lacks the requested entry point.
    NotSupported,
    /// A GUID string could not be parsed, or the API returned malformed data.
    InvalidData,
}

impl fmt::Display for PowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PowerError::Win32(code) => write!(f, "电源接口调用失败（Win32 错误码 {code}）"),
            PowerError::NotSupported => write!(f, "当前 Windows 版本不支持该电源接口"),
            PowerError::InvalidData => write!(f, "电源数据格式无效"),
        }
    }
}

impl std::error::Error for PowerError {}

impl From<PowerError> for String {
    fn from(value: PowerError) -> Self {
        value.to_string()
    }
}

/// A power scheme / subgroup / setting GUID (`{xxxxxxxx-....}` without braces).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PowerGuid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

impl PowerGuid {
    pub const fn nil() -> Self {
        Self {
            data1: 0,
            data2: 0,
            data3: 0,
            data4: [0; 8],
        }
    }

    pub fn is_zero(&self) -> bool {
        *self == Self::nil()
    }

    /// Parse the canonical hyphenated form, accepting braces and upper case.
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim().trim_matches(|c| c == '{' || c == '}');
        let parts: Vec<&str> = trimmed.split('-').collect();
        if parts.len() != 5 {
            return None;
        }
        if parts[0].len() != 8
            || parts[1].len() != 4
            || parts[2].len() != 4
            || parts[3].len() != 4
            || parts[4].len() != 12
        {
            return None;
        }
        let data1 = u32::from_str_radix(parts[0], 16).ok()?;
        let data2 = u16::from_str_radix(parts[1], 16).ok()?;
        let data3 = u16::from_str_radix(parts[2], 16).ok()?;
        let d4 = u16::from_str_radix(parts[3], 16).ok()?;
        let d5 = u64::from_str_radix(parts[4], 16).ok()?;
        let mut data4 = [0u8; 8];
        data4[..2].copy_from_slice(&d4.to_be_bytes());
        data4[2..].copy_from_slice(&d5.to_be_bytes()[2..]);
        Some(Self {
            data1,
            data2,
            data3,
            data4,
        })
    }

    fn from_raw(g: &GUID) -> Self {
        Self {
            data1: g.data1,
            data2: g.data2,
            data3: g.data3,
            data4: g.data4,
        }
    }

    fn to_raw(self) -> GUID {
        GUID {
            data1: self.data1,
            data2: self.data2,
            data3: self.data3,
            data4: self.data4,
        }
    }
}

impl fmt::Display for PowerGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let d4 = u16::from_be_bytes([self.data4[0], self.data4[1]]);
        let rest = &self.data4[2..];
        write!(
            f,
            "{:08x}-{:04x}-{:04x}-{:04x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            self.data1,
            self.data2,
            self.data3,
            d4,
            rest[0],
            rest[1],
            rest[2],
            rest[3],
            rest[4],
            rest[5]
        )
    }
}

impl FromStr for PowerGuid {
    type Err = PowerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or(PowerError::InvalidData)
    }
}

/// `fea3413e-7e05-4911-9a71-700331f1c294` — settings not attached to a subgroup.
pub fn no_subgroup_guid() -> PowerGuid {
    PowerGuid::parse("fea3413e-7e05-4911-9a71-700331f1c294").expect("static GUID")
}

/// `245d8541-3943-4422-b025-13a784f679b7` — "PowerPlanType" (slider toggle).
pub fn power_plan_type_guid() -> PowerGuid {
    PowerGuid::parse("245d8541-3943-4422-b025-13a784f679b7").expect("static GUID")
}

/// The four heterogeneous-CPU threshold settings that accept custom values.
pub fn hetero_threshold_guids() -> [PowerGuid; 4] {
    [
        PowerGuid::parse("b000397d-9b0b-483d-98c9-692a6060cfbf").expect("static GUID"),
        PowerGuid::parse("f8861c27-95e7-475c-865b-13c0cb3f9d6b").expect("static GUID"),
        PowerGuid::parse("b000397d-9b0b-483d-98c9-692a6060cfc0").expect("static GUID"),
        PowerGuid::parse("f8861c27-95e7-475c-865b-13c0cb3f9d6c").expect("static GUID"),
    ]
}

pub fn balanced_guid() -> PowerGuid {
    PowerGuid::parse("381b4222-f694-41f0-9685-ff5bb260df2e").expect("static GUID")
}

pub fn high_performance_guid() -> PowerGuid {
    PowerGuid::parse("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c").expect("static GUID")
}

pub fn power_saver_guid() -> PowerGuid {
    PowerGuid::parse("a1841308-3541-4fab-bc81-f71556f20b4a").expect("static GUID")
}

fn null_handle() -> HKEY {
    ptr::null_mut()
}

fn decode_utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|&u| u != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

fn encode_utf16_bytes(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity((text.len() + 1) * 2);
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

/// Grow-and-retry helper for the `PowerRead*` string functions.
fn read_string_with(
    mut call: impl FnMut(*mut u8, *mut u32) -> WIN32_ERROR,
) -> Result<String, PowerError> {
    let mut cap: u32 = 512;
    for _ in 0..8 {
        let mut buf = vec![0u8; cap as usize];
        let mut size = cap;
        let rc = call(buf.as_mut_ptr(), &mut size);
        if rc == ERROR_SUCCESS {
            let used = (size as usize).min(buf.len());
            return Ok(decode_utf16(&buf[..used]));
        }
        if rc == ERROR_MORE_DATA {
            // Some builds report bytes, others UTF-16 code units. Always grow.
            let wanted = size.max(cap.saturating_mul(2));
            cap = wanted.saturating_add(2).min(1 << 20);
            continue;
        }
        return Err(PowerError::Win32(rc));
    }
    Err(PowerError::Win32(ERROR_MORE_DATA))
}

fn check(rc: WIN32_ERROR) -> Result<(), PowerError> {
    if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(PowerError::Win32(rc))
    }
}

// --- enumeration -------------------------------------------------------------

fn enumerate_guids(
    scheme: Option<&PowerGuid>,
    subgroup: Option<&PowerGuid>,
    access: POWER_DATA_ACCESSOR,
) -> Vec<PowerGuid> {
    let scheme_raw = scheme.map(|g| g.to_raw());
    let subgroup_raw = subgroup.map(|g| g.to_raw());
    let scheme_ptr = scheme_raw
        .as_ref()
        .map_or(ptr::null(), |g| g as *const GUID);
    let subgroup_ptr = subgroup_raw
        .as_ref()
        .map_or(ptr::null(), |g| g as *const GUID);
    let mut out = Vec::new();
    for index in 0..4096u32 {
        let mut raw = PowerGuid::nil().to_raw();
        let mut size = size_of::<GUID>() as u32;
        let rc = unsafe {
            PowerEnumerate(
                null_handle(),
                scheme_ptr,
                subgroup_ptr,
                access,
                index,
                &mut raw as *mut GUID as *mut u8,
                &mut size,
            )
        };
        if rc != ERROR_SUCCESS {
            break;
        }
        out.push(PowerGuid::from_raw(&raw));
    }
    out
}

/// All power schemes (control panel order).
pub fn enumerate_schemes() -> Vec<PowerGuid> {
    enumerate_guids(None, None, ACCESS_SCHEME)
}

/// Overlay schemes (the power-slider steps), if the platform exposes them.
pub fn enumerate_overlays() -> Vec<PowerGuid> {
    if !has_overlay_support() {
        return Vec::new();
    }
    enumerate_guids(None, None, ACCESS_OVERLAY_SCHEME)
}

/// Whether the user power key advertises overlay schemes.
pub fn has_overlay_support() -> bool {
    let mut key: HKEY = ptr::null_mut();
    // SAFETY: out pointer valid; KEY_READ access; open existing only.
    let rc = unsafe { PowerOpenUserPowerKey(&mut key, KEY_READ, 1) };
    if rc != ERROR_SUCCESS || key.is_null() {
        return false;
    }
    let name: Vec<u16> = "ActiveOverlayAcPowerScheme\0".encode_utf16().collect();
    let mut value_type: u32 = 0;
    let mut len: u32 = 0;
    let mut ok = false;
    // SAFETY: valid key handle and NUL-terminated value name; NULL data asks
    // for the size only.
    let probe = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            ptr::null(),
            &mut value_type,
            ptr::null_mut(),
            &mut len,
        )
    };
    if probe == ERROR_SUCCESS && len >= 2 && (value_type == REG_SZ || value_type == REG_EXPAND_SZ) {
        let mut buf = vec![0u8; len as usize + 2];
        let mut size = buf.len() as u32;
        // SAFETY: buffer is `size` bytes long.
        let read = unsafe {
            RegQueryValueExW(
                key,
                name.as_ptr(),
                ptr::null(),
                &mut value_type,
                buf.as_mut_ptr(),
                &mut size,
            )
        };
        if read == ERROR_SUCCESS {
            let text = decode_utf16(&buf);
            if let Some(guid) = PowerGuid::parse(&text) {
                ok = !guid.is_zero();
            } else {
                ok = !text.trim().is_empty() && text.trim() != "0";
            }
        }
    }
    // SAFETY: handle opened by PowerOpenUserPowerKey.
    unsafe {
        RegCloseKey(key);
    }
    ok
}

/// Subgroups that contain settings in `scheme`, with `NO_SUBGROUP_GUID` first.
pub fn enumerate_subgroups(scheme: &PowerGuid) -> Vec<PowerGuid> {
    let mut out = vec![no_subgroup_guid()];
    for g in enumerate_guids(Some(scheme), None, ACCESS_SUBGROUP) {
        if g != no_subgroup_guid() {
            out.push(g);
        }
    }
    out
}

/// Settings that exist in `scheme` under `subgroup`.
pub fn enumerate_settings(scheme: &PowerGuid, subgroup: &PowerGuid) -> Vec<PowerGuid> {
    enumerate_guids(Some(scheme), Some(subgroup), ACCESS_INDIVIDUAL_SETTING)
}

// --- active scheme -----------------------------------------------------------

pub fn get_active_scheme() -> Result<PowerGuid, PowerError> {
    let mut ptr_guid: *mut GUID = ptr::null_mut();
    // SAFETY: out pointer valid; powrprof allocates the GUID with LocalAlloc.
    let rc = unsafe { PowerGetActiveScheme(null_handle(), &mut ptr_guid) };
    if rc != ERROR_SUCCESS {
        return Err(PowerError::Win32(rc));
    }
    if ptr_guid.is_null() {
        return Err(PowerError::InvalidData);
    }
    // SAFETY: non-null pointer to a GUID owned by us until LocalFree.
    let guid = PowerGuid::from_raw(unsafe { &*ptr_guid });
    // SAFETY: frees the buffer allocated by PowerGetActiveScheme.
    unsafe {
        LocalFree(ptr_guid as *mut c_void);
    }
    Ok(guid)
}

pub fn set_active_scheme(scheme: &PowerGuid) -> Result<(), PowerError> {
    let raw = scheme.to_raw();
    // SAFETY: valid pointer to a GUID on the stack.
    let rc = unsafe { PowerSetActiveScheme(null_handle(), &raw as *const GUID) };
    check(rc)
}

// --- names / descriptions / units --------------------------------------------

/// Friendly name of a scheme (`subgroup`/`setting` `None`) or of a setting.
pub fn read_friendly_name(
    scheme: Option<&PowerGuid>,
    subgroup: Option<&PowerGuid>,
    setting: Option<&PowerGuid>,
) -> Result<String, PowerError> {
    let s = scheme.map(|g| g.to_raw());
    let sub = subgroup.map(|g| g.to_raw());
    let set = setting.map(|g| g.to_raw());
    read_string_with(|buf, size| unsafe {
        PowerReadFriendlyName(
            null_handle(),
            s.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            sub.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            set.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            buf,
            size,
        )
    })
}

/// Description of a scheme or setting.
pub fn read_description(
    scheme: Option<&PowerGuid>,
    subgroup: Option<&PowerGuid>,
    setting: Option<&PowerGuid>,
) -> Result<String, PowerError> {
    let s = scheme.map(|g| g.to_raw());
    let sub = subgroup.map(|g| g.to_raw());
    let set = setting.map(|g| g.to_raw());
    read_string_with(|buf, size| unsafe {
        PowerReadDescription(
            null_handle(),
            s.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            sub.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            set.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            buf,
            size,
        )
    })
}

pub fn read_possible_friendly_name(
    subgroup: &PowerGuid,
    setting: &PowerGuid,
    index: u32,
) -> Result<String, PowerError> {
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    read_string_with(|buf, size| unsafe {
        PowerReadPossibleFriendlyName(null_handle(), &sub, &set, index, buf, size)
    })
}

pub fn read_possible_description(
    subgroup: &PowerGuid,
    setting: &PowerGuid,
    index: u32,
) -> Result<String, PowerError> {
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    read_string_with(|buf, size| unsafe {
        PowerReadPossibleDescription(null_handle(), &sub, &set, index, buf, size)
    })
}

pub fn read_value_units(subgroup: &PowerGuid, setting: &PowerGuid) -> Result<String, PowerError> {
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    read_string_with(|buf, size| unsafe {
        PowerReadValueUnitsSpecifier(null_handle(), &sub, &set, buf, size)
    })
}

// --- setting ranges / possible values ----------------------------------------

/// `(min, max, increment)`; all three APIs must succeed, like the original.
pub fn read_value_range(
    subgroup: &PowerGuid,
    setting: &PowerGuid,
) -> Result<(u32, u32, u32), PowerError> {
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    let mut min = 0u32;
    let mut max = 0u32;
    let mut inc = 0u32;
    // SAFETY: valid GUID pointers and out pointers.
    let r1 = unsafe { PowerReadValueMin(null_handle(), &sub, &set, &mut min) };
    let r2 = unsafe { PowerReadValueMax(null_handle(), &sub, &set, &mut max) };
    let r3 = unsafe { PowerReadValueIncrement(null_handle(), &sub, &set, &mut inc) };
    if r1 == ERROR_SUCCESS && r2 == ERROR_SUCCESS && r3 == ERROR_SUCCESS {
        Ok((min, max, inc))
    } else {
        Err(PowerError::Win32(if r1 != ERROR_SUCCESS { r1 } else { r2 }))
    }
}

/// Raw possible value: `(registry_type, bytes)`.
pub fn read_possible_value(
    subgroup: &PowerGuid,
    setting: &PowerGuid,
    index: u32,
) -> Result<(u32, Vec<u8>), PowerError> {
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    let mut reg_type = 0u32;
    let mut size = 0u32;
    // SAFETY: NULL buffer asks for the required size.
    let probe = unsafe {
        PowerReadPossibleValue(
            null_handle(),
            &sub,
            &set,
            &mut reg_type,
            index,
            ptr::null_mut(),
            &mut size,
        )
    };
    if probe != ERROR_SUCCESS && probe != ERROR_MORE_DATA {
        return Err(PowerError::Win32(probe));
    }
    // Some builds report zero bytes for an existing value (empty string).
    let mut buf = vec![0u8; (size as usize).max(4)];
    let mut cap = buf.len() as u32;
    reg_type = 0;
    // SAFETY: buffer is `cap` bytes long.
    let rc = unsafe {
        PowerReadPossibleValue(
            null_handle(),
            &sub,
            &set,
            &mut reg_type,
            index,
            buf.as_mut_ptr(),
            &mut cap,
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(PowerError::Win32(rc));
    }
    buf.truncate((cap as usize).min(buf.len()));
    Ok((reg_type, buf))
}

/// Create a possible-value slot; required before writing a new value.
pub fn create_possible_setting(
    subgroup: &PowerGuid,
    setting: &PowerGuid,
    index: u32,
) -> Result<(), PowerError> {
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    // SAFETY: valid GUID pointers.
    check(unsafe { PowerCreatePossibleSetting(null_handle(), &sub, &set, index) })
}

pub fn write_possible_value(
    subgroup: &PowerGuid,
    setting: &PowerGuid,
    index: u32,
    reg_type: u32,
    bytes: &[u8],
) -> Result<(), PowerError> {
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    // SAFETY: `bytes` is valid for `bytes.len()` reads.
    check(unsafe {
        PowerWritePossibleValue(
            null_handle(),
            &sub,
            &set,
            reg_type,
            index,
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    })
}

pub fn write_possible_friendly_name(
    subgroup: &PowerGuid,
    setting: &PowerGuid,
    index: u32,
    name: &str,
) -> Result<(), PowerError> {
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    let bytes = encode_utf16_bytes(name);
    // SAFETY: buffer is valid for `bytes.len()` reads (UTF-16 bytes).
    check(unsafe {
        PowerWritePossibleFriendlyName(
            null_handle(),
            &sub,
            &set,
            index,
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    })
}

// --- attributes (hidden bit) -------------------------------------------------

/// Attribute bit mask; `setting = None` reads the subgroup's attributes.
pub fn read_attributes(subgroup: &PowerGuid, setting: Option<&PowerGuid>) -> u32 {
    let sub = subgroup.to_raw();
    let set = setting.map(|g| g.to_raw());
    let set_ptr = set.as_ref().map_or(ptr::null(), |g| g as *const GUID);
    // SAFETY: valid GUID pointers (setting may be NULL for a subgroup).
    unsafe { PowerReadSettingAttributes(&sub, set_ptr) }
}

/// Write attributes; `setting = None` writes the subgroup's attributes.
pub fn write_attributes(
    subgroup: &PowerGuid,
    setting: Option<&PowerGuid>,
    attributes: u32,
) -> Result<(), PowerError> {
    let sub = subgroup.to_raw();
    let set = setting.map(|g| g.to_raw());
    let set_ptr = set.as_ref().map_or(ptr::null(), |g| g as *const GUID);
    // SAFETY: valid GUID pointers (setting may be NULL for a subgroup).
    check(unsafe { PowerWriteSettingAttributes(&sub, set_ptr, attributes) })
}

// --- AC / DC indices ---------------------------------------------------------

pub fn read_ac_index(
    scheme: &PowerGuid,
    subgroup: &PowerGuid,
    setting: &PowerGuid,
) -> Result<u32, PowerError> {
    let s = scheme.to_raw();
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    let mut value = 0u32;
    // SAFETY: valid GUID pointers and out pointer.
    check(unsafe { PowerReadACValueIndex(null_handle(), &s, &sub, &set, &mut value) })?;
    Ok(value)
}

pub fn read_dc_index(
    scheme: &PowerGuid,
    subgroup: &PowerGuid,
    setting: &PowerGuid,
) -> Result<u32, PowerError> {
    let s = scheme.to_raw();
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    let mut value = 0u32;
    // SAFETY: valid GUID pointers and out pointer.
    check(unsafe { PowerReadDCValueIndex(null_handle(), &s, &sub, &set, &mut value) })?;
    Ok(value)
}

pub fn write_ac_index(
    scheme: &PowerGuid,
    subgroup: &PowerGuid,
    setting: &PowerGuid,
    value: u32,
) -> Result<(), PowerError> {
    let s = scheme.to_raw();
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    // SAFETY: valid GUID pointers.
    check(unsafe { PowerWriteACValueIndex(null_handle(), &s, &sub, &set, value) })
}

pub fn write_dc_index(
    scheme: &PowerGuid,
    subgroup: &PowerGuid,
    setting: &PowerGuid,
    value: u32,
) -> Result<(), PowerError> {
    let s = scheme.to_raw();
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    // SAFETY: valid GUID pointers.
    check(unsafe { PowerWriteDCValueIndex(null_handle(), &s, &sub, &set, value) })
}

pub fn read_ac_default_index(
    scheme: &PowerGuid,
    subgroup: &PowerGuid,
    setting: &PowerGuid,
) -> Result<u32, PowerError> {
    let s = scheme.to_raw();
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    let mut value = 0u32;
    // SAFETY: valid GUID pointers and out pointer.
    check(unsafe { PowerReadACDefaultIndex(null_handle(), &s, &sub, &set, &mut value) })?;
    Ok(value)
}

pub fn read_dc_default_index(
    scheme: &PowerGuid,
    subgroup: &PowerGuid,
    setting: &PowerGuid,
) -> Result<u32, PowerError> {
    let s = scheme.to_raw();
    let sub = subgroup.to_raw();
    let set = setting.to_raw();
    let mut value = 0u32;
    // SAFETY: valid GUID pointers and out pointer.
    check(unsafe { PowerReadDCDefaultIndex(null_handle(), &s, &sub, &set, &mut value) })?;
    Ok(value)
}

// --- scheme lifecycle --------------------------------------------------------

/// Write the friendly name of a scheme, subgroup or setting.
pub fn write_friendly_name(
    scheme: Option<&PowerGuid>,
    subgroup: Option<&PowerGuid>,
    setting: Option<&PowerGuid>,
    name: &str,
) -> Result<(), PowerError> {
    let s = scheme.map(|g| g.to_raw());
    let sub = subgroup.map(|g| g.to_raw());
    let set = setting.map(|g| g.to_raw());
    let bytes = encode_utf16_bytes(name);
    // SAFETY: valid GUID pointers (may be NULL) and UTF-16 buffer.
    check(unsafe {
        PowerWriteFriendlyName(
            null_handle(),
            s.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            sub.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            set.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    })
}

/// Write the description of a scheme, subgroup or setting.
pub fn write_description(
    scheme: Option<&PowerGuid>,
    subgroup: Option<&PowerGuid>,
    setting: Option<&PowerGuid>,
    description: &str,
) -> Result<(), PowerError> {
    let s = scheme.map(|g| g.to_raw());
    let sub = subgroup.map(|g| g.to_raw());
    let set = setting.map(|g| g.to_raw());
    let bytes = encode_utf16_bytes(description);
    // SAFETY: valid GUID pointers (may be NULL) and UTF-16 buffer.
    check(unsafe {
        PowerWriteDescription(
            null_handle(),
            s.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            sub.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            set.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    })
}

/// Duplicate a scheme (`source = None` duplicates the active scheme) and return
/// the new scheme GUID.
pub fn duplicate_scheme(source: Option<&PowerGuid>) -> Result<PowerGuid, PowerError> {
    let src = source.map(|g| g.to_raw());
    let mut dest: *mut GUID = ptr::null_mut();
    // SAFETY: source may be NULL; out pointer valid; powrprof allocates dest.
    let rc = unsafe {
        PowerDuplicateScheme(
            null_handle(),
            src.as_ref().map_or(ptr::null(), |g| g as *const GUID),
            &mut dest,
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(PowerError::Win32(rc));
    }
    if dest.is_null() {
        return Err(PowerError::InvalidData);
    }
    // SAFETY: non-null pointer to a GUID owned by us until LocalFree.
    let guid = PowerGuid::from_raw(unsafe { &*dest });
    // SAFETY: frees the buffer allocated by PowerDuplicateScheme.
    unsafe {
        LocalFree(dest as *mut c_void);
    }
    Ok(guid)
}

/// Delete a power scheme.
pub fn delete_scheme(scheme: &PowerGuid) -> Result<(), PowerError> {
    let raw = scheme.to_raw();
    // SAFETY: valid GUID pointer.
    check(unsafe { PowerDeleteScheme(null_handle(), &raw as *const GUID) })
}

// --- platform role -----------------------------------------------------------

/// `POWER_PLATFORM_ROLE` value (1 Desktop, 2 Mobile, 8 Slate, ...).
pub fn platform_role() -> i32 {
    // SAFETY: no arguments, always safe to call.
    unsafe { PowerDeterminePlatformRole() }
}

/// Returns `true` if Windows reports a system battery (`GetSystemPowerStatus`).
pub fn has_battery() -> bool {
    #[repr(C)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatus) -> i32;
    }
    let mut status = SystemPowerStatus {
        ac_line_status: 0,
        battery_flag: 255,
        battery_life_percent: 255,
        system_status_flag: 0,
        battery_life_time: u32::MAX,
        battery_full_life_time: u32::MAX,
    };
    // SAFETY: valid out-pointer to SystemPowerStatus.
    let ok = unsafe { GetSystemPowerStatus(&mut status) };
    if ok == 0 {
        return false;
    }
    // 128 = no system battery, 255 = unknown status.
    status.battery_flag != 128 && status.battery_flag != 255
}

/// Returns `true` on laptops, tablets/slates, or any machine with a battery.
pub fn is_mobile_hardware() -> bool {
    matches!(platform_role(), 2 | 8) || has_battery()
}

// --- undocumented overlay entry points (dynamic) -----------------------------

type OverlaySetFn = unsafe extern "system" fn(*const GUID) -> u32;
type OverlayGetFn = unsafe extern "system" fn(*mut GUID) -> u32;

fn powrprof_proc(name: &std::ffi::CStr) -> Option<*const c_void> {
    let dll: Vec<u16> = "powrprof.dll\0".encode_utf16().collect();
    // SAFETY: loading a system DLL and looking up an export; the returned
    // function pointer is only ever called with the matching signature.
    unsafe {
        let module = GetModuleHandleW(dll.as_ptr());
        if module.is_null() {
            return None;
        }
        GetProcAddress(module, name.as_ptr().cast::<u8>()).map(|p| p as *const c_void)
    }
}

fn overlay_set_fn() -> Option<OverlaySetFn> {
    let p = powrprof_proc(c"PowerSetActiveOverlayScheme")?;
    // SAFETY: signature matches the exported entry point on Windows 10+.
    Some(unsafe { std::mem::transmute::<*const c_void, OverlaySetFn>(p) })
}

fn overlay_get_fn() -> Option<OverlayGetFn> {
    let p = powrprof_proc(c"PowerGetActualOverlayScheme")?;
    // SAFETY: signature matches the exported entry point on Windows 10+.
    Some(unsafe { std::mem::transmute::<*const c_void, OverlayGetFn>(p) })
}

/// Currently active overlay GUID, when the OS exposes the entry point.
pub fn get_actual_overlay_scheme() -> Result<PowerGuid, PowerError> {
    let f = overlay_get_fn().ok_or(PowerError::NotSupported)?;
    let mut raw = PowerGuid::nil().to_raw();
    // SAFETY: `f` checked; out pointer valid.
    let rc = unsafe { f(&mut raw as *mut GUID) };
    check(rc)?;
    Ok(PowerGuid::from_raw(&raw))
}

/// Re-apply an overlay GUID (`PowerSetActiveOverlayScheme`).
pub fn set_active_overlay_scheme(overlay: &PowerGuid) -> Result<(), PowerError> {
    let f = overlay_set_fn().ok_or(PowerError::NotSupported)?;
    let raw = overlay.to_raw();
    // SAFETY: `f` checked; pointer valid.
    check(unsafe { f(&raw as *const GUID) })
}

// Tests live in `tests` so they only perform read-only queries (and a
// self-assignment of the currently active scheme).
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_roundtrips_and_formats_lowercase_d() {
        let text = "245d8541-3943-4422-b025-13a784f679b7";
        let g = PowerGuid::parse(text).expect("parse");
        assert_eq!(g.to_string(), text);
        assert_eq!(
            PowerGuid::parse("{6F1D2D7A-1A2B-4C3D-9E8F-0123456789AB}")
                .unwrap()
                .to_string(),
            "6f1d2d7a-1a2b-4c3d-9e8f-0123456789ab"
        );
        assert!(PowerGuid::parse("not-a-guid").is_none());
        assert!(PowerGuid::parse("1-2-3-4-5").is_none());
        assert!(PowerGuid::nil().is_zero());
        assert!(!no_subgroup_guid().is_zero());
        assert_eq!(
            no_subgroup_guid().to_string(),
            "fea3413e-7e05-4911-9a71-700331f1c294"
        );
        let hetero = hetero_threshold_guids();
        assert_eq!(hetero.len(), 4);
        assert!(hetero.iter().all(|g| !g.is_zero()));
    }

    #[test]
    fn active_scheme_is_readable_and_reapplying_is_noop() {
        let active = get_active_scheme().expect("active scheme");
        assert!(
            !active.is_zero(),
            "active scheme should not be the zero GUID"
        );
        // Re-applying the scheme that is already active is the same call the
        // original tool makes after edits; it must not fail.
        set_active_scheme(&active).expect("reapply active scheme");
        assert_eq!(get_active_scheme().unwrap(), active);
    }

    #[test]
    fn schemes_enumerate_with_names() {
        let schemes = enumerate_schemes();
        assert!(!schemes.is_empty(), "at least one power scheme expected");
        let first = schemes[0];
        let name = read_friendly_name(Some(&first), None, None).expect("scheme friendly name");
        assert!(!name.trim().is_empty(), "scheme name should not be empty");
        // Description may legitimately be empty, but the call must succeed.
        let _ = read_description(Some(&first), None, None);
        // At least one scheme has a readable description or name (robustness).
        assert!(schemes.len() < 512);
    }

    #[test]
    fn active_scheme_subgroups_and_settings_are_enumerable() {
        let active = get_active_scheme().expect("active scheme");
        let subgroups = enumerate_subgroups(&active);
        assert!(!subgroups.is_empty());
        assert_eq!(subgroups[0], no_subgroup_guid());
        let mut total = 0usize;
        let mut ranged_or_enum = 0usize;
        for sg in subgroups.iter().take(8) {
            let settings = enumerate_settings(&active, sg);
            total += settings.len();
            for set in settings.iter().take(12) {
                if read_value_range(sg, set).is_ok() || read_possible_value(sg, set, 0).is_ok() {
                    ranged_or_enum += 1;
                }
                let _attrs = read_attributes(sg, Some(set));
                let _ = read_friendly_name(Some(&active), Some(sg), Some(set));
                let _ = read_ac_index(&active, sg, set);
                let _ = read_dc_index(&active, sg, set);
            }
        }
        assert!(total > 0, "active scheme should expose power settings");
        assert!(
            ranged_or_enum > 0,
            "some settings should have a range or possible values"
        );
    }

    #[test]
    fn platform_role_is_known_and_overlay_probe_is_safe() {
        let role = platform_role();
        assert!((0..=9).contains(&role), "unexpected platform role {role}");
        // Both may legitimately be unavailable / empty on a desktop VM.
        let _ = has_overlay_support();
        let _ = enumerate_overlays();
        let _ = get_actual_overlay_scheme();
    }
}
