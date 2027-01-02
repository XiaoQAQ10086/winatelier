//! Safe wrappers for file-system work M2 needs: recursive enumeration with
//! cancellation and limits, empty-folder detection, recycle-bin / permanent /
//! delayed-on-reboot deletion, wildcard masks, `%ENV%` expansion and drive
//! enumeration.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::time::UNIX_EPOCH;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, DELETE, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_READONLY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SYSTEM, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDiskFreeSpaceExW, GetDriveTypeW,
    GetLogicalDriveStringsW, GetVolumeInformationW, MOVEFILE_DELAY_UNTIL_REBOOT,
    MOVEFILE_REPLACE_EXISTING, MoveFileExW, OPEN_EXISTING,
};
use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows_sys::Win32::System::WindowsProgramming::{
    DRIVE_CDROM, DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOTE, DRIVE_REMOVABLE,
};
use windows_sys::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHEmptyRecycleBinW,
    SHFILEOPSTRUCTW, SHFileOperationW, SHQUERYRBINFO, SHQueryRecycleBinW,
};

use crate::WinError;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn wide_os(p: &Path) -> Vec<u16> {
    p.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Non-destructive Win32 ACL pre-check: returns `true` only when opening the
/// file with `DELETE` access fails with `ERROR_ACCESS_DENIED (5)` (e.g.
/// `TrustedInstaller`-owned system files such as `C:\Windows\rescache\_merged\*.pri`).
/// Files temporarily in use by another process (`ERROR_SHARING_VIOLATION = 32`)
/// return `false` so they can still be cleaned or scheduled for deletion on reboot.
pub fn is_file_acl_locked(path: &Path) -> bool {
    const ERROR_ACCESS_DENIED: u32 = 5;
    let w = wide_os(path);
    // SAFETY: valid null-terminated UTF-16 path; read-only permission probe that
    // never modifies or deletes the file.
    let h = unsafe {
        CreateFileW(
            w.as_ptr(),
            DELETE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            ptr::null_mut(),
        )
    };
    if h != INVALID_HANDLE_VALUE && !h.is_null() {
        // SAFETY: handle was just returned by CreateFileW.
        unsafe {
            CloseHandle(h);
        }
        return false;
    }
    // SAFETY: reads thread-local Win32 last error set by CreateFileW.
    unsafe { GetLastError() == ERROR_ACCESS_DENIED }
}

fn io_err(e: io::Error) -> WinError {
    WinError(e.raw_os_error().unwrap_or(1) as u32)
}

fn system_time_to_unix(t: io::Result<std::time::SystemTime>) -> Option<i64> {
    t.ok().and_then(|t| {
        t.duration_since(UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs() as i64)
    })
}

/// One file or directory found by [`walk_dir`].
#[derive(Clone, Debug)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    /// Last-write time in seconds since the Unix epoch (None = unknown).
    pub modified_unix: Option<i64>,
    /// Creation time in seconds since the Unix epoch (None = unknown).
    pub created_unix: Option<i64>,
    pub attributes: u32,
}

