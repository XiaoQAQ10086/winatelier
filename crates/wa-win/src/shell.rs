//! Shell helpers: `.lnk` shortcut parse/create via COM (`IShellLinkW` +
//! `IPersistFile`), opening folders / registry keys / URLs, and revealing
//! files in Explorer.
//!
//! COM is initialised per call as apartment-threaded (the GUI thread is STA;
//! worker threads calling these helpers get their own STA for the duration of
//! the call). The `windows` crate is used only in this file.

use std::path::Path;

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{Interface, PCWSTR};

use crate::WinError;

fn hr_error(hr: windows::core::Error) -> WinError {
    WinError(hr.code().0 as u32)
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn take_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// RAII COM initialisation for the current thread (apartment-threaded).
struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn new() -> Self {
        // SAFETY: plain COM init call; succeeds (S_OK / S_FALSE) or reports
        // that the thread already uses another apartment model (which is fine
        // for short-lived shell-link objects).
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            // SAFETY: matched with a successful CoInitializeEx on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Fields of a Windows shortcut (`.lnk`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShortcutInfo {
    pub target: String,
    pub arguments: String,
    pub working_dir: String,
    pub description: String,
    pub icon_path: String,
    pub icon_index: i32,
    pub show_cmd: u32,
}

/// Resolve a `.lnk` file to its target, arguments, icon and working folder.
pub fn resolve_shortcut(lnk_path: &Path) -> Result<ShortcutInfo, WinError> {
    let _com = ComGuard::new();
    let wpath = wide(&lnk_path.to_string_lossy());
    // SAFETY: COM is initialised on this thread for the duration of the call;
    // all out-buffers are valid and NUL-terminated path is provided.
    unsafe {
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(hr_error)?;
        let persist: IPersistFile = link.cast().map_err(hr_error)?;
        persist
            .Load(PCWSTR(wpath.as_ptr()), STGM_READ)
            .map_err(hr_error)?;

        let mut target = [0u16; 1024];
        let got_path = link
            .GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .map_err(hr_error);
        if got_path.is_err() {
            // Some links (e.g. shell: links) only resolve without SLGP_RAWPATH.
            link.GetPath(&mut target, std::ptr::null_mut(), 0)
                .map_err(hr_error)?;
        } else if take_wide(&target).is_empty() {
            let _ = link.GetPath(&mut target, std::ptr::null_mut(), 0);
        }
        let mut arguments = [0u16; 2048];
        link.GetArguments(&mut arguments).map_err(hr_error)?;
        let mut working_dir = [0u16; 1024];
        link.GetWorkingDirectory(&mut working_dir)
            .map_err(hr_error)?;
        let mut description = [0u16; 1024];
        link.GetDescription(&mut description).map_err(hr_error)?;
        let mut icon_path = [0u16; 1024];
        let mut icon_index = 0i32;
        let _ = link.GetIconLocation(&mut icon_path, &mut icon_index);
        let show_cmd = link.GetShowCmd().map(|c| c.0 as u32).unwrap_or(1);

        Ok(ShortcutInfo {
            target: take_wide(&target),
            arguments: take_wide(&arguments),
            working_dir: take_wide(&working_dir),
            description: take_wide(&description),
            icon_path: take_wide(&icon_path),
            icon_index,
            show_cmd,
        })
    }
}

/// Create (or overwrite) a `.lnk` shortcut.
pub fn create_shortcut(lnk_path: &Path, info: &ShortcutInfo) -> Result<(), WinError> {
    if info.target.is_empty() {
        return Err(WinError(87));
    }
    if let Some(parent) = lnk_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Overwrite: IPersistFile::Save refuses to replace read-only files and can
    // fail on stale links, so remove the old file first.
    let _ = std::fs::remove_file(lnk_path);

    let _com = ComGuard::new();
    let wt = wide(&info.target);
    let wa = wide(&info.arguments);
    let wd = wide(&info.working_dir);
    let wdesc = wide(&info.description);
    let wicon = wide(&info.icon_path);
    let wpath = wide(&lnk_path.to_string_lossy());
    // SAFETY: COM initialised; every wide buffer lives until the call returns.
    unsafe {
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(hr_error)?;
        link.SetPath(PCWSTR(wt.as_ptr())).map_err(hr_error)?;
        if !info.arguments.is_empty() {
            link.SetArguments(PCWSTR(wa.as_ptr())).map_err(hr_error)?;
        }
        if !info.working_dir.is_empty() {
            link.SetWorkingDirectory(PCWSTR(wd.as_ptr()))
                .map_err(hr_error)?;
        }
        if !info.description.is_empty() {
            link.SetDescription(PCWSTR(wdesc.as_ptr()))
                .map_err(hr_error)?;
        }
        if !info.icon_path.is_empty() {
            link.SetIconLocation(PCWSTR(wicon.as_ptr()), info.icon_index)
                .map_err(hr_error)?;
        }
        let _ = link.SetShowCmd(windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD(
            if info.show_cmd == 0 {
                1
            } else {
                info.show_cmd as i32
            },
        ));
        let persist: IPersistFile = link.cast().map_err(hr_error)?;
        persist
            .Save(PCWSTR(wpath.as_ptr()), true)
            .map_err(hr_error)?;
    }
    Ok(())
}

/// Open a folder (or file) in its default handler / Explorer window.
pub fn open_folder(path: &Path) -> Result<(), WinError> {
    if !path.exists() {
        return Err(WinError(2));
    }
    if path.is_dir() {
        std::process::Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map_err(|e| WinError(e.raw_os_error().unwrap_or(1) as u32))?;
        return Ok(());
    }
    crate::proc_exec::shell_execute_detached(
        &path.to_string_lossy(),
        "",
        Some("open"),
        crate::proc_exec::ShowMode::Normal,
    )
}

/// Open a URL in the default browser.
pub fn open_url(url: &str) -> Result<(), WinError> {
    crate::proc_exec::shell_execute_detached(
        url,
        "",
        Some("open"),
        crate::proc_exec::ShowMode::Normal,
    )
}

/// Normalize a registry key path for `regedit.exe`'s `LastKey` value:
/// trims whitespace/quotes, drops any `|ValueName` suffix, strips an existing
/// `Computer\` / `My Computer\` / `计算机\` prefix, and expands short hive
/// names (`HKLM`, `HKCU`, `HKCR`, `HKU`, `HKCC`).
fn normalize_regedit_key(raw: &str) -> String {
    let mut s = raw.trim().trim_matches('"').trim();
    if let Some((key_part, _)) = s.split_once('|') {
        s = key_part.trim();
    }
    s = s.trim_end_matches('\\');
    for prefix in ["计算机\\", "Computer\\", "My Computer\\"] {
        if s.len() >= prefix.len()
            && s.is_char_boundary(prefix.len())
            && s[..prefix.len()].eq_ignore_ascii_case(prefix)
        {
            s = &s[prefix.len()..];
            break;
        }
    }
    let (head, rest) = match s.split_once('\\') {
        Some((h, r)) => (h, Some(r)),
        None => (s, None),
    };
    let hive = match head.to_ascii_uppercase().as_str() {
        "HKLM" | "HKEY_LOCAL_MACHINE" => "HKEY_LOCAL_MACHINE",
        "HKCU" | "HKEY_CURRENT_USER" => "HKEY_CURRENT_USER",
        "HKCR" | "HKEY_CLASSES_ROOT" => "HKEY_CLASSES_ROOT",
        "HKU" | "HKEY_USERS" => "HKEY_USERS",
        "HKCC" | "HKEY_CURRENT_CONFIG" => "HKEY_CURRENT_CONFIG",
        _ => head,
    };
    match rest {
        Some(r) if !r.is_empty() => format!("{hive}\\{r}"),
        _ => hive.to_string(),
    }
}

/// Open regedit positioned at `full_key` (e.g. `HKEY_CURRENT_USER\Software\X`).
///
/// Writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Applets\Regedit\LastKey`
/// and launches `regedit.exe -m` (without passing the key path as a file
/// argument, which regedit would otherwise try to import as a `.reg` file).
pub fn open_regedit_key(full_key: &str) -> Result<(), WinError> {
    let normalized = normalize_regedit_key(full_key);
    if normalized.is_empty() {
        return Err(WinError(87));
    }
    const REGEDIT_APPLET: &str = r"Software\Microsoft\Windows\CurrentVersion\Applets\Regedit";
    let root_prefix = match crate::reg::try_read_value(
        crate::reg::RegRoot::CurrentUser,
        REGEDIT_APPLET,
        "LastKey",
        crate::reg::RegView::View64,
    ) {
        Ok(Some(crate::reg::RegData::String(existing))) => existing
            .split('\\')
            .next()
            .filter(|seg| !seg.is_empty() && !seg.to_ascii_uppercase().starts_with("HKEY_"))
            .unwrap_or("Computer")
            .to_string(),
        _ => "Computer".to_string(),
    };
    let last_key = format!("{root_prefix}\\{normalized}");
    let key = crate::reg::RegKey::create(
        crate::reg::RegRoot::CurrentUser,
        REGEDIT_APPLET,
        crate::reg::RegView::View64,
    )?;
    key.set_value("LastKey", &crate::reg::RegData::String(last_key))?;

    let exe = std::env::var("WINDIR")
        .map(|w| format!("{w}\\regedit.exe"))
        .unwrap_or_else(|_| "regedit.exe".to_string());
    std::process::Command::new(&exe)
        .arg("-m")
        .spawn()
        .map_err(|e| WinError(e.raw_os_error().unwrap_or(1) as u32))?;
    Ok(())
}

/// Open the classic Control Panel power plan editor for `guid`.
pub fn open_powercfg_editor(guid: &str) -> Result<(), WinError> {
    crate::proc_exec::shell_execute_detached(
        "rundll32.exe",
        &format!("shell32.dll,Control_RunDLL PowerCfg.cpl @0,/editplan:{guid}"),
        Some("open"),
        crate::proc_exec::ShowMode::Normal,
    )
}

/// Show `path` selected in an Explorer window (`explorer /select,`).
pub fn reveal_in_explorer(path: &Path) -> Result<(), WinError> {
    let mut cmd = std::process::Command::new("explorer.exe");
    cmd.arg(format!("/select,{}", path.to_string_lossy()));
    cmd.spawn()
        .map_err(|e| WinError(e.raw_os_error().unwrap_or(1) as u32))?;
    Ok(())
}

fn encode_ofn_filter(pairs: &[(&str, &str)]) -> Vec<u16> {
    let mut out = Vec::new();
    for (label, pattern) in pairs {
        out.extend(label.encode_utf16());
        out.push(0);
        out.extend(pattern.encode_utf16());
        out.push(0);
    }
    if out.is_empty() {
        out.extend("All Files (*.*)\0*.*\0".encode_utf16());
    }
    out.push(0);
    out
}

/// Open a native Windows File Picker dialog (`GetOpenFileNameW`) with custom
/// filter pairs `(label, pattern)` and return the selected file path, or `None`
/// if cancelled.
///
/// IMPORTANT: Must be called on a background thread (never inside a GPUI UI
/// callback), because `GetOpenFileNameW` runs a nested Win32 modal message loop.
pub fn pick_file_dialog_filtered(title: &str, filter_pairs: &[(&str, &str)]) -> Option<String> {
    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut std::ffi::c_void,
        h_instance: *mut std::ffi::c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_custom_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: usize,
        lpfn_hook: usize,
        lp_template_name: *const u16,
        pv_reserved: *mut std::ffi::c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }
    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_EXPLORER: u32 = 0x0008_0000;

    let _com = ComGuard::new();
    let mut file_buf = vec![0u16; 32768];
    let filter = encode_ofn_filter(filter_pairs);
    let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: std::ptr::null_mut(),
        h_instance: std::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_custom_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title_w.as_ptr(),
        flags: OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    // SAFETY: valid OPENFILENAMEW pointing to NUL-terminated UTF-16 buffers with STA COM active.
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = file_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(file_buf.len());
    if len == 0 {
        None
    } else {
        Some(String::from_utf16_lossy(&file_buf[..len]))
    }
}

