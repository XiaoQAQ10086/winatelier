//! Directory change monitoring (`ReadDirectoryChangesW`, overlapped) used by
//! the M2 install monitor to observe files created/modified by an installer.
//!
//! The watcher runs a dedicated background thread and delivers events over a
//! standard `mpsc` channel; dropping the `DirectoryWatcher` cancels the pending
//! I/O and joins the thread.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_OPERATION_ABORTED, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE, FILE_NOTIFY_INFORMATION,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadDirectoryChangesW,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};

use crate::{WinError, last_error};

/// Kind of file system change reported by the watcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileAction {
    Added,
    Removed,
    Modified,
    RenamedOld,
    RenamedNew,
    Unknown(u32),
}

impl FileAction {
    fn from_raw(raw: u32) -> Self {
        match raw {
            1 => FileAction::Added,
            2 => FileAction::Removed,
            3 => FileAction::Modified,
            4 => FileAction::RenamedOld,
            5 => FileAction::RenamedNew,
            other => FileAction::Unknown(other),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            FileAction::Added => "新建",
            FileAction::Removed => "删除",
            FileAction::Modified => "修改",
            FileAction::RenamedOld => "重命名（旧名）",
            FileAction::RenamedNew => "重命名（新名）",
            FileAction::Unknown(_) => "变化",
        }
    }
}

/// One reported change; `path` is the full path (directory joined with the
/// relative name returned by `ReadDirectoryChangesW`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEvent {
    pub action: FileAction,
    pub path: PathBuf,
}

/// Handle wrapper that is `Send` so the stop/cancel path can live outside the
/// watcher thread.
struct SharedHandle(usize);

// SAFETY: a HANDLE is just an opaque kernel object reference; Win32 I/O calls
// on the same handle are thread-safe.
unsafe impl Send for SharedHandle {}
unsafe impl Sync for SharedHandle {}

impl SharedHandle {
    fn raw(&self) -> HANDLE {
        self.0 as HANDLE
    }
}

/// Live directory watcher. Events are sent until the watcher is dropped or
/// [`DirectoryWatcher::stop`] is called.
pub struct DirectoryWatcher {
    stop: Arc<AtomicBool>,
    handle: Arc<SharedHandle>,
    thread: Option<JoinHandle<()>>,
    dir: PathBuf,
    recursive: bool,
}

impl std::fmt::Debug for DirectoryWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DirectoryWatcher")
            .field("dir", &self.dir)
            .field("recursive", &self.recursive)
            .field("running", &self.is_running())
            .finish()
    }
}

impl DirectoryWatcher {
    /// True while the background thread is still running.
    pub fn is_running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// Directory being monitored.
    pub fn directory(&self) -> &Path {
        &self.dir
    }

    /// Whether subdirectories are included.
    pub fn is_recursive(&self) -> bool {
        self.recursive
    }

