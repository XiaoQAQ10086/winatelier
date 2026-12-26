//! Task Scheduler wrappers used by the M2 "计划任务" manager and install
//! monitor: enumerate tasks recursively (name/path/state/author/description/
//! actions/triggers/XML), run, enable/disable, delete, and register a new task
//! from a generated Task Scheduler 1.2 XML definition.
//!
//! Uses the Task Scheduler 2.0 COM service (`ITaskService`, CLSID
//! `{0F87369F-A4E5-4CFC-BD3E-73E6154572DD}`); COM is initialised per call in
//! an STA just like `shell.rs`.

use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::TaskScheduler::{
    IAction, IExecAction, IRegisteredTask, ITaskFolder, ITaskService, TASK_ENUM_HIDDEN,
    TASK_LOGON_INTERACTIVE_TOKEN, TASK_STATE, TASK_TRIGGER_BOOT, TASK_TRIGGER_CUSTOM_TRIGGER_01,
    TASK_TRIGGER_DAILY, TASK_TRIGGER_EVENT, TASK_TRIGGER_IDLE, TASK_TRIGGER_LOGON,
    TASK_TRIGGER_MONTHLY, TASK_TRIGGER_MONTHLYDOW, TASK_TRIGGER_REGISTRATION,
    TASK_TRIGGER_SESSION_STATE_CHANGE, TASK_TRIGGER_TIME, TASK_TRIGGER_TYPE2, TASK_TRIGGER_WEEKLY,
    TaskScheduler,
};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::core::{BSTR, Interface};

use crate::WinError;

fn hr_error(hr: windows::core::Error) -> WinError {
    WinError(hr.code().0 as u32)
}

/// RAII COM initialisation for the current thread (apartment-threaded).
struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn new() -> Self {
        // SAFETY: plain COM init; S_OK / S_FALSE both mean usable for the call.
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

fn var_i32(v: i32) -> VARIANT {
    let mut var = VARIANT::default();
    // SAFETY: plain POD initialisation of the VT_I4 member of the VARIANT
    // union; `VARIANT::default()` already zeroed the whole struct.
    unsafe {
        let inner = &mut *var.Anonymous.Anonymous;
        inner.vt = VT_I4;
        inner.Anonymous.lVal = v;
    }
    var
}

fn bstr_to_string(b: &BSTR) -> String {
    b.to_string()
}

/// Task run state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TaskState {
    #[default]
    Unknown,
    Disabled,
    Queued,
    Ready,
    Running,
    Other(i32),
}

impl TaskState {
    fn from_raw(raw: i32) -> Self {
        match raw {
            0 => TaskState::Unknown,
            1 => TaskState::Disabled,
            2 => TaskState::Queued,
            3 => TaskState::Ready,
            4 => TaskState::Running,
            other => TaskState::Other(other),
        }
    }

    pub fn from_enum(state: TASK_STATE) -> Self {
        Self::from_raw(state.0)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            TaskState::Unknown => "未知",
            TaskState::Disabled => "已禁用",
            TaskState::Queued => "排队中",
            TaskState::Ready => "就绪",
            TaskState::Running => "运行中",
            TaskState::Other(_) => "其他",
        }
    }
}

/// One action of a task (only `Exec` actions carry a program/arguments).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskAction {
    /// `Exec`, `ComHandler`, `ShowMessage` or `SendEmail`.
    pub kind: String,
    pub program: String,
    pub arguments: String,
    pub working_dir: String,
}

/// Simplified trigger description.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskTrigger {
    pub kind: String,
    pub enabled: bool,
    pub start_boundary: String,
    pub repetition_interval: String,
}

/// One registered scheduled task.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScheduledTask {
    /// Task name (last path component).
    pub name: String,
    /// Full task path (e.g. `\Microsoft\Windows\Defrag\ScheduledDefrag`).
    pub path: String,
    pub state: TaskState,
    pub enabled: bool,
    pub author: String,
    pub description: String,
    pub actions: Vec<TaskAction>,
    pub triggers: Vec<TaskTrigger>,
    /// Full task XML (used for export / detail views).
    pub xml: String,
}

