//! Safe wrappers around the Win32 registry API.
//!
//! M2 needs to *read* installed-program entries from HKLM/HKCU (both 64-bit
//! and WOW6432Node views), *export* keys to `.reg` text for backups, and
//! *delete* keys/values when the user explicitly cleans leftovers. No policy
//! decisions live here; the caller decides what to touch.
//!
//! Everything is `unsafe`-free at the API boundary: handles are RAII-owned by
//! [`RegKey`], strings are converted to NUL-terminated UTF-16 internally.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;

use windows_sys::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, FILETIME,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, HKEY_USERS, KEY_CREATE_SUB_KEY,
    KEY_ENUMERATE_SUB_KEYS, KEY_READ, KEY_SET_VALUE, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_BINARY,
    REG_DWORD, REG_EXPAND_SZ, REG_MULTI_SZ, REG_NONE, REG_OPTION_NON_VOLATILE, REG_QWORD, REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteKeyExW, RegDeleteValueW, RegEnumKeyExW, RegEnumValueW,
    RegOpenKeyExW, RegQueryInfoKeyW, RegQueryValueExW, RegSetValueExW,
};

use crate::WinError;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn wide_opt(s: &str) -> Vec<u16> {
    // An empty value name means "the default value" and must be passed as a
    // pointer to an empty NUL-terminated string (not NULL, which is invalid).
    if s.is_empty() { vec![0] } else { wide(s) }
}

fn check(code: u32) -> Result<(), WinError> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(WinError(code))
    }
}

fn decode_utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

fn encode_utf16_units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn units_to_bytes(units: &[u16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(units.len() * 2);
    for u in units {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

/// Registry hive roots we support.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegRoot {
    ClassesRoot,
    CurrentUser,
    LocalMachine,
    Users,
}

impl RegRoot {
    pub const ALL: [RegRoot; 4] = [
        RegRoot::ClassesRoot,
        RegRoot::CurrentUser,
        RegRoot::LocalMachine,
        RegRoot::Users,
    ];

    pub fn raw(self) -> HKEY {
        match self {
            RegRoot::ClassesRoot => HKEY_CLASSES_ROOT,
            RegRoot::CurrentUser => HKEY_CURRENT_USER,
            RegRoot::LocalMachine => HKEY_LOCAL_MACHINE,
            RegRoot::Users => HKEY_USERS,
        }
    }

    /// Full registry path prefix, e.g. `HKEY_CURRENT_USER`.
    pub fn name(self) -> &'static str {
        match self {
            RegRoot::ClassesRoot => "HKEY_CLASSES_ROOT",
            RegRoot::CurrentUser => "HKEY_CURRENT_USER",
            RegRoot::LocalMachine => "HKEY_LOCAL_MACHINE",
            RegRoot::Users => "HKEY_USERS",
        }
    }

    /// Abbreviated name used in `.reg` exports, e.g. `HKCU`.
    pub fn short_name(self) -> &'static str {
        match self {
            RegRoot::ClassesRoot => "HKCR",
            RegRoot::CurrentUser => "HKCU",
            RegRoot::LocalMachine => "HKLM",
            RegRoot::Users => "HKU",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let up = s.trim().trim_end_matches('\\').to_ascii_uppercase();
        match up.as_str() {
            "HKCR" | "HKEY_CLASSES_ROOT" => Some(RegRoot::ClassesRoot),
            "HKCU" | "HKEY_CURRENT_USER" => Some(RegRoot::CurrentUser),
            "HKLM" | "HKEY_LOCAL_MACHINE" => Some(RegRoot::LocalMachine),
            "HKU" | "HKEY_USERS" => Some(RegRoot::Users),
            _ => None,
        }
    }
}

/// Which registry view to use. `Native` is the view of the calling process.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RegView {
    #[default]
    Native,
    /// Force the 64-bit view (`KEY_WOW64_64KEY`).
    View64,
    /// Force the 32-bit view (`KEY_WOW64_32KEY`, i.e. WOW6432Node).
    View32,
}

impl RegView {
    fn wow(self) -> u32 {
        match self {
            RegView::Native => 0,
            RegView::View64 => KEY_WOW64_64KEY,
            RegView::View32 => KEY_WOW64_32KEY,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RegView::View32 => "32 位",
            _ => "64 位",
        }
    }
}

/// One registry value payload, tagged by its type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegData {
    String(String),
    ExpandString(String),
    MultiString(Vec<String>),
    Dword(u32),
    Qword(u64),
    Binary(Vec<u8>),
    /// Any other type: `(type code, raw bytes)`.
    Other(u32, Vec<u8>),
}