/// Open a native Windows File Picker dialog (`GetOpenFileNameW`) and return
/// the selected file path, or `None` if cancelled.
pub fn pick_file_dialog(title: &str) -> Option<String> {
    pick_file_dialog_filtered(title, &[("All Files (*.*)", "*.*")])
}

/// Open a native Windows Save File dialog (`GetSaveFileNameW`) with custom
/// filter pairs and default extension, returning the chosen path or `None`.
///
/// IMPORTANT: Must be called on a background thread (never inside a GPUI UI
/// callback), because `GetSaveFileNameW` runs a nested Win32 modal message loop.
pub fn save_file_dialog_filtered(
    title: &str,
    suggested_name: &str,
    filter_pairs: &[(&str, &str)],
    default_ext: &str,
) -> Option<String> {
    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut std::ffi::c_void,
        h_instance: *mut std::ffi::c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_custom_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: usize,
        lpfn_hook: usize,
        lp_template_name: *const u16,
        pv_reserved: *mut std::ffi::c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }
    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetSaveFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }
    const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_EXPLORER: u32 = 0x0008_0000;

    let _com = ComGuard::new();
    let mut file_buf = vec![0u16; 32768];
    for (i, unit) in suggested_name.encode_utf16().enumerate() {
        if i + 1 >= file_buf.len() {
            break;
        }
        file_buf[i] = unit;
    }
    let filter = encode_ofn_filter(filter_pairs);
    let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let def_ext: Vec<u16> = default_ext
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: std::ptr::null_mut(),
        h_instance: std::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_custom_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title_w.as_ptr(),
        flags: OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: if default_ext.is_empty() {
            std::ptr::null()
        } else {
            def_ext.as_ptr()
        },
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    // SAFETY: valid OPENFILENAMEW pointing to NUL-terminated UTF-16 buffers with STA COM active.
    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = file_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(file_buf.len());
    if len == 0 {
        None
    } else {
        Some(String::from_utf16_lossy(&file_buf[..len]))
    }
}