impl FileEntry {
    pub fn is_readonly(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_READONLY != 0
    }
    pub fn is_hidden(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_HIDDEN != 0
    }
    pub fn is_system(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_SYSTEM != 0
    }
    pub fn is_reparse_point(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
}

/// Limits and filters for [`walk_dir`].
#[derive(Clone, Debug, Default)]
pub struct WalkOptions {
    /// Maximum depth below the root (None = unlimited; 0 = direct children).
    pub max_depth: Option<usize>,
    /// Stop after this many entries (None = unlimited).
    pub max_entries: Option<usize>,
    /// Skip hidden/system entries and do not descend into reparse points.
    pub skip_hidden_system: bool,
}

/// Result of a recursive walk.
#[derive(Clone, Debug, Default)]
pub struct WalkResult {
    pub entries: Vec<FileEntry>,
    pub total_size: u64,
    pub file_count: u64,
    pub dir_count: u64,
    pub truncated: bool,
    pub canceled: bool,
    pub errors: Vec<(PathBuf, String)>,
}

fn read_entry(path: &Path, meta: &fs::Metadata) -> FileEntry {
    let is_dir = meta.is_dir();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    FileEntry {
        path: path.to_path_buf(),
        name,
        is_dir,
        size: if is_dir { 0 } else { meta.len() },
        modified_unix: system_time_to_unix(meta.modified()),
        created_unix: system_time_to_unix(meta.created()),
        attributes: meta.file_attributes(),
    }
}

/// Recursively enumerate `root`, calling `cancel` frequently so long scans can
/// be aborted. Hidden/system entries are listed unless filtered by options;
/// directory sizes are reported as 0 (use `total_size` for the sum of files).
pub fn walk_dir(root: &Path, opts: &WalkOptions, cancel: &dyn Fn() -> bool) -> WalkResult {
    let mut result = WalkResult::default();
    visit(root, 0, opts, cancel, &mut result);
    result
}

fn visit(
    dir: &Path,
    depth: usize,
    opts: &WalkOptions,
    cancel: &dyn Fn() -> bool,
    out: &mut WalkResult,
) {
    if out.canceled || out.truncated {
        return;
    }
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) => {
            out.errors.push((dir.to_path_buf(), e.to_string()));
            return;
        }
    };
    for entry in rd {
        if cancel() {
            out.canceled = true;
            return;
        }
        if let Some(max) = opts.max_entries
            && out.entries.len() >= max
        {
            out.truncated = true;
            return;
        }
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                out.errors.push((dir.to_path_buf(), e.to_string()));
                continue;
            }
        };
        let path = entry.path();
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(e) => {
                out.errors.push((path, e.to_string()));
                continue;
            }
        };
        let attrs = meta.file_attributes();
        let hidden_or_system = (attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)) != 0;
        if opts.skip_hidden_system && hidden_or_system {
            continue;
        }
        let is_dir = meta.is_dir();
        let is_reparse = attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0;
        out.entries.push(read_entry(&path, &meta));
        if is_dir {
            out.dir_count += 1;
            let descend = opts.max_depth.is_none_or(|m| depth < m);
            // Never descend through junctions/symlinks: following them can
            // duplicate a cache tree or escape the scanner's intended root.
            if descend && !is_reparse {
                visit(&path, depth + 1, opts, cancel, out);
                if out.canceled || out.truncated {
                    return;
                }
            }
        } else {
            out.total_size = out.total_size.saturating_add(meta.len());
            out.file_count += 1;
        }
    }
}

/// Total bytes and file count under `root` (0, 0 on unreadable root).
pub fn dir_size(root: &Path, cancel: &dyn Fn() -> bool) -> (u64, u64) {
    let res = walk_dir(root, &WalkOptions::default(), cancel);
    (res.total_size, res.file_count)
}

/// True when `path` is a directory with no entries at all.
pub fn dir_is_empty(path: &Path) -> bool {
    fs::read_dir(path)
        .map(|mut rd| rd.next().is_none())
        .unwrap_or(false)
}

/// Find empty folders bottom-up: a folder qualifies when its whole subtree
/// contains no files (only folders). Children are returned before parents.
/// `skip` returning true excludes a folder and its subtree.
pub fn find_empty_dirs(
    root: &Path,
    skip: &dyn Fn(&Path) -> bool,
    cancel: &dyn Fn() -> bool,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect_empty(root, skip, cancel, &mut out);
    out
}

/// Returns true when the subtree contains at least one file.
fn collect_empty(
    dir: &Path,
    skip: &dyn Fn(&Path) -> bool,
    cancel: &dyn Fn() -> bool,
    out: &mut Vec<PathBuf>,
) -> bool {
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return true, // unreadable: treat as non-empty so we never delete it
    };
    let mut has_file = false;
    for entry in rd {
        if cancel() {
            return true;
        }
        let Ok(entry) = entry else {
            has_file = true;
            continue;
        };
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            has_file = true;
            continue;
        };
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            has_file = true;
            continue;
        }
        if meta.is_dir() {
            if skip(&path) {
                has_file = true;
                continue;
            }
            if collect_empty(&path, skip, cancel, out) {
                has_file = true;
            }
        } else {
            has_file = true;
        }
    }
    if !has_file && !skip(dir) {
        out.push(dir.to_path_buf());
    }
    has_file
}