impl RegData {
    pub fn kind_label(&self) -> &'static str {
        match self {
            RegData::String(_) => "REG_SZ",
            RegData::ExpandString(_) => "REG_EXPAND_SZ",
            RegData::MultiString(_) => "REG_MULTI_SZ",
            RegData::Dword(_) => "REG_DWORD",
            RegData::Qword(_) => "REG_QWORD",
            RegData::Binary(_) => "REG_BINARY",
            RegData::Other(_, _) => "REG_OTHER",
        }
    }

    pub fn type_code(&self) -> u32 {
        match self {
            RegData::String(_) => REG_SZ,
            RegData::ExpandString(_) => REG_EXPAND_SZ,
            RegData::MultiString(_) => REG_MULTI_SZ,
            RegData::Dword(_) => REG_DWORD,
            RegData::Qword(_) => REG_QWORD,
            RegData::Binary(_) => REG_BINARY,
            RegData::Other(ty, _) => *ty,
        }
    }

    /// String view of `REG_SZ` / `REG_EXPAND_SZ`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            RegData::String(s) | RegData::ExpandString(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_u32(&self) -> Option<u32> {
        match self {
            RegData::Dword(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            RegData::Qword(v) => Some(*v),
            RegData::Dword(v) => Some(u64::from(*v)),
            _ => None,
        }
    }

    /// Raw little-endian bytes as stored in the hive.
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            RegData::String(s) | RegData::ExpandString(s) => {
                let mut units = encode_utf16_units(s);
                units.push(0);
                units_to_bytes(&units)
            }
            RegData::MultiString(list) => {
                let mut units = Vec::new();
                for s in list {
                    units.extend(s.encode_utf16());
                    units.push(0);
                }
                units.push(0);
                units_to_bytes(&units)
            }
            RegData::Dword(v) => v.to_le_bytes().to_vec(),
            RegData::Qword(v) => v.to_le_bytes().to_vec(),
            RegData::Binary(b) | RegData::Other(_, b) => b.clone(),
        }
    }

    fn from_raw(ty: u32, bytes: &[u8]) -> Self {
        match ty {
            REG_SZ => RegData::String(decode_utf16(bytes)),
            REG_EXPAND_SZ => RegData::ExpandString(decode_utf16(bytes)),
            REG_DWORD => RegData::Dword(
                bytes
                    .get(..4)
                    .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                    .unwrap_or(0),
            ),
            REG_QWORD => RegData::Qword(
                bytes
                    .get(..8)
                    .map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
                    .unwrap_or(0),
            ),
            REG_MULTI_SZ => {
                let mut out = Vec::new();
                let mut cur: Vec<u16> = Vec::new();
                for chunk in bytes.as_chunks::<2>().0 {
                    let u = u16::from_le_bytes(*chunk);
                    if u == 0 {
                        if cur.is_empty() {
                            break;
                        }
                        out.push(String::from_utf16_lossy(&cur));
                        cur.clear();
                    } else {
                        cur.push(u);
                    }
                }
                RegData::MultiString(out)
            }
            REG_BINARY | REG_NONE => RegData::Binary(bytes.to_vec()),
            other => RegData::Other(other, bytes.to_vec()),
        }
    }

    /// Human readable rendering for detail panes (`REG_SZ` text, `0x…` hex).
    pub fn display(&self) -> String {
        match self {
            RegData::String(s) | RegData::ExpandString(s) => s.clone(),
            RegData::MultiString(list) => list.join("\\0"),
            RegData::Dword(v) => format!("0x{v:08x} ({v})"),
            RegData::Qword(v) => format!("0x{v:016x} ({v})"),
            RegData::Binary(b) => {
                let head: Vec<String> = b.iter().take(24).map(|x| format!("{x:02x}")).collect();
                if b.len() > 24 {
                    format!("{} … ({} 字节)", head.join(" "), b.len())
                } else {
                    format!("{} ({} 字节)", head.join(" "), b.len())
                }
            }
            RegData::Other(ty, b) => format!("[类型 {} / {} 字节]", ty, b.len()),
        }
    }
}

/// A named value (name = `""` is the key's default value).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegValue {
    pub name: String,
    pub data: RegData,
}

/// An open registry key handle. Closes itself on drop.
pub struct RegKey {
    handle: HKEY,
    view: RegView,
}

// SAFETY: a registry handle may be used from any thread (the Win32 API is
// thread-safe for key handles); ownership is unique to this value.
unsafe impl Send for RegKey {}

impl Drop for RegKey {
    fn drop(&mut self) {
        // SAFETY: `handle` was returned by a successful open/create call and is
        // owned exclusively by this value.
        unsafe {
            RegCloseKey(self.handle);
        }
    }
}

impl RegKey {
    /// Open an existing key with read access.
    pub fn open_read(root: RegRoot, subkey: &str, view: RegView) -> Result<Self, WinError> {
        open_raw(root, subkey, view, KEY_READ)
    }

    /// Create (or open) a key with read/write access.
    pub fn create(root: RegRoot, subkey: &str, view: RegView) -> Result<Self, WinError> {
        let wsub = wide(subkey);
        let mut handle: HKEY = ptr::null_mut();
        // SAFETY: `wsub` is NUL-terminated; `handle` is a valid out-pointer.
        let rc = unsafe {
            RegCreateKeyExW(
                root.raw(),
                wsub.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                (KEY_READ | KEY_SET_VALUE | KEY_CREATE_SUB_KEY | KEY_ENUMERATE_SUB_KEYS)
                    | view.wow(),
                ptr::null(),
                &mut handle,
                ptr::null_mut(),
            )
        };
        check(rc)?;
        Ok(Self { handle, view })
    }