impl ScheduledTask {
    /// `true` when the task is auto-started by a logon/boot trigger or has a
    /// schedule trigger (useful for manager grouping).
    pub fn is_auto_start(&self) -> bool {
        self.triggers.iter().any(|t| {
            matches!(
                t.kind.as_str(),
                "登录" | "启动" | "空闲" | "一次" | "每天" | "每周" | "每月" | "每月（按星期）"
            )
        })
    }

    /// Primary command line for display (`program arguments`).
    pub fn command_summary(&self) -> String {
        self.actions
            .iter()
            .find(|a| a.kind == "Exec")
            .map(|a| {
                if a.arguments.is_empty() {
                    a.program.clone()
                } else {
                    format!("{} {}", a.program, a.arguments)
                }
            })
            .unwrap_or_default()
    }
}

fn trigger_kind_label(ty: TASK_TRIGGER_TYPE2) -> &'static str {
    match ty {
        TASK_TRIGGER_EVENT => "事件",
        TASK_TRIGGER_TIME => "一次",
        TASK_TRIGGER_DAILY => "每天",
        TASK_TRIGGER_WEEKLY => "每周",
        TASK_TRIGGER_MONTHLY => "每月",
        TASK_TRIGGER_MONTHLYDOW => "每月（按星期）",
        TASK_TRIGGER_IDLE => "空闲",
        TASK_TRIGGER_REGISTRATION => "注册时",
        TASK_TRIGGER_BOOT => "启动",
        TASK_TRIGGER_LOGON => "登录",
        TASK_TRIGGER_SESSION_STATE_CHANGE => "会话状态变化",
        TASK_TRIGGER_CUSTOM_TRIGGER_01 => "自定义",
        _ => "其他",
    }
}

fn action_kind_label(action: &IAction) -> String {
    if action.cast::<IExecAction>().is_ok() {
        "Exec".to_string()
    } else {
        // Other action types (COM handler / message / mail) are not expanded.
        "Other".to_string()
    }
}

fn read_trigger(trig: &windows::Win32::System::TaskScheduler::ITrigger) -> TaskTrigger {
    let mut out = TaskTrigger::default();
    // SAFETY: all out-parameters are valid local variables; failures on
    // trigger kinds that do not support a property fall back to defaults.
    unsafe {
        let mut ty = TASK_TRIGGER_TYPE2(0);
        if trig.Type(&mut ty).is_ok() {
            out.kind = trigger_kind_label(ty).to_string();
        }
        let mut start = BSTR::new();
        if trig.StartBoundary(&mut start).is_ok() {
            out.start_boundary = bstr_to_string(&start);
        }
        let mut enabled: VARIANT_BOOL = VARIANT_BOOL(0);
        if trig.Enabled(&mut enabled).is_ok() {
            out.enabled = enabled.as_bool();
        }
        if let Ok(rep) = trig.Repetition() {
            let mut interval = BSTR::new();
            if rep.Interval(&mut interval).is_ok() {
                out.repetition_interval = bstr_to_string(&interval);
            }
        }
    }
    out
}