// ---------------------------------------------------------------------------
// Deletion
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteMode {
    /// Move to the recycle bin (falls back to permanent delete if the bin
    /// refuses the item, e.g. on a network drive).
    RecycleBin,
    /// Delete immediately; fail if locked.
    Permanent,
    /// Delete immediately; if locked, schedule deletion at next reboot.
    PermanentOrReboot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeleteOutcome {
    Deleted,
    ScheduledOnReboot,
    Failed(WinError),
}

/// Send one or more paths to the recycle bin without any UI.
pub fn delete_to_recycle_bin(paths: &[PathBuf]) -> Result<(), WinError> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut list: Vec<u16> = Vec::new();
    for p in paths {
        let abs = fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        let s = abs.to_string_lossy();
        // Extended-length prefix is not understood by SHFileOperation.
        let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
        list.extend(OsStr::new(s).encode_wide());
        list.push(0);
    }
    list.push(0); // double NUL terminator
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    op.wFunc = FO_DELETE;
    op.pFrom = list.as_ptr();
    op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16;
    // SAFETY: `list` is a double-NUL-terminated UTF-16 buffer that outlives the
    // call; `op` is a fully initialized SHFILEOPSTRUCTW.
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 {
        return Err(WinError(rc as u32));
    }
    if op.fAnyOperationsAborted != 0 {
        return Err(WinError(1223));
    }
    Ok(())
}

// `Permissions::set_readonly(false)` is the portable std way to clear the
// read-only attribute; the clippy lint assumes Unix semantics where it is a
// no-op, which does not apply to this Windows-only crate.
#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly_tree(path: &Path) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.is_dir()
        && let Ok(rd) = fs::read_dir(path)
    {
        for e in rd.flatten() {
            clear_readonly_tree(&e.path());
        }
    }
    if meta.file_attributes() & FILE_ATTRIBUTE_READONLY != 0
        && let Ok(mut perms) = fs::metadata(path).map(|m| m.permissions())
    {
        perms.set_readonly(false);
        let _ = fs::set_permissions(path, perms);
    }
}

/// Permanently delete a file or directory tree (clears read-only attributes
/// first). A missing path counts as success.
pub fn delete_permanent(path: &Path) -> Result<(), WinError> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(io_err(e)),
    };
    if meta.file_attributes() & FILE_ATTRIBUTE_READONLY != 0 || meta.is_dir() {
        clear_readonly_tree(path);
    }
    let res = if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    match res {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io_err(e)),
    }
}