    /// Open a subkey relative to this key (read access, same view).
    pub fn open_subkey(&self, name: &str) -> Result<Self, WinError> {
        let wname = wide(name);
        let mut handle: HKEY = ptr::null_mut();
        // SAFETY: both handles/strings are valid for the duration of the call.
        let rc = unsafe {
            RegOpenKeyExW(
                self.handle,
                wname.as_ptr(),
                0,
                KEY_READ | self.view.wow(),
                &mut handle,
            )
        };
        check(rc)?;
        Ok(Self {
            handle,
            view: self.view,
        })
    }

    /// Create a subkey relative to this key.
    pub fn create_subkey(&self, name: &str) -> Result<Self, WinError> {
        let wname = wide(name);
        let mut handle: HKEY = ptr::null_mut();
        // SAFETY: valid parent handle, NUL-terminated name, valid out-pointer.
        let rc = unsafe {
            RegCreateKeyExW(
                self.handle,
                wname.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                (KEY_READ | KEY_SET_VALUE | KEY_ENUMERATE_SUB_KEYS | KEY_CREATE_SUB_KEY)
                    | self.view.wow(),
                ptr::null(),
                &mut handle,
                ptr::null_mut(),
            )
        };
        check(rc)?;
        Ok(Self {
            handle,
            view: self.view,
        })
    }