fn read_task(task: &IRegisteredTask) -> ScheduledTask {
    let mut info = ScheduledTask::default();
    // SAFETY: each getter writes into a valid local or returns a value; any
    // individual failure (access denied / stripped task) yields a default.
    unsafe {
        if let Ok(name) = task.Name() {
            info.name = bstr_to_string(&name);
        }
        if let Ok(path) = task.Path() {
            info.path = bstr_to_string(&path);
        }
        if let Ok(state) = task.State() {
            info.state = TaskState::from_enum(state);
        }
        if let Ok(enabled) = task.Enabled() {
            info.enabled = enabled.as_bool();
        }
        if let Ok(xml) = task.Xml() {
            info.xml = bstr_to_string(&xml);
        }
        if let Ok(def) = task.Definition() {
            if let Ok(reg) = def.RegistrationInfo() {
                let mut buf = BSTR::new();
                if reg.Author(&mut buf).is_ok() {
                    info.author = bstr_to_string(&buf);
                }
                let mut buf = BSTR::new();
                if reg.Description(&mut buf).is_ok() {
                    info.description = bstr_to_string(&buf);
                }
            }
            if let Ok(actions) = def.Actions() {
                let mut count = 0i32;
                if actions.Count(&mut count).is_ok() {
                    for i in 1..=count {
                        let Ok(action) = actions.get_Item(i) else {
                            continue;
                        };
                        let mut entry = TaskAction {
                            kind: action_kind_label(&action),
                            ..TaskAction::default()
                        };
                        if let Ok(exec) = action.cast::<IExecAction>() {
                            let mut buf = BSTR::new();
                            if exec.Path(&mut buf).is_ok() {
                                entry.program = bstr_to_string(&buf);
                            }
                            let mut buf = BSTR::new();
                            if exec.Arguments(&mut buf).is_ok() {
                                entry.arguments = bstr_to_string(&buf);
                            }
                            let mut buf = BSTR::new();
                            if exec.WorkingDirectory(&mut buf).is_ok() {
                                entry.working_dir = bstr_to_string(&buf);
                            }
                        }
                        info.actions.push(entry);
                    }
                }
            }
            if let Ok(triggers) = def.Triggers() {
                let mut count = 0i32;
                if triggers.Count(&mut count).is_ok() {
                    for i in 1..=count {
                        if let Ok(trig) = triggers.get_Item(i) {
                            info.triggers.push(read_trigger(&trig));
                        }
                    }
                }
            }
        }
    }
    info
}

fn connect_service() -> Result<ITaskService, WinError> {
    // SAFETY: COM is initialised by the caller's ComGuard; the Task Scheduler
    // 2.0 service is an in-process COM server.
    let service: ITaskService =
        unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER) }
            .map_err(hr_error)?;
    // SAFETY: local machine; empty credentials connect as the current user.
    unsafe {
        service
            .Connect(
                &VARIANT::default(),
                &VARIANT::default(),
                &VARIANT::default(),
                &VARIANT::default(),
            )
            .map_err(hr_error)?;
    }
    Ok(service)
}

fn collect_folder(folder: &ITaskFolder, depth: u32, out: &mut Vec<ScheduledTask>) {
    if depth > 12 || out.len() >= 8192 {
        return;
    }
    // SAFETY: folder handle valid for the duration of this call tree.
    unsafe {
        if let Ok(tasks) = folder.GetTasks(TASK_ENUM_HIDDEN.0) {
            let mut count = 0i32;
            if tasks.Count().is_ok() {
                count = tasks.Count().unwrap_or(0);
            }
            for i in 1..=count {
                if out.len() >= 8192 {
                    break;
                }
                if let Ok(task) = tasks.get_Item(&var_i32(i)) {
                    out.push(read_task(&task));
                }
            }
        }
        if let Ok(subfolders) = folder.GetFolders(0) {
            let count = subfolders.Count().unwrap_or(0);
            for i in 1..=count {
                if let Ok(sub) = subfolders.get_Item(&var_i32(i)) {
                    collect_folder(&sub, depth + 1, out);
                }
            }
        }
    }
}

/// Enumerate every scheduled task in every folder (including hidden tasks).
///
/// Read-only: uses the Task Scheduler COM enumeration API as the current user.
pub fn enumerate_tasks() -> Result<Vec<ScheduledTask>, WinError> {
    let _com = ComGuard::new();
    let service = connect_service()?;
    // SAFETY: service is connected; "\\" is the root folder.
    let root = unsafe { service.GetFolder(&BSTR::from("\\")) }.map_err(hr_error)?;
    let mut out = Vec::new();
    collect_folder(&root, 0, &mut out);
    out.sort_by_key(|a| a.path.to_lowercase());
    Ok(out)
}