/// Ask Windows to delete `path` on next reboot (requires administrator).
pub fn schedule_delete_on_reboot(path: &Path) -> Result<(), WinError> {
    let w = wide_os(path);
    // SAFETY: `w` is NUL-terminated; NULL destination with the delay flag is
    // the documented "delete on reboot" form.
    let ok = unsafe { MoveFileExW(w.as_ptr(), ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
    if ok != 0 {
        Ok(())
    } else {
        // SAFETY: plain GetLastError, no pointers involved.
        Err(WinError(unsafe {
            windows_sys::Win32::Foundation::GetLastError()
        }))
    }
}

/// Ask Windows to replace `dst` with `src` on next reboot (requires administrator).
pub fn schedule_replace_on_reboot(src: &Path, dst: &Path) -> Result<(), WinError> {
    let w_src = wide_os(src);
    let w_dst = wide_os(dst);
    // SAFETY: both paths are NUL-terminated UTF-16 buffers valid for the call.
    let ok = unsafe {
        MoveFileExW(
            w_src.as_ptr(),
            w_dst.as_ptr(),
            MOVEFILE_DELAY_UNTIL_REBOOT | MOVEFILE_REPLACE_EXISTING,
        )
    };
    if ok != 0 {
        Ok(())
    } else {
        // SAFETY: plain GetLastError, no pointers involved.
        Err(WinError(unsafe {
            windows_sys::Win32::Foundation::GetLastError()
        }))
    }
}

/// Delete according to `mode` and report what actually happened.
pub fn delete_path(path: &Path, mode: DeleteMode) -> DeleteOutcome {
    match mode {
        DeleteMode::RecycleBin => match delete_to_recycle_bin(&[path.to_path_buf()]) {
            Ok(()) => DeleteOutcome::Deleted,
            Err(_) => match delete_permanent(path) {
                Ok(()) => DeleteOutcome::Deleted,
                Err(e) => {
                    let locked = e.0 == 5 || e.0 == 32 || e.0 == 33;
                    if locked && schedule_delete_on_reboot(path).is_ok() {
                        DeleteOutcome::ScheduledOnReboot
                    } else {
                        DeleteOutcome::Failed(e)
                    }
                }
            },
        },
        DeleteMode::Permanent => match delete_permanent(path) {
            Ok(()) => DeleteOutcome::Deleted,
            Err(e) => DeleteOutcome::Failed(e),
        },
        DeleteMode::PermanentOrReboot => match delete_permanent(path) {
            Ok(()) => DeleteOutcome::Deleted,
            Err(e) => {
                let locked = e.0 == 5 || e.0 == 32 || e.0 == 33; // access denied / sharing violation / lock violation
                if locked && schedule_delete_on_reboot(path).is_ok() {
                    DeleteOutcome::ScheduledOnReboot
                } else {
                    DeleteOutcome::Failed(e)
                }
            }
        },
    }
}

/// Empty the recycle bin without confirmation UI.
pub fn empty_recycle_bin() -> Result<(), WinError> {
    let flags = 0x1 | 0x2 | 0x4; // NOCONFIRMATION | NOPROGRESSUI | NOSOUND
    // SAFETY: null window/path with documented flags.
    let hr = unsafe { SHEmptyRecycleBinW(ptr::null_mut(), ptr::null(), flags) };
    if hr >= 0 {
        Ok(())
    } else {
        Err(WinError(hr as u32))
    }
}

/// Read total bytes and item count currently in the Windows Recycle Bin.
pub fn query_recycle_bin() -> Result<(u64, u64), WinError> {
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        i64Size: 0,
        i64NumItems: 0,
    };
    // SAFETY: cbSize is initialized and info is a valid out pointer.
    let hr = unsafe { SHQueryRecycleBinW(ptr::null(), &mut info) };
    if hr >= 0 {
        Ok((info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64))
    } else {
        Err(WinError(hr as u32))
    }
}

// ---------------------------------------------------------------------------
// Masks, environment variables, drives
// ---------------------------------------------------------------------------

fn char_eq(a: char, b: char, case_insensitive: bool) -> bool {
    if !case_insensitive {
        return a == b;
    }
    if a.is_ascii() && b.is_ascii() {
        return a.eq_ignore_ascii_case(&b);
    }
    a.to_lowercase().eq(b.to_lowercase())
}

/// Match `text` against a Windows-style mask (`*` any run, `?` one char).
/// The masks `*` and `*.*` match everything, like the shell treats them.
pub fn wildcard_match(pattern: &str, text: &str, case_insensitive: bool) -> bool {
    if pattern == "*" || pattern == "*.*" {
        return true;
    }
    let pat: Vec<char> = pattern.chars().collect();
    let txt: Vec<char> = text.chars().collect();
    let mut prev = vec![false; txt.len() + 1];
    prev[0] = true;
    for &pc in &pat {
        let mut cur = vec![false; txt.len() + 1];
        if pc == '*' {
            cur[0] = prev[0];
            for j in 1..=txt.len() {
                cur[j] = prev[j] || cur[j - 1];
            }
        } else {
            for j in 1..=txt.len() {
                cur[j] = prev[j - 1] && (pc == '?' || char_eq(pc, txt[j - 1], case_insensitive));
            }
        }
        prev = cur;
    }
    prev[txt.len()]
}

/// Expand `%VAR%` references with `ExpandEnvironmentStringsW`.
pub fn expand_env(input: &str) -> String {
    if !input.contains('%') {
        return input.to_string();
    }
    let wsrc = wide(input);
    // SAFETY: first call with null buffer asks for the required size (in UTF-16
    // units including the NUL terminator).
    let needed = unsafe { ExpandEnvironmentStringsW(wsrc.as_ptr(), ptr::null_mut(), 0) };
    if needed == 0 {
        return input.to_string();
    }
    let mut buf = vec![0u16; needed as usize];
    // SAFETY: buffer has `needed` writable units.
    let n = unsafe { ExpandEnvironmentStringsW(wsrc.as_ptr(), buf.as_mut_ptr(), needed) };
    if n == 0 || n > needed {
        return input.to_string();
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(n as usize);
    String::from_utf16_lossy(&buf[..len])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveKind {
    Fixed,
    Removable,
    Remote,
    CdRom,
    RamDisk,
    Unknown,
}

impl DriveKind {
    pub fn label(self) -> &'static str {
        match self {
            DriveKind::Fixed => "本地磁盘",
            DriveKind::Removable => "可移动磁盘",
            DriveKind::Remote => "网络驱动器",
            DriveKind::CdRom => "光驱",
            DriveKind::RamDisk => "内存盘",
            DriveKind::Unknown => "未知",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DriveInfo {
    /// Drive letter, e.g. `'C'`.
    pub letter: char,
    /// Root path with trailing backslash, e.g. `C:\`.
    pub root: String,
    pub label: String,
    pub file_system: String,
    pub kind: DriveKind,
    /// Whether the volume is ready (a CD drive without media is not).
    pub ready: bool,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

/// List all logical drives with type, label and capacity.
pub fn list_drives() -> Vec<DriveInfo> {
    // SAFETY: size query with null buffer.
    let needed = unsafe { GetLogicalDriveStringsW(0, ptr::null_mut()) };
    if needed == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u16; needed as usize + 1];
    // SAFETY: buffer holds `needed + 1` units.
    let n = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) };
    if n == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = 0usize;
    while start < n as usize && buf[start] != 0 {
        let end = buf[start..]
            .iter()
            .position(|&c| c == 0)
            .map(|p| start + p)
            .unwrap_or(n as usize);
        let root = String::from_utf16_lossy(&buf[start..end]);
        start = end + 1;
        let letter = root.chars().next().unwrap_or('?');
        let wroot = wide(&root);
        // SAFETY: NUL-terminated root path.
        let kind = match unsafe { GetDriveTypeW(wroot.as_ptr()) } {
            DRIVE_FIXED => DriveKind::Fixed,
            DRIVE_REMOVABLE => DriveKind::Removable,
            DRIVE_REMOTE => DriveKind::Remote,
            DRIVE_CDROM => DriveKind::CdRom,
            DRIVE_RAMDISK => DriveKind::RamDisk,
            _ => DriveKind::Unknown,
        };
        let mut label_buf = [0u16; 261];
        let mut fs_buf = [0u16; 261];
        // SAFETY: fixed-size buffers, NUL-terminated root.
        let ok = unsafe {
            GetVolumeInformationW(
                wroot.as_ptr(),
                label_buf.as_mut_ptr(),
                label_buf.len() as u32,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                fs_buf.as_mut_ptr(),
                fs_buf.len() as u32,
            )
        };
        let take = |b: &[u16]| {
            let len = b.iter().position(|&c| c == 0).unwrap_or(b.len());
            String::from_utf16_lossy(&b[..len])
        };
        let (ready, label, file_system) = if ok != 0 {
            (true, take(&label_buf), take(&fs_buf))
        } else {
            (false, String::new(), String::new())
        };
        let mut free_to_caller = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        // SAFETY: valid out-pointers.
        let disk_ok = unsafe {
            GetDiskFreeSpaceExW(
                wroot.as_ptr(),
                &mut free_to_caller,
                &mut total,
                &mut total_free,
            )
        };
        out.push(DriveInfo {
            letter,
            root,
            label,
            file_system,
            kind,
            ready: ready && disk_ok != 0,
            total_bytes: if disk_ok != 0 { total } else { 0 },
            free_bytes: if disk_ok != 0 { total_free } else { 0 },
        });
    }
    out
}

/// True when `path` is a drive root such as `C:\` (never deletable as a tree).
pub fn is_drive_root(path: &Path) -> bool {
    let s = path.to_string_lossy();
    let bytes: Vec<char> = s.chars().collect();
    bytes.len() <= 3 && bytes.len() >= 2 && bytes[1] == ':' && bytes.iter().all(|c| c.is_ascii())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "watest-fs-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = delete_permanent(&self.0);
        }
    }

    #[test]
    fn wildcard_rules() {
        assert!(wildcard_match("*", "anything", true));
        assert!(wildcard_match("*.*", "noext", true));
        assert!(wildcard_match("*.tmp", "a.TMP", true));
        assert!(!wildcard_match("*.tmp", "a.TMP", false));
        assert!(wildcard_match("file?.txt", "file1.txt", true));
        assert!(!wildcard_match("file?.txt", "file12.txt", true));
        assert!(wildcard_match("a*b*c", "aXXbYYc", false));
        assert!(!wildcard_match("a*b*c", "aXXbYY", false));
        assert!(wildcard_match("chklist.*", "CHKLIST.MS", true));
        assert!(wildcard_match("*.?$?", "x.a$b", true));
        assert!(!wildcard_match("*.?$?", "x.a$", true));
    }

    #[test]
    fn expand_env_expands_known_variables() {
        let temp = std::env::var("TEMP").unwrap_or_default();
        if !temp.is_empty() {
            let expanded = expand_env("%TEMP%");
            assert_eq!(expanded.to_lowercase(), temp.to_lowercase());
        }
        assert_eq!(expand_env("plain text"), "plain text");
        assert_eq!(
            expand_env("%NO_SUCH_VAR_XYZ_12345%"),
            "%NO_SUCH_VAR_XYZ_12345%"
        );
    }

    #[test]
    fn walk_and_empty_dirs() {
        let tmp = TempDir::new("walk");
        let root = &tmp.0;
        fs::create_dir_all(root.join("a/b/c")).unwrap();
        fs::create_dir_all(root.join("d/e")).unwrap();
        fs::create_dir_all(root.join("full")).unwrap();
        fs::write(root.join("d/e/f.txt"), b"hello").unwrap();
        fs::write(root.join("full/x.bin"), vec![0u8; 100]).unwrap();
        fs::create_dir_all(root.join("emptytop")).unwrap();

        let res = walk_dir(root, &WalkOptions::default(), &|| false);
        assert_eq!(res.file_count, 2);
        assert_eq!(res.total_size, 105);
        assert!(!res.truncated && !res.canceled);
        assert!(res.entries.iter().any(|e| e.name == "x.bin" && !e.is_dir));

        // Limit entries → truncated.
        let limited = walk_dir(
            root,
            &WalkOptions {
                max_entries: Some(1),
                ..Default::default()
            },
            &|| false,
        );
        assert_eq!(limited.entries.len(), 1);
        assert!(limited.truncated);

        // Depth limit: only direct children.
        let shallow = walk_dir(
            root,
            &WalkOptions {
                max_depth: Some(0),
                ..Default::default()
            },
            &|| false,
        );
        assert_eq!(shallow.entries.len(), 4);
        assert_eq!(shallow.file_count, 0);

        // Cancel flag stops the walk.
        let flag = AtomicBool::new(true);
        let canceled = walk_dir(root, &WalkOptions::default(), &|| {
            flag.load(Ordering::Relaxed)
        });
        assert!(canceled.canceled);

        // Empty dirs: a/b/c, b, a, emptytop (children before parents), never
        // d/e (contains a file) and never full.
        let empties = find_empty_dirs(root, &|_| false, &|| false);
        let rel: Vec<String> = empties
            .iter()
            .map(|p| {
                p.strip_prefix(root)
                    .unwrap_or(p)
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(rel, vec!["a/b/c", "a/b", "a", "emptytop"]);
        assert!(dir_is_empty(&root.join("emptytop")));
        assert!(!dir_is_empty(&root.join("d/e")));
    }

    #[test]
    fn permanent_delete_handles_readonly_and_recycle_bin_works() {
        let tmp = TempDir::new("delete");
        let file = tmp.0.join("ro.txt");
        fs::write(&file, b"x").unwrap();
        let mut perms = fs::metadata(&file).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&file, perms).unwrap();
        assert_eq!(
            delete_path(&file, DeleteMode::Permanent),
            DeleteOutcome::Deleted
        );
        assert!(!file.exists());

        // Recycle-bin delete of a small temp file (falls back to permanent on
        // systems where the bin is unavailable; either way it must disappear).
        let bin_file = tmp.0.join("tobin.txt");
        fs::write(&bin_file, b"to bin").unwrap();
        let outcome = delete_path(&bin_file, DeleteMode::RecycleBin);
        assert_eq!(outcome, DeleteOutcome::Deleted);
        assert!(!bin_file.exists());

        // Directory tree delete.
        let sub = tmp.0.join("sub");
        fs::create_dir_all(sub.join("inner")).unwrap();
        fs::write(sub.join("inner/f"), b"1").unwrap();
        assert_eq!(
            delete_path(&sub, DeleteMode::Permanent),
            DeleteOutcome::Deleted
        );
        assert!(!sub.exists());

        // Missing paths are not errors.
        assert_eq!(
            delete_path(&tmp.0.join("nope"), DeleteMode::Permanent),
            DeleteOutcome::Deleted
        );
    }

    #[test]
    fn drive_list_and_roots() {
        let drives = list_drives();
        assert!(!drives.is_empty());
        let c = drives.iter().find(|d| d.letter == 'C');
        if let Some(c) = c {
            assert_eq!(c.kind, DriveKind::Fixed);
            assert!(c.total_bytes > 0);
            assert!(c.free_bytes <= c.total_bytes);
        }
        assert!(is_drive_root(Path::new("C:\\")));
        assert!(is_drive_root(Path::new("D:")));
        assert!(!is_drive_root(Path::new("C:\\Windows")));
    }
}