    /// Names of all direct subkeys (in registry order).
    pub fn enum_subkeys(&self) -> Result<Vec<String>, WinError> {
        let mut out = Vec::new();
        let mut index = 0u32;
        loop {
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            // SAFETY: buffer and length are consistent; other out-pointers are
            // optional and passed as null.
            let rc = unsafe {
                RegEnumKeyExW(
                    self.handle,
                    index,
                    buf.as_mut_ptr(),
                    &mut len,
                    ptr::null(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                )
            };
            match rc {
                ERROR_SUCCESS => {
                    out.push(String::from_utf16_lossy(&buf[..len as usize]));
                    index += 1;
                }
                ERROR_NO_MORE_ITEMS => break,
                ERROR_MORE_DATA => {
                    // Key name longer than 512 UTF-16 units: retry with the
                    // reported size. (Windows limits key names to 255 chars,
                    // so this is theoretical, but cheap to handle.)
                    let mut big = vec![0u16; len as usize + 1];
                    let mut big_len = big.len() as u32;
                    // SAFETY: same as above with a correctly sized buffer.
                    let rc2 = unsafe {
                        RegEnumKeyExW(
                            self.handle,
                            index,
                            big.as_mut_ptr(),
                            &mut big_len,
                            ptr::null(),
                            ptr::null_mut(),
                            ptr::null_mut(),
                            ptr::null_mut(),
                        )
                    };
                    if rc2 != ERROR_SUCCESS {
                        return Err(WinError(rc2));
                    }
                    out.push(String::from_utf16_lossy(&big[..big_len as usize]));
                    index += 1;
                }
                other => return Err(WinError(other)),
            }
        }
        Ok(out)
    }

    /// All values (including the default value, whose name is `""`).
    pub fn enum_values(&self) -> Result<Vec<RegValue>, WinError> {
        let mut out = Vec::new();
        let mut index = 0u32;
        loop {
            let mut name = vec![0u16; 16_384];
            let mut data = vec![0u8; 65_536];
            let mut ty = 0u32;
            let mut size: u32;
            let mut name_len: u32;
            // Retry with a bigger data buffer when a value exceeds 64 KiB.
            let (name_len_final, ty_final, size_final) = loop {
                name_len = name.len() as u32;
                size = data.len() as u32;
                // SAFETY: name/data buffers and their byte/unit lengths are
                // consistent and writable for the duration of the call.
                let rc = unsafe {
                    RegEnumValueW(
                        self.handle,
                        index,
                        name.as_mut_ptr(),
                        &mut name_len,
                        ptr::null(),
                        &mut ty,
                        data.as_mut_ptr(),
                        &mut size,
                    )
                };
                match rc {
                    ERROR_SUCCESS => break (name_len, ty, size),
                    ERROR_MORE_DATA => {
                        let want = size as usize;
                        if want <= data.len() {
                            // No progress information: give up on this value.
                            return Err(WinError(rc));
                        }
                        data.resize(want, 0);
                    }
                    ERROR_NO_MORE_ITEMS => return Ok(out),
                    other => return Err(WinError(other)),
                }
            };
            data.truncate(size_final as usize);
            out.push(RegValue {
                name: String::from_utf16_lossy(&name[..name_len_final as usize]),
                data: RegData::from_raw(ty_final, &data),
            });
            index += 1;
        }
    }

    /// Read one value; `Ok(None)` when the value does not exist.
    pub fn get_value(&self, name: &str) -> Result<Option<RegData>, WinError> {
        let wname = wide_opt(name);
        let mut ty = 0u32;
        let mut size = 0u32;
        // SAFETY: size query with null data pointer.
        let rc = unsafe {
            RegQueryValueExW(
                self.handle,
                wname.as_ptr(),
                ptr::null(),
                &mut ty,
                ptr::null_mut(),
                &mut size,
            )
        };
        if rc == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if rc != ERROR_SUCCESS && rc != ERROR_MORE_DATA {
            return Err(WinError(rc));
        }
        let mut data = vec![0u8; size as usize];
        let mut size2 = size;
        // SAFETY: data buffer has size2 bytes.
        let rc2 = unsafe {
            RegQueryValueExW(
                self.handle,
                wname.as_ptr(),
                ptr::null(),
                &mut ty,
                data.as_mut_ptr(),
                &mut size2,
            )
        };
        if rc2 == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if rc2 != ERROR_SUCCESS {
            return Err(WinError(rc2));
        }
        data.truncate(size2 as usize);
        Ok(Some(RegData::from_raw(ty, &data)))
    }

    pub fn get_string(&self, name: &str) -> Option<String> {
        match self.get_value(name) {
            Ok(Some(RegData::String(s) | RegData::ExpandString(s))) => Some(s),
            _ => None,
        }
    }

    pub fn get_u32(&self, name: &str) -> Option<u32> {
        match self.get_value(name) {
            Ok(Some(RegData::Dword(v))) => Some(v),
            _ => None,
        }
    }

    /// The key's default value as a string.
    pub fn get_default(&self) -> Option<String> {
        self.get_string("")
    }

    /// Write a value (creates or overwrites).
    pub fn set_value(&self, name: &str, data: &RegData) -> Result<(), WinError> {
        let wname = wide_opt(name);
        let bytes = data.to_bytes();
        // SAFETY: `bytes` is valid for its length; empty slices pass a dangling
        // but non-null pointer with length 0, which the API allows.
        let rc = unsafe {
            RegSetValueExW(
                self.handle,
                wname.as_ptr(),
                0,
                data.type_code(),
                bytes.as_ptr(),
                bytes.len() as u32,
            )
        };
        check(rc)
    }

    pub fn set_string(&self, name: &str, value: &str) -> Result<(), WinError> {
        self.set_value(name, &RegData::String(value.to_string()))
    }

    pub fn set_u32(&self, name: &str, value: u32) -> Result<(), WinError> {
        self.set_value(name, &RegData::Dword(value))
    }

    pub fn delete_value(&self, name: &str) -> Result<(), WinError> {
        let wname = wide_opt(name);
        // SAFETY: valid handle and NUL-terminated name.
        let rc = unsafe { RegDeleteValueW(self.handle, wname.as_ptr()) };
        check(rc)
    }

    /// Delete one direct subkey (and its subtree) in this key's view.
    pub fn delete_subkey_tree(&self, name: &str) -> Result<(), WinError> {
        delete_child_tree(self.handle, name, self.view)
    }

    /// Last write time of this key as a Windows FILETIME (100 ns since 1601).
    pub fn last_write_time(&self) -> Result<u64, WinError> {
        let mut ft = FILETIME::default();
        // SAFETY: all optional out-pointers are null; `ft` is a valid pointer.
        let rc = unsafe {
            RegQueryInfoKeyW(
                self.handle,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                &mut ft,
            )
        };
        check(rc)?;
        Ok((u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime))
    }
}

fn open_raw(root: RegRoot, subkey: &str, view: RegView, access: u32) -> Result<RegKey, WinError> {
    let wsub = wide(subkey);
    let mut handle: HKEY = ptr::null_mut();
    // SAFETY: NUL-terminated subkey, valid out-pointer.
    let rc = unsafe {
        RegOpenKeyExW(
            root.raw(),
            wsub.as_ptr(),
            0,
            access | view.wow(),
            &mut handle,
        )
    };
    check(rc)?;
    Ok(RegKey { handle, view })
}

fn delete_child_tree(parent: HKEY, name: &str, view: RegView) -> Result<(), WinError> {
    let wname = wide(name);
    // Fast path: an empty key (or a key whose subkeys have no open handles on
    // modern Windows) is removed by a single call.
    // SAFETY: valid parent handle and NUL-terminated name.
    let rc = unsafe { RegDeleteKeyExW(parent, wname.as_ptr(), view.wow(), 0) };
    if rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    // Open the child to enumerate and remove its subkeys recursively.
    let mut child: HKEY = ptr::null_mut();
    // SAFETY: valid parent handle and NUL-terminated name.
    let open_rc =
        unsafe { RegOpenKeyExW(parent, wname.as_ptr(), 0, KEY_READ | view.wow(), &mut child) };
    if open_rc == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    if open_rc != ERROR_SUCCESS {
        return Err(WinError(open_rc));
    }
    let key = RegKey {
        handle: child,
        view,
    };
    let subs = key.enum_subkeys()?;
    for sub in subs {
        delete_child_tree(child, &sub, view)?;
    }
    drop(key);
    // SAFETY: the subtree is empty now; retry the delete.
    let rc2 = unsafe { RegDeleteKeyExW(parent, wname.as_ptr(), view.wow(), 0) };
    if rc2 == ERROR_SUCCESS || rc2 == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(WinError(rc2))
    }
}

// ---------------------------------------------------------------------------
// Convenience functions (open → act → close)
// ---------------------------------------------------------------------------

/// Full path string `HKEY_CURRENT_USER\Software\...` (no trailing slash).
pub fn full_key_path(root: RegRoot, subkey: &str) -> String {
    let sub = subkey.trim_matches('\\');
    if sub.is_empty() {
        root.name().to_string()
    } else {
        format!("{}\\{}", root.name(), sub)
    }
}