/// Open a native Windows Save File dialog (`GetSaveFileNameW`) with a
/// suggested filename and return the chosen path, or `None` if cancelled.
pub fn save_file_dialog(title: &str, suggested_name: &str) -> Option<String> {
    save_file_dialog_filtered(
        title,
        suggested_name,
        &[
            ("日志文件 (*.txt;*.log)", "*.txt;*.log"),
            ("All Files (*.*)", "*.*"),
        ],
        "txt",
    )
}

/// Check whether a path looks like a shortcut handled by `resolve_shortcut`.
pub fn is_shortcut_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
}

/// Permanently empty the Windows Recycle Bin with no confirmation/UI/sound.
pub fn empty_recycle_bin() -> Result<(), WinError> {
    const SHERB_NOCONFIRMATION: u32 = 0x0000_0001;
    const SHERB_NOPROGRESSUI: u32 = 0x0000_0002;
    const SHERB_NOSOUND: u32 = 0x0000_0004;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHEmptyRecycleBinW(hwnd: isize, psz_root_path: *const u16, dw_flags: u32) -> i32;
    }
    // SAFETY: null root path empties all drives; flags suppress modal UI.
    let hr = unsafe {
        SHEmptyRecycleBinW(
            0,
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    // S_OK (0) or E_UNEXPECTED (0x8000FFFF when already empty) both mean clean.
    if hr >= 0 || hr == -2147418113i32 {
        Ok(())
    } else {
        Err(WinError(hr as u32))
    }
}

/// Notify Explorer that file associations / shell icons changed.
pub fn refresh_icon_cache() {
    const SHCNE_ASSOCCHANGED: i32 = 0x0800_0000;
    const SHCNF_IDLIST: u32 = 0x0000;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHChangeNotify(
            w_event_id: i32,
            u_flags: u32,
            dw_item1: *const std::ffi::c_void,
            dw_item2: *const std::ffi::c_void,
        );
    }
    // SAFETY: standard notification with null items for SHCNE_ASSOCCHANGED.
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED,
            SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        );
    }
}