    /// Ask the watcher to stop and wait for its thread to finish.
    pub fn stop(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wake a blocked ReadDirectoryChangesW immediately.
        // SAFETY: the handle is valid until the thread closes it on exit;
        // CancelIoEx on an already-cancelled/closed handle just fails.
        unsafe {
            CancelIoEx(self.handle.raw(), ptr::null());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for DirectoryWatcher {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Start watching `dir` for file/dir/size/write/attribute changes.
///
/// Returns `(watcher, receiver)`. The receiver yields events in arrival order;
/// dropping the receiver is harmless (events are discarded).
pub fn watch_directory(
    dir: &Path,
    recursive: bool,
) -> Result<(DirectoryWatcher, std::sync::mpsc::Receiver<FileEvent>), WinError> {
    if !dir.is_dir() {
        return Err(WinError(3)); // ERROR_PATH_NOT_FOUND
    }
    let dir = dir.to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();

    // Open the directory handle synchronously here so errors surface to the
    // caller instead of disappearing into the thread.
    let wdir = wide(&dir.to_string_lossy());
    // SAFETY: path is NUL-terminated; share flags allow concurrent readers &
    // writers; FILE_FLAG_BACKUP_SEMANTICS opens a directory handle.
    let raw_dir = unsafe {
        CreateFileW(
            wdir.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
            ptr::null_mut(),
        )
    };
    if raw_dir == INVALID_HANDLE_VALUE || raw_dir.is_null() {
        return Err(last_error());
    }
    let dir_handle = SharedHandle(raw_dir as usize);
    let handle_shared = Arc::new(dir_handle);
    let handle_thread = handle_shared.clone();
    let dir_thread = dir.clone();

    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<Result<(), WinError>>(1);
    let thread = thread::Builder::new()
        .name("wa-filemon".to_string())
        .spawn(move || {
            monitor_loop(
                dir_thread,
                recursive,
                handle_thread,
                stop_thread,
                tx,
                ready_tx,
            );
        })
        .map_err(|_| {
            // SAFETY: handle was created above and no thread took ownership.
            unsafe {
                CloseHandle(raw_dir);
            }
            WinError(8) // ERROR_NOT_ENOUGH_MEMORY (thread spawn failure)
        })?;

    // Wait until the first ReadDirectoryChangesW is armed so callers do not
    // miss events emitted right after watch_directory() returns.
    match ready_rx.recv() {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            let _ = thread.join();
            return Err(e);
        }
        Err(_) => {
            let _ = thread.join();
            return Err(WinError(1359)); // ERROR_INTERNAL_ERROR
        }
    }

    Ok((
        DirectoryWatcher {
            stop,
            handle: handle_shared,
            thread: Some(thread),
            dir,
            recursive,
        },
        rx,
    ))
}

fn monitor_loop(
    dir: PathBuf,
    recursive: bool,
    handle: Arc<SharedHandle>,
    stop: Arc<AtomicBool>,
    tx: std::sync::mpsc::Sender<FileEvent>,
    ready_tx: std::sync::mpsc::SyncSender<Result<(), WinError>>,
) {
    // SAFETY: manual-reset event, initially unsignalled, unnamed.
    let event = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
    if event.is_null() {
        let err = last_error();
        // SAFETY: we own the directory handle.
        unsafe {
            CloseHandle(handle.raw());
        }
        let _ = ready_tx.send(Err(err));
        return;
    }
    let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
    overlapped.hEvent = event;
    // 64 KiB notification buffer, 4-byte aligned.
    let mut buf: Vec<u32> = vec![0; 16 * 1024];
    let buf_len = (buf.len() * 4) as u32;
    let filter = FILE_NOTIFY_CHANGE_FILE_NAME
        | FILE_NOTIFY_CHANGE_DIR_NAME
        | FILE_NOTIFY_CHANGE_LAST_WRITE
        | FILE_NOTIFY_CHANGE_SIZE
        | FILE_NOTIFY_CHANGE_ATTRIBUTES;

    // Issue the first request.
    // SAFETY: handle is open for overlapped I/O; buffer/overlapped stay alive
    // for the duration of the loop.
    let mut pending = unsafe {
        ReadDirectoryChangesW(
            handle.raw(),
            buf.as_mut_ptr().cast(),
            buf_len,
            i32::from(recursive),
            filter,
            ptr::null_mut(),
            &mut overlapped,
            None,
        ) != 0
    };
    if !pending {
        let err = last_error();
        // SAFETY: cleanup owned resources.
        unsafe {
            CloseHandle(event);
            CloseHandle(handle.raw());
        }
        let _ = ready_tx.send(Err(err));
        return;
    }
    let _ = ready_tx.send(Ok(()));

    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        // SAFETY: event handle is valid.
        let wait = unsafe { WaitForSingleObject(event, 100) };
        if wait == WAIT_TIMEOUT {
            continue;
        }
        if wait != WAIT_OBJECT_0 {
            break;
        }
        let mut bytes = 0u32;
        // SAFETY: overlapped belongs to the pending request on this handle.
        let ok = unsafe { GetOverlappedResult(handle.raw(), &overlapped, &mut bytes, 0) } != 0;
        if !ok {
            let err = last_error().0;
            if err == ERROR_OPERATION_ABORTED || stop.load(Ordering::SeqCst) {
                break;
            }
            // Transient error: wait briefly and retry the request.
            thread::sleep(Duration::from_millis(100));
            bytes = 0;
        }
        if bytes > 0 {
            parse_notifications(&buf, bytes, &dir, &tx);
        }
        // SAFETY: manual-reset event must be reset before re-arming.
        unsafe {
            ResetEvent(event);
        }
        if stop.load(Ordering::SeqCst) {
            break;
        }
        // SAFETY: re-arm the same overlay on the same buffer.
        pending = unsafe {
            ReadDirectoryChangesW(
                handle.raw(),
                buf.as_mut_ptr().cast(),
                buf_len,
                i32::from(recursive),
                filter,
                ptr::null_mut(),
                &mut overlapped,
                None,
            ) != 0
        };
        if !pending {
            break;
        }
    }
    let _ = pending;
    // SAFETY: both handles are owned by this thread's watcher lifetime.
    unsafe {
        CloseHandle(event);
        CloseHandle(handle.raw());
    }
}

/// Decode a `FILE_NOTIFY_INFORMATION` chain from `buf` and push events.
fn parse_notifications(
    buf: &[u32],
    bytes: u32,
    dir: &Path,
    tx: &std::sync::mpsc::Sender<FileEvent>,
) {
    let base = buf.as_ptr().cast::<u8>();
    let total = (bytes as usize).min(buf.len() * 4);
    let mut off = 0usize;
    // Bound the number of entries defensively.
    for _ in 0..4096 {
        if off + std::mem::size_of::<FILE_NOTIFY_INFORMATION>() > total {
            break;
        }
        // SAFETY: `off` is within `total`, structure read unaligned.
        let info = unsafe { ptr::read_unaligned(base.add(off).cast::<FILE_NOTIFY_INFORMATION>()) };
        let name_off = off + std::mem::offset_of!(FILE_NOTIFY_INFORMATION, FileName);
        let name_bytes = (info.FileNameLength as usize).min(total.saturating_sub(name_off));
        let units = name_bytes / 2;
        // SAFETY: `name_off + units * 2 <= total <= buf.len() * 4`, reading
        // bytes from the notification buffer itself (not from the stack copy `info`).
        let raw_bytes = unsafe { std::slice::from_raw_parts(base.add(name_off), units * 2) };
        let wide_units: Vec<u16> = raw_bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        let rel = OsString::from_wide(&wide_units);
        let full = dir.join(Path::new(&rel));
        let ev = FileEvent {
            action: FileAction::from_raw(info.Action),
            path: full,
        };
        if tx.send(ev).is_err() {
            // Receiver dropped: nobody is listening any more.
            break;
        }
        if info.NextEntryOffset == 0 {
            break;
        }
        off += info.NextEntryOffset as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::RecvTimeoutError;

    fn temp_dir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("wa-filemon-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn wait_for(
        rx: &std::sync::mpsc::Receiver<FileEvent>,
        needle: &str,
        action: FileAction,
    ) -> FileEvent {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut seen = Vec::new();
        while std::time::Instant::now() < deadline {
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(ev) => {
                    let name = ev
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    if name == needle.to_lowercase() && ev.action == action {
                        return ev;
                    }
                    seen.push(format!("{:?}", ev));
                }
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        panic!("did not observe {action:?} for {needle}; saw {seen:?}");
    }

    #[test]
    fn reports_create_write_and_delete() {
        let dir = temp_dir("basic");
        let (watcher, rx) = watch_directory(&dir, true).expect("watch dir");
        assert!(watcher.is_running());
        assert_eq!(watcher.directory(), dir.as_path());
        assert!(watcher.is_recursive());

        let file = dir.join("alpha.txt");
        std::fs::write(&file, b"hello").unwrap();
        let added = wait_for(&rx, "alpha.txt", FileAction::Added);
        assert_eq!(added.path, file);

        std::fs::remove_file(&file).unwrap();
        let removed = wait_for(&rx, "alpha.txt", FileAction::Removed);
        assert_eq!(removed.path, file);
        assert_eq!(FileAction::Added.label_zh(), "新建");

        watcher.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recursive_flag_controls_subdirectory_events() {
        let dir = temp_dir("recursive");
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        let (watcher, rx) = watch_directory(&dir, false).expect("watch dir");
        let f = sub.join("beta.txt");
        std::fs::write(&f, b"x").unwrap();
        // Non-recursive watcher must not report changes inside `sub`; instead
        // it reports the directory modification for `sub`.
        let deadline = std::time::Instant::now() + Duration::from_millis(700);
        let mut saw_beta = false;
        while std::time::Instant::now() < deadline {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(ev) => {
                    if ev
                        .path
                        .to_string_lossy()
                        .to_lowercase()
                        .ends_with("beta.txt")
                    {
                        saw_beta = true;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        watcher.stop();
        assert!(
            !saw_beta,
            "non-recursive watcher must not report nested files"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_directory_errors_and_drop_stops_thread() {
        let missing = std::env::temp_dir().join("wa-filemon-does-not-exist-xyz");
        let err = watch_directory(&missing, true).expect_err("missing dir must fail");
        assert_ne!(err.0, 0);
        // Dropping the watcher stops and joins the thread.
        let dir = temp_dir("drop");
        let (watcher, rx) = watch_directory(&dir, false).expect("watch");
        drop(watcher);
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