/// Split a full key path such as `HKCU\Software\Foo` into root + subkey.
pub fn split_full_key(full: &str) -> Option<(RegRoot, String)> {
    let trimmed = full.trim().trim_matches('"');
    let mut parts = trimmed.splitn(2, '\\');
    let root = RegRoot::parse(parts.next()?)?;
    let sub = parts.next().unwrap_or("").trim_matches('\\').to_string();
    Some((root, sub))
}

/// Does the key exist in the given view?
pub fn key_exists(root: RegRoot, subkey: &str, view: RegView) -> bool {
    RegKey::open_read(root, subkey, view).is_ok()
}

/// Read one value; `None` if the key or value is missing.
pub fn read_value(root: RegRoot, subkey: &str, name: &str, view: RegView) -> Option<RegData> {
    let key = RegKey::open_read(root, subkey, view).ok()?;
    key.get_value(name).ok().flatten()
}

/// Read one value while distinguishing "missing" from a real access error.
/// `Ok(None)` means the key or value does not exist; access-denied and other
/// failures are returned instead of being silently treated as a default.
pub fn try_read_value(
    root: RegRoot,
    subkey: &str,
    name: &str,
    view: RegView,
) -> Result<Option<RegData>, WinError> {
    let key = match RegKey::open_read(root, subkey, view) {
        Ok(key) => key,
        Err(err) if err.0 == 2 => return Ok(None),
        Err(err) => return Err(err),
    };
    key.get_value(name)
}

pub fn read_string(root: RegRoot, subkey: &str, name: &str, view: RegView) -> Option<String> {
    match read_value(root, subkey, name, view)? {
        RegData::String(s) | RegData::ExpandString(s) => Some(s),
        _ => None,
    }
}

pub fn read_u32(root: RegRoot, subkey: &str, name: &str, view: RegView) -> Option<u32> {
    match read_value(root, subkey, name, view)? {
        RegData::Dword(v) => Some(v),
        _ => None,
    }
}

/// Last write time of a key as a FILETIME (0 when missing).
pub fn key_last_write_time(root: RegRoot, subkey: &str, view: RegView) -> Option<u64> {
    let key = RegKey::open_read(root, subkey, view).ok()?;
    key.last_write_time().ok()
}

/// Create `subkey` (and parents) and write a string value.
pub fn write_string(
    root: RegRoot,
    subkey: &str,
    name: &str,
    value: &str,
    view: RegView,
) -> Result<(), WinError> {
    let key = RegKey::create(root, subkey, view)?;
    key.set_string(name, value)
}

pub fn write_u32(
    root: RegRoot,
    subkey: &str,
    name: &str,
    value: u32,
    view: RegView,
) -> Result<(), WinError> {
    let key = RegKey::create(root, subkey, view)?;
    key.set_u32(name, value)
}

/// Delete one value; missing key/value is treated as success.
pub fn delete_value(
    root: RegRoot,
    subkey: &str,
    name: &str,
    view: RegView,
) -> Result<(), WinError> {
    let key = match RegKey::open_raw_rw(root, subkey, view) {
        Ok(k) => k,
        Err(e) if e.0 == ERROR_FILE_NOT_FOUND => return Ok(()),
        Err(e) => return Err(e),
    };
    match key.delete_value(name) {
        Ok(()) => Ok(()),
        Err(e) if e.0 == ERROR_FILE_NOT_FOUND => Ok(()),
        Err(e) => Err(e),
    }
}

/// Rename a registry subkey (`old_subkey` -> `new_leaf_name` under the same parent).
/// Missing `old_subkey` returns `ERROR_FILE_NOT_FOUND`.
pub fn rename_key(
    root: RegRoot,
    old_subkey: &str,
    new_leaf_name: &str,
    view: RegView,
) -> Result<(), WinError> {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegRenameKey(
            hkey: HKEY,
            lp_sub_key_name: *const u16,
            lp_new_key_name: *const u16,
        ) -> u32;
    }
    let trimmed = old_subkey.trim_matches('\\');
    if trimmed.is_empty() || new_leaf_name.is_empty() {
        return Err(WinError(87));
    }
    let (parent, old_leaf) = match trimmed.rsplit_once('\\') {
        Some((p, l)) => (p, l),
        None => ("", trimmed),
    };
    let parent_key = if parent.is_empty() {
        None
    } else {
        Some(open_raw(
            root,
            parent,
            view,
            KEY_READ | KEY_SET_VALUE | KEY_CREATE_SUB_KEY,
        )?)
    };
    let h_parent = parent_key
        .as_ref()
        .map(|k| k.handle)
        .unwrap_or_else(|| root.raw());
    let w_old = wide(old_leaf);
    let w_new = wide(new_leaf_name);
    // SAFETY: valid HKEY and NUL-terminated UTF-16 strings.
    let rc = unsafe { RegRenameKey(h_parent, w_old.as_ptr(), w_new.as_ptr()) };
    check(rc)
}