fn split_task_path(full: &str) -> Result<(String, String), WinError> {
    if !full.starts_with('\\') {
        return Err(WinError(87)); // ERROR_INVALID_PARAMETER
    }
    let trimmed = full.trim_start_matches('\\');
    if trimmed.is_empty() {
        return Err(WinError(87)); // ERROR_INVALID_PARAMETER
    }
    match trimmed.rfind('\\') {
        Some(pos) => {
            let folder = format!("\\{}", &trimmed[..pos]);
            let name = trimmed[pos + 1..].to_string();
            if name.is_empty() {
                return Err(WinError(87));
            }
            Ok((folder, name))
        }
        None => Ok(("\\".to_string(), trimmed.to_string())),
    }
}

fn get_task(service: &ITaskService, full_path: &str) -> Result<IRegisteredTask, WinError> {
    let (folder_path, name) = split_task_path(full_path)?;
    // SAFETY: service connected; folder + task name resolve the task.
    let folder =
        unsafe { service.GetFolder(&BSTR::from(folder_path.as_str())) }.map_err(hr_error)?;
    // SAFETY: valid folder handle and task name.
    unsafe { folder.GetTask(&BSTR::from(name.as_str())) }.map_err(hr_error)
}

/// Run an existing task now (path like `\Microsoft\Windows\Defrag\ScheduledDefrag`).
pub fn run_task(full_path: &str) -> Result<(), WinError> {
    let _ = split_task_path(full_path)?;
    let _com = ComGuard::new();
    let service = connect_service()?;
    let task = get_task(&service, full_path)?;
    // SAFETY: task handle valid; empty parameter VARIANT.
    unsafe { task.Run(&VARIANT::default()) }.map_err(hr_error)?;
    Ok(())
}

/// Enable or disable an existing task.
pub fn set_task_enabled(full_path: &str, enabled: bool) -> Result<(), WinError> {
    let _ = split_task_path(full_path)?;
    let _com = ComGuard::new();
    let service = connect_service()?;
    let task = get_task(&service, full_path)?;
    // SAFETY: valid task handle; VARIANT_BOOL conversion.
    unsafe { task.SetEnabled(VARIANT_BOOL(if enabled { -1 } else { 0 })) }.map_err(hr_error)?;
    Ok(())
}

/// Delete an existing task by full path.
pub fn delete_task(full_path: &str) -> Result<(), WinError> {
    let _com = ComGuard::new();
    let (folder_path, name) = split_task_path(full_path)?;
    let service = connect_service()?;
    // SAFETY: service connected; folder lookup then DeleteTask(name, 0).
    let folder =
        unsafe { service.GetFolder(&BSTR::from(folder_path.as_str())) }.map_err(hr_error)?;
    unsafe { folder.DeleteTask(&BSTR::from(name.as_str()), 0) }.map_err(hr_error)?;
    Ok(())
}

/// Register (create or update) a task in the root folder from XML.
pub fn register_task_xml(name: &str, xml: &str) -> Result<(), WinError> {
    if name.trim().is_empty() || xml.trim().is_empty() {
        return Err(WinError(87));
    }
    let _com = ComGuard::new();
    let service = connect_service()?;
    // SAFETY: service connected; root folder; TASK_CREATE_OR_UPDATE = 6;
    // interactive-token logon needs no password.
    let folder = unsafe { service.GetFolder(&BSTR::from("\\")) }.map_err(hr_error)?;
    unsafe {
        folder.RegisterTask(
            &BSTR::from(name),
            &BSTR::from(xml),
            6,
            &VARIANT::default(),
            &VARIANT::default(),
            TASK_LOGON_INTERACTIVE_TOKEN,
            &VARIANT::default(),
        )
    }
    .map_err(hr_error)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Task XML builder
// ---------------------------------------------------------------------------

/// Trigger specification for [`TaskSpec::to_xml`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskTriggerSpec {
    /// At user logon (optionally restricted to a user id).
    Logon { user_id: Option<String> },
    /// One-time run at an ISO-8601 local time (`2026-12-31T09:00:00`).
    Once { start: String },
    /// Every N days at `start`.
    Daily { start: String, days_interval: u16 },
    /// Every N weeks on the given days (`MON`, `TUE`, ...).
    Weekly {
        start: String,
        weeks_interval: u16,
        days: Vec<String>,
    },
    /// On day `day_of_month` of every month.
    Monthly { start: String, day_of_month: u16 },
    /// When the computer has been idle.
    Idle,
}