/// Broadcast `WM_SETTINGCHANGE` (`"TraySettings"`) so taskbar tweaks take effect.
pub fn notify_tray_settings() {
    const HWND_BROADCAST: isize = 0xFFFF;
    const WM_SETTINGCHANGE: u32 = 0x001A;
    const SMTO_ABORTIFHUNG: u32 = 0x0002;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SendMessageTimeoutW(
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: isize,
            fu_flags: u32,
            u_timeout: u32,
            lpdw_result: *mut usize,
        ) -> isize;
    }
    let param = wide("TraySettings");
    let mut res = 0usize;
    // SAFETY: NUL-terminated UTF-16 string pointer valid for duration of call.
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            param.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            800,
            &mut res,
        );
    }
}

/// Restart Windows Explorer (`explorer.exe`) cleanly.
pub fn restart_explorer() -> Result<(), WinError> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("taskkill.exe")
        .args(["/F", "/IM", "explorer.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    std::thread::sleep(std::time::Duration::from_millis(250));
    std::process::Command::new("explorer.exe")
        .spawn()
        .map_err(|e| WinError(e.raw_os_error().unwrap_or(1) as u32))?;
    Ok(())
}

/// Launch a Windows shell target (Control Panel, `.msc`, `ms-settings:`, `shell:::`, etc.).
pub fn launch_shell_item(target: &str, args: &str) -> Result<(), WinError> {
    crate::proc_exec::shell_execute_detached(
        target,
        args,
        Some("open"),
        crate::proc_exec::ShowMode::Normal,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_create_resolve_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "watest-shell-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let lnk = dir.join("测试 快捷方式.lnk");
        let target =
            std::env::var("COMSPEC").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
        let info = ShortcutInfo {
            target: target.clone(),
            arguments: "/k echo hi".into(),
            working_dir: r"C:\Windows".into(),
            description: "WinAtelier 测试快捷方式".into(),
            icon_path: target.clone(),
            icon_index: 0,
            show_cmd: 1,
        };
        create_shortcut(&lnk, &info).expect("create shortcut");
        assert!(lnk.exists());
        let got = resolve_shortcut(&lnk).expect("resolve shortcut");
        assert_eq!(got.target.to_lowercase(), target.to_lowercase());
        assert_eq!(got.arguments, "/k echo hi");
        assert_eq!(got.working_dir.to_lowercase(), r"c:\windows");
        assert_eq!(got.description, "WinAtelier 测试快捷方式");
        assert_eq!(got.icon_path.to_lowercase(), target.to_lowercase());

        // Overwrite with a different target.
        let info2 = ShortcutInfo {
            target: r"C:\Windows\System32\notepad.exe".into(),
            ..Default::default()
        };
        create_shortcut(&lnk, &info2).expect("overwrite shortcut");
        let got2 = resolve_shortcut(&lnk).expect("resolve overwritten");
        assert_eq!(
            got2.target.to_lowercase(),
            r"c:\windows\system32\notepad.exe"
        );
        assert!(got2.arguments.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_missing_shortcut_errors() {
        let missing = std::env::temp_dir().join("watest-no-such-shortcut-12345.lnk");
        assert!(resolve_shortcut(&missing).is_err());
    }

    #[test]
    fn normalize_regedit_key_expands_hives_and_strips_value_suffix() {
        assert_eq!(
            normalize_regedit_key(r"HKLM\SOFTWARE\Microsoft\Windows|Value"),
            r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows"
        );
        assert_eq!(
            normalize_regedit_key(r"计算机\HKEY_CURRENT_USER\Software\Test\"),
            r"HKEY_CURRENT_USER\Software\Test"
        );
        assert_eq!(
            normalize_regedit_key(r"Computer\HKCR\*\shellex"),
            r"HKEY_CLASSES_ROOT\*\shellex"
        );
        // Must not panic when byte index 10 splits a multi-byte Chinese character.
        assert_eq!(
            normalize_regedit_key("你好世界测试\\Software"),
            "你好世界测试\\Software"
        );
    }
}