/// Move (rename) a single registry value within `subkey`: reads `old_name`,
/// writes `new_name` with the exact same data/type, and deletes `old_name`.
pub fn move_value(
    root: RegRoot,
    subkey: &str,
    old_name: &str,
    new_name: &str,
    view: RegView,
) -> Result<(), WinError> {
    let Some(data) = try_read_value(root, subkey, old_name, view)? else {
        return Err(WinError(ERROR_FILE_NOT_FOUND));
    };
    let key = RegKey::open_raw_rw(root, subkey, view)?;
    key.set_value(new_name, &data)?;
    key.delete_value(old_name)
}

/// Non-destructive check: returns `true` only if the current process can open
/// `subkey` and every nested subkey with `DELETE | KEY_READ` access. Used by
/// the registry cleaner to skip TrustedInstaller / ACL-protected Windows keys
/// at scan time instead of failing with `ERROR_ACCESS_DENIED` (5) during cleanup.
pub fn can_delete_key_tree(root: RegRoot, subkey: &str, view: RegView) -> bool {
    const ACCESS_DELETE: u32 = 0x0001_0000;
    fn check_tree(parent: HKEY, name: &str, view: RegView, depth: usize) -> bool {
        if depth > 16 {
            return false;
        }
        let wname = wide(name);
        let mut handle: HKEY = ptr::null_mut();
        // SAFETY: valid parent HKEY and NUL-terminated UTF-16 subkey name.
        let rc = unsafe {
            RegOpenKeyExW(
                parent,
                wname.as_ptr(),
                0,
                KEY_READ | ACCESS_DELETE | view.wow(),
                &mut handle,
            )
        };
        if rc != ERROR_SUCCESS {
            return false;
        }
        let key = RegKey { handle, view };
        let Ok(subs) = key.enum_subkeys() else {
            return false;
        };
        for sub in subs {
            if !check_tree(handle, &sub, view, depth + 1) {
                return false;
            }
        }
        true
    }
    let trimmed = subkey.trim_matches('\\');
    if trimmed.is_empty() {
        return false;
    }
    check_tree(root.raw(), trimmed, view, 0)
}

/// Non-destructive check: returns `true` only if the current process can open
/// `subkey` with `KEY_SET_VALUE` access (required to delete or modify a value).
pub fn can_write_value(root: RegRoot, subkey: &str, view: RegView) -> bool {
    let trimmed = subkey.trim_matches('\\');
    if trimmed.is_empty() {
        return false;
    }
    open_raw(root, trimmed, view, KEY_SET_VALUE).is_ok()
}

/// Delete a key and its whole subtree (missing key is success).
pub fn delete_key_tree(root: RegRoot, subkey: &str, view: RegView) -> Result<(), WinError> {
    let trimmed = subkey.trim_matches('\\');
    if trimmed.is_empty() {
        return Err(WinError(87));
    }
    // Split into parent path + leaf so we can use RegDeleteKeyExW on the leaf.
    let (parent, leaf) = match trimmed.rsplit_once('\\') {
        Some((p, l)) => (p.to_string(), l.to_string()),
        None => (String::new(), trimmed.to_string()),
    };
    let mut parent_handle = root.raw();
    let mut _parent_guard: Option<RegKey> = None;
    if !parent.is_empty() {
        let guard = match open_raw(root, &parent, view, KEY_READ) {
            Ok(k) => k,
            Err(e) if e.0 == ERROR_FILE_NOT_FOUND => return Ok(()),
            Err(e) => return Err(e),
        };
        parent_handle = guard.handle;
        _parent_guard = Some(guard);
    }
    match delete_child_tree(parent_handle, &leaf, view) {
        Ok(()) => Ok(()),
        Err(e) if e.0 == ERROR_FILE_NOT_FOUND => Ok(()),
        Err(e) => Err(e),
    }
}

impl RegKey {
    /// Open with KEY_READ | KEY_SET_VALUE rights (needed to delete values).
    fn open_raw_rw(root: RegRoot, subkey: &str, view: RegView) -> Result<Self, WinError> {
        let wsub = wide(subkey);
        let mut handle: HKEY = ptr::null_mut();
        // SAFETY: NUL-terminated subkey and valid out-pointer.
        let rc = unsafe {
            RegOpenKeyExW(
                root.raw(),
                wsub.as_ptr(),
                0,
                KEY_READ | KEY_SET_VALUE | view.wow(),
                &mut handle,
            )
        };
        check(rc)?;
        Ok(Self { handle, view })
    }
}

// ---------------------------------------------------------------------------
// `.reg` export
// ---------------------------------------------------------------------------