/// Complete description of a task to create.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskSpec {
    pub description: String,
    pub program: String,
    pub arguments: String,
    pub working_dir: String,
    pub triggers: Vec<TaskTriggerSpec>,
    pub highest_privileges: bool,
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn day_tag(day: &str) -> Option<&'static str> {
    match day.trim().to_ascii_uppercase().as_str() {
        "MON" | "MONDAY" | "一" | "周一" => Some("Monday"),
        "TUE" | "TUESDAY" | "二" | "周二" => Some("Tuesday"),
        "WED" | "WEDNESDAY" | "三" | "周三" => Some("Wednesday"),
        "THU" | "THURSDAY" | "四" | "周四" => Some("Thursday"),
        "FRI" | "FRIDAY" | "五" | "周五" => Some("Friday"),
        "SAT" | "SATURDAY" | "六" | "周六" => Some("Saturday"),
        "SUN" | "SUNDAY" | "日" | "天" | "周日" | "周天" => Some("Sunday"),
        _ => None,
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

impl TaskSpec {
    /// Render the task as Task Scheduler 1.2 XML (UTF-16 declaration because
    /// the string is passed to COM as a BSTR).
    pub fn to_xml(&self) -> String {
        let mut triggers = String::new();
        let mut idle = false;
        for t in &self.triggers {
            match t {
                TaskTriggerSpec::Logon { user_id } => {
                    triggers.push_str("<LogonTrigger><Enabled>true</Enabled>");
                    if let Some(u) = user_id.as_deref().filter(|u| !u.is_empty()) {
                        triggers.push_str(&format!("<UserId>{}</UserId>", xml_escape(u)));
                    }
                    triggers.push_str("</LogonTrigger>");
                }
                TaskTriggerSpec::Once { start } => {
                    triggers.push_str(&format!(
                        "<TimeTrigger><StartBoundary>{}</StartBoundary><Enabled>true</Enabled></TimeTrigger>",
                        xml_escape(start)
                    ));
                }
                TaskTriggerSpec::Daily {
                    start,
                    days_interval,
                } => {
                    let n = (*days_interval).max(1);
                    triggers.push_str(&format!(
                        "<CalendarTrigger><StartBoundary>{}</StartBoundary><Enabled>true</Enabled>\
                         <ScheduleByDay><DaysInterval>{n}</DaysInterval></ScheduleByDay></CalendarTrigger>",
                        xml_escape(start)
                    ));
                }
                TaskTriggerSpec::Weekly {
                    start,
                    weeks_interval,
                    days,
                } => {
                    let n = (*weeks_interval).max(1);
                    let mut tags = String::new();
                    for d in days {
                        if let Some(tag) = day_tag(d) {
                            tags.push_str(&format!("<{tag} />"));
                        }
                    }
                    if tags.is_empty() {
                        tags.push_str("<Sunday />");
                    }
                    triggers.push_str(&format!(
                        "<CalendarTrigger><StartBoundary>{}</StartBoundary><Enabled>true</Enabled>\
                         <ScheduleByWeek><DaysOfWeek>{tags}</DaysOfWeek>\
                         <WeeksInterval>{n}</WeeksInterval></ScheduleByWeek></CalendarTrigger>",
                        xml_escape(start)
                    ));
                }
                TaskTriggerSpec::Monthly {
                    start,
                    day_of_month,
                } => {
                    let mut months = String::new();
                    for m in MONTHS {
                        months.push_str(&format!("<{m} />"));
                    }
                    let day = (*day_of_month).clamp(1, 31);
                    triggers.push_str(&format!(
                        "<CalendarTrigger><StartBoundary>{}</StartBoundary><Enabled>true</Enabled>\
                         <ScheduleByMonth><DaysOfMonth><Day>{day}</Day></DaysOfMonth>\
                         <Months>{months}</Months></ScheduleByMonth></CalendarTrigger>",
                        xml_escape(start)
                    ));
                }
                TaskTriggerSpec::Idle => {
                    idle = true;
                    triggers.push_str("<IdleTrigger><Enabled>true</Enabled></IdleTrigger>");
                }
            }
        }
        let run_level = if self.highest_privileges {
            "HighestAvailable"
        } else {
            "LeastPrivilege"
        };
        let idle_settings = if idle {
            "<IdleSettings><Duration>PT10M</Duration><WaitTimeout>PT1H</WaitTimeout><StopOnIdleEnd>false</StopOnIdleEnd></IdleSettings>"
        } else {
            ""
        };
        let args = if self.arguments.is_empty() {
            String::new()
        } else {
            format!("<Arguments>{}</Arguments>", xml_escape(&self.arguments))
        };
        let workdir = if self.working_dir.is_empty() {
            String::new()
        } else {
            format!(
                "<WorkingDirectory>{}</WorkingDirectory>",
                xml_escape(&self.working_dir)
            )
        };
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n\
             <Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n\
             <RegistrationInfo><Description>{desc}</Description></RegistrationInfo>\r\n\
             <Triggers>{triggers}</Triggers>\r\n\
             <Principals><Principal id=\"Author\"><LogonType>InteractiveToken</LogonType>\
             <RunLevel>{run_level}</RunLevel></Principal></Principals>\r\n\
             <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\
             <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\
             <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\
             <StartWhenAvailable>true</StartWhenAvailable><Enabled>true</Enabled>\
             <Hidden>false</Hidden>{idle_settings}</Settings>\r\n\
             <Actions Context=\"Author\"><Exec><Command>{program}</Command>{args}{workdir}</Exec></Actions>\r\n\
             </Task>",
            desc = xml_escape(&self.description),
            triggers = triggers,
            run_level = run_level,
            idle_settings = idle_settings,
            program = xml_escape(&self.program),
            args = args,
            workdir = workdir,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerates_real_tasks_recursively() {
        let tasks = enumerate_tasks().expect("Task Scheduler enumeration");
        assert!(!tasks.is_empty(), "expected at least one scheduled task");
        // Every task has a name, an absolute path and a known state label.
        for t in &tasks {
            assert!(!t.name.is_empty(), "{:?}", t);
            assert!(
                t.path.starts_with('\\'),
                "path should be rooted: {:?}",
                t.path
            );
            assert!(!t.state.label_zh().is_empty());
        }
        // Tasks are sorted case-insensitively by path.
        let mut sorted = tasks.clone();
        sorted.sort_by_key(|a| a.path.to_lowercase());
        assert_eq!(tasks, sorted);
        // At least one task carries an executable action somewhere in the tree.
        assert!(
            tasks
                .iter()
                .any(|t| t.actions.iter().any(|a| a.kind == "Exec"))
        );
    }

    #[test]
    fn task_paths_are_validated() {
        assert_eq!(
            split_task_path(r"\Microsoft\Windows\Defrag\ScheduledDefrag").unwrap(),
            (
                r"\Microsoft\Windows\Defrag".to_string(),
                "ScheduledDefrag".to_string()
            )
        );
        assert_eq!(
            split_task_path(r"\RootTask").unwrap(),
            (r"\".to_string(), "RootTask".to_string())
        );
        assert!(split_task_path("NoFolder").is_err());
        assert!(split_task_path(r"\OnlyTrailing\").is_err());
        // Mutating helpers reject malformed paths before touching the service.
        assert_eq!(run_task("NoFolder").unwrap_err().0, 87);
        assert_eq!(delete_task("NoFolder").unwrap_err().0, 87);
        assert_eq!(set_task_enabled("NoFolder", false).unwrap_err().0, 87);
        // Deleting a non-existent task of a valid shape fails cleanly.
        assert!(delete_task(r"\WinAtelier-NoSuchTask-xyz").is_err());
    }

    #[test]
    fn xml_builder_covers_all_trigger_kinds_and_escapes() {
        let spec = TaskSpec {
            description: "Test <task> & \"quotes\"".to_string(),
            program: r"C:\Program Files\WinAtelier\winatelier.exe".to_string(),
            arguments: "--flag a&b".to_string(),
            working_dir: r"C:\Temp".to_string(),
            triggers: vec![
                TaskTriggerSpec::Logon {
                    user_id: Some("DOMAIN\\user".to_string()),
                },
                TaskTriggerSpec::Once {
                    start: "2026-12-31T09:00:00".to_string(),
                },
                TaskTriggerSpec::Daily {
                    start: "2026-12-20T08:00:00".to_string(),
                    days_interval: 2,
                },
                TaskTriggerSpec::Weekly {
                    start: "2026-12-21T10:00:00".to_string(),
                    weeks_interval: 3,
                    days: vec!["MON".into(), "FRI".into(), "bogus".into()],
                },
                TaskTriggerSpec::Monthly {
                    start: "2026-12-25T07:30:00".to_string(),
                    day_of_month: 25,
                },
                TaskTriggerSpec::Idle,
            ],
            highest_privileges: true,
        };
        let xml = spec.to_xml();
        assert!(xml.contains("encoding=\"UTF-16\""));
        assert!(xml.contains("<LogonTrigger>"));
        assert!(xml.contains("<UserId>DOMAIN\\user</UserId>"));
        assert!(xml.contains("<TimeTrigger><StartBoundary>2026-12-31T09:00:00</StartBoundary>"));
        assert!(xml.contains("<DaysInterval>2</DaysInterval>"));
        assert!(xml.contains("<Monday />") && xml.contains("<Friday />"));
        assert!(!xml.contains("<bogus"));
        assert!(xml.contains("<WeeksInterval>3</WeeksInterval>"));
        assert!(xml.contains("<Day>25</Day>"));
        assert!(xml.contains("<December />"));
        assert!(!xml.contains("<IdleDetails>"));
        assert!(xml.contains("<IdleTrigger>") && xml.contains("<Duration>PT10M</Duration>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains("Test &lt;task&gt; &amp; &quot;quotes&quot;"));
        assert!(xml.contains("--flag a&amp;b"));
        assert!(xml.contains("<Command>C:\\Program Files\\WinAtelier\\winatelier.exe</Command>"));
        // Empty trigger list still renders a valid empty <Triggers> element.
        let minimal = TaskSpec::default();
        let xml = minimal.to_xml();
        assert!(xml.contains("<Triggers></Triggers>"));
        assert!(xml.contains("<RunLevel>LeastPrivilege</RunLevel>"));
    }

    #[test]
    fn labels_and_summaries() {
        assert_eq!(TaskState::from_raw(3).label_zh(), "就绪");
        assert_eq!(TaskState::from_raw(1), TaskState::Disabled);
        assert_eq!(TaskState::from_raw(4), TaskState::Running);
        assert_eq!(TaskState::from_raw(99), TaskState::Other(99));
        let task = ScheduledTask {
            actions: vec![TaskAction {
                kind: "Exec".into(),
                program: "cmd.exe".into(),
                arguments: "/c echo hi".into(),
                working_dir: String::new(),
            }],
            triggers: vec![TaskTrigger {
                kind: "登录".into(),
                enabled: true,
                ..TaskTrigger::default()
            }],
            ..ScheduledTask::default()
        };
        assert_eq!(task.command_summary(), "cmd.exe /c echo hi");
        assert!(task.is_auto_start());
    }
}