fn reg_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn hex_list(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn value_line(v: &RegValue) -> String {
    let name = if v.name.is_empty() {
        "@".to_string()
    } else {
        reg_quote(&v.name)
    };
    let rhs = match &v.data {
        RegData::String(s) => {
            if s.chars().any(|c| (c as u32) < 0x20) {
                format!("hex(1):{}", hex_list(&v.data.to_bytes()))
            } else {
                reg_quote(s)
            }
        }
        RegData::ExpandString(_) => format!("hex(2):{}", hex_list(&v.data.to_bytes())),
        RegData::MultiString(_) => format!("hex(7):{}", hex_list(&v.data.to_bytes())),
        RegData::Dword(d) => format!("dword:{d:08x}"),
        RegData::Qword(_) => format!("hex(b):{}", hex_list(&v.data.to_bytes())),
        RegData::Binary(b) => format!("hex:{}", hex_list(b)),
        RegData::Other(ty, b) => format!("hex({ty:x}):{}", hex_list(b)),
    };
    format!("{name}={rhs}\r\n")
}

fn export_into(out: &mut String, key: &RegKey, full_path: &str) -> Result<(), WinError> {
    out.push_str(&format!("[{full_path}]\r\n"));
    for v in key.enum_values()? {
        out.push_str(&value_line(&v));
    }
    out.push_str("\r\n");
    for sub in key.enum_subkeys()? {
        if let Ok(child) = key.open_subkey(&sub) {
            export_into(out, &child, &format!("{full_path}\\{sub}"))?;
        }
    }
    Ok(())
}

/// Export a key (and its subtree) as `.reg` text (UTF-16 content, CRLF lines).
pub fn export_key_text(root: RegRoot, subkey: &str, view: RegView) -> Result<String, WinError> {
    let key = RegKey::open_read(root, subkey, view)?;
    let mut out = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
    export_into(&mut out, &key, &full_key_path(root, subkey))?;
    Ok(out)
}

/// Encode text as UTF-16 LE with a BOM (the encoding `regedit /S` expects).
pub fn encode_reg_file(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    bytes
}

/// Write a `.reg` export (UTF-16 LE + BOM) to disk.
pub fn export_key_file(
    root: RegRoot,
    subkey: &str,
    view: RegView,
    path: &std::path::Path,
) -> Result<(), WinError> {
    let text = export_key_text(root, subkey, view)?;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path, encode_reg_file(&text))
        .map_err(|e| WinError(e.raw_os_error().unwrap_or(1) as u32))
}

/// Render a single original value as a UTF-16LE `.reg` recovery snapshot.
/// `data = None` records that the value was absent before the change.
pub fn single_value_reg_file(
    root: RegRoot,
    subkey: &str,
    name: &str,
    data: Option<&RegData>,
) -> Vec<u8> {
    let mut text = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
    match data {
        Some(data) => {
            text.push_str(&format!("[{}]\r\n", full_key_path(root, subkey)));
            text.push_str(&value_line(&RegValue {
                name: name.to_string(),
                data: data.clone(),
            }));
            text.push_str("\r\n");
        }
        None => {
            text.push_str(&format!(
                "; Original value was absent: {} :: {}\r\n",
                full_key_path(root, subkey),
                if name.is_empty() { "(default)" } else { name }
            ));
        }
    }
    encode_reg_file(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestTree {
        root: RegRoot,
        path: String,
    }

    impl TestTree {
        fn new(tag: &str) -> Self {
            let path = format!(
                "Software\\WinAtelierTest\\{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            );
            let _ = delete_key_tree(RegRoot::CurrentUser, &path, RegView::View64);
            Self {
                root: RegRoot::CurrentUser,
                path,
            }
        }
    }

    impl Drop for TestTree {
        fn drop(&mut self) {
            let _ = delete_key_tree(self.root, &self.path, RegView::View64);
        }
    }

    #[test]
    fn roundtrip_values_enum_and_delete() {
        let tree = TestTree::new("reg-roundtrip");
        let key = RegKey::create(RegRoot::CurrentUser, &tree.path, RegView::View64).unwrap();

        key.set_value("", &RegData::String("base".into())).unwrap();
        key.set_string("Str", "hello 世界").unwrap();
        key.set_value(
            "Exp",
            &RegData::ExpandString("%SystemRoot%\\notepad.exe".into()),
        )
        .unwrap();
        key.set_u32("Dword", 42).unwrap();
        key.set_value("Qword", &RegData::Qword(0x0102_0304_0506_0708))
            .unwrap();
        key.set_value(
            "Multi",
            &RegData::MultiString(vec!["one".into(), "two".into()]),
        )
        .unwrap();
        key.set_value("Bin", &RegData::Binary(vec![1, 2, 255]))
            .unwrap();

        assert_eq!(key.get_default().as_deref(), Some("base"));
        assert_eq!(key.get_string("Str").as_deref(), Some("hello 世界"));
        assert_eq!(
            key.get_string("Exp").as_deref(),
            Some("%SystemRoot%\\notepad.exe")
        );
        assert_eq!(key.get_u32("Dword"), Some(42));
        assert_eq!(
            key.get_value("Qword").unwrap(),
            Some(RegData::Qword(0x0102_0304_0506_0708))
        );
        assert_eq!(
            key.get_value("Multi").unwrap(),
            Some(RegData::MultiString(vec!["one".into(), "two".into()]))
        );
        assert_eq!(
            key.get_value("Bin").unwrap(),
            Some(RegData::Binary(vec![1, 2, 255]))
        );
        assert!(key.get_value("Missing").unwrap().is_none());

        let names: Vec<String> = key
            .enum_values()
            .unwrap()
            .into_iter()
            .map(|v| v.name)
            .collect();
        for expected in ["", "Str", "Exp", "Dword", "Qword", "Multi", "Bin"] {
            assert!(
                names.iter().any(|n| n == expected),
                "missing value {expected} in {names:?}"
            );
        }

        assert!(key.last_write_time().unwrap() > 0);

        // Subkey + tree delete.
        let child = key.create_subkey("Child").unwrap();
        child.set_string("k", "v").unwrap();
        let grand = child.create_subkey("Grand").unwrap();
        grand.set_u32("n", 7).unwrap();
        assert_eq!(key.enum_subkeys().unwrap(), vec!["Child".to_string()]);
        assert!(key_exists(
            RegRoot::CurrentUser,
            &format!("{}\\Child\\Grand", tree.path),
            RegView::View64
        ));
        assert_eq!(
            read_u32(
                RegRoot::CurrentUser,
                &format!("{}\\Child\\Grand", tree.path),
                "n",
                RegView::View64
            ),
            Some(7)
        );

        drop(grand);
        drop(child);
        drop(key);

        delete_value(RegRoot::CurrentUser, &tree.path, "Bin", RegView::View64).unwrap();
        assert!(read_value(RegRoot::CurrentUser, &tree.path, "Bin", RegView::View64).is_none());

        delete_key_tree(RegRoot::CurrentUser, &tree.path, RegView::View64).unwrap();
        assert!(!key_exists(
            RegRoot::CurrentUser,
            &tree.path,
            RegView::View64
        ));
        // Deleting again is a no-op.
        delete_key_tree(RegRoot::CurrentUser, &tree.path, RegView::View64).unwrap();
    }

    #[test]
    fn export_text_contains_expected_lines() {
        let tree = TestTree::new("reg-export");
        let key = RegKey::create(RegRoot::CurrentUser, &tree.path, RegView::View64).unwrap();
        key.set_string("", "base").unwrap();
        key.set_string("Str", "hello \"world\" \\ x").unwrap();
        key.set_u32("Dword", 0x2a).unwrap();
        key.set_value("Bin", &RegData::Binary(vec![1, 2, 255]))
            .unwrap();
        key.set_value("Exp", &RegData::ExpandString("%TEMP%".into()))
            .unwrap();
        let child = key.create_subkey("Sub").unwrap();
        child.set_string("Name", "子键").unwrap();
        drop(child);
        drop(key);

        let text = export_key_text(RegRoot::CurrentUser, &tree.path, RegView::View64).unwrap();
        assert!(text.starts_with("Windows Registry Editor Version 5.00\r\n\r\n"));
        let header = format!("[HKEY_CURRENT_USER\\{}]", tree.path);
        assert!(text.contains(&header), "missing header in:\n{text}");
        assert!(
            text.contains("@=\"base\"\r\n"),
            "missing default in:\n{text}"
        );
        assert!(
            text.contains("\"Str\"=\"hello \\\"world\\\" \\\\ x\"\r\n"),
            "string escaping wrong in:\n{text}"
        );
        assert!(text.contains("\"Dword\"=dword:0000002a\r\n"), "{text}");
        assert!(text.contains("\"Bin\"=hex:01,02,ff\r\n"), "{text}");
        assert!(
            text.contains("\"Exp\"=hex(2):25,00,54,00,45,00,4d,00,50,00,25,00,00,00\r\n"),
            "{text}"
        );
        assert!(
            text.contains(&format!("[HKEY_CURRENT_USER\\{}\\Sub]", tree.path)),
            "missing subkey section in:\n{text}"
        );
        assert!(text.contains("\"Name\"=\"子键\"\r\n"), "{text}");
    }

    #[test]
    fn missing_key_reads_return_none() {
        let tree = TestTree::new("reg-missing");
        assert!(read_string(RegRoot::CurrentUser, &tree.path, "x", RegView::View64).is_none());
        assert!(read_u32(RegRoot::CurrentUser, &tree.path, "x", RegView::View64).is_none());
        assert!(!key_exists(
            RegRoot::CurrentUser,
            &tree.path,
            RegView::View64
        ));
        assert!(export_key_text(RegRoot::CurrentUser, &tree.path, RegView::View64).is_err());
    }

    #[test]
    fn views_and_paths_do_not_crash() {
        let base = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion";
        let _ = key_exists(RegRoot::LocalMachine, base, RegView::View64);
        let _ = key_exists(RegRoot::LocalMachine, base, RegView::View32);
        let _ = key_exists(RegRoot::LocalMachine, base, RegView::Native);
        if let Ok(key) = RegKey::open_read(RegRoot::LocalMachine, base, RegView::View64) {
            let _ = key.enum_subkeys();
            let _ = key.last_write_time();
        }
        assert_eq!(
            split_full_key("HKCU\\Software\\Foo"),
            Some((RegRoot::CurrentUser, "Software\\Foo".to_string()))
        );
        assert_eq!(
            split_full_key("HKLM\\SOFTWARE\\WOW6432Node\\X"),
            Some((
                RegRoot::LocalMachine,
                "SOFTWARE\\WOW6432Node\\X".to_string()
            ))
        );
        assert_eq!(split_full_key("nonsense"), None);
        assert_eq!(
            full_key_path(RegRoot::LocalMachine, "SOFTWARE\\X"),
            "HKEY_LOCAL_MACHINE\\SOFTWARE\\X"
        );
        assert_eq!(RegRoot::parse("hklm"), Some(RegRoot::LocalMachine));
        assert_eq!(RegView::View32.label(), "32 位");
    }
}
