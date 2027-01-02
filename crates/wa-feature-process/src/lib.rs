//! wa-feature-process — process management feature (M1 + full control set).
//!
//! Owns the process feature: takes snapshots through `wa-win`, keeps the CPU
//! sampler and rollback journal from `wa-engine`, and exposes plain commands
//! for the UI (through `wa-app`). No UI or Windows calls live here directly
//! except through the `wa-win` safe wrappers.

use std::path::PathBuf;

use wa_core::{
    ChangeField, ChangeRecord, GpuPriority, IoPriority, MemoryPriority, PriorityClass, ProcessKey,
    ProcessRow,
};
use wa_engine::{CpuSampler, RollbackJournal};
use wa_feature_api::{CommandDef, Feature};

pub mod engine;
pub use engine::{EngineRunner, EngineStats, smart_trim_now};

const COMMANDS: &[CommandDef] = &[
    CommandDef {
        id: "process.list",
        title_zh: "进程列表",
        title_en: "Process list",
    },
    CommandDef {
        id: "process.set_priority",
        title_zh: "设置优先级",
        title_en: "Set priority class",
    },
    CommandDef {
        id: "process.set_affinity",
        title_zh: "设置 CPU 亲和性",
        title_en: "Set CPU affinity",
    },
    CommandDef {
        id: "process.set_attributes",
        title_zh: "设置 I/O / 内存 / 能效 / GPU 等属性",
        title_en: "Set I/O, memory, efficiency, GPU attributes",
    },
    CommandDef {
        id: "process.actions",
        title_zh: "结束 / 挂起 / 恢复 / 整理",
        title_en: "Terminate / suspend / resume / trim",
    },
    CommandDef {
        id: "process.undo_last",
        title_zh: "撤销上次改动",
        title_en: "Undo last change",
    },
];

pub struct ProcessFeature;

impl Feature for ProcessFeature {
    fn id(&self) -> &'static str {
        "process"
    }
    fn title_zh(&self) -> &'static str {
        "进程管理"
    }
    fn title_en(&self) -> &'static str {
        "Processes"
    }
    fn commands(&self) -> &'static [CommandDef] {
        COMMANDS
    }
}

/// A read-only snapshot of what the UI needs after one refresh.
pub struct ProcessService {
    sampler: CpuSampler,
    prev_io: std::collections::HashMap<ProcessKey, u64>,
    prev_io_at: Option<std::time::Instant>,
    cpu_count: u32,
    rows: Vec<ProcessRow>,
    journal: RollbackJournal,
    /// When set, `refresh()` merges the extended attributes of this process
    /// into its row (and exposes its command line) for the detail panel.
    detail_key: Option<ProcessKey>,
    detail_cmdline: Option<String>,
}

impl ProcessService {
    pub fn new(journal_path: impl Into<PathBuf>) -> Self {
        let cpu_count = wa_win::active_processor_count();
        Self {
            sampler: CpuSampler::new(cpu_count),
            prev_io: std::collections::HashMap::new(),
            prev_io_at: None,
            cpu_count,
            rows: Vec::new(),
            journal: RollbackJournal::load(journal_path),
            detail_key: None,
            detail_cmdline: None,
        }
    }

    pub fn cpu_count(&self) -> u32 {
        self.cpu_count
    }

    pub fn rows(&self) -> &[ProcessRow] {
        &self.rows
    }

    pub fn journal(&self) -> &RollbackJournal {
        &self.journal
    }

    pub fn active_undo_count(&self) -> usize {
        self.journal.active_count()
    }

    pub fn last_active_record(&self) -> Option<ChangeRecord> {
        self.journal.last_active().cloned()
    }

    /// All change records (newest first) for the undo history picker.
    pub fn undo_records(&self) -> Vec<ChangeRecord> {
        self.journal.entries().iter().rev().cloned().collect()
    }

    /// Auto-detected hybrid CPU masks: `(p_core_mask, e_core_mask, is_hybrid)`.
    pub fn hybrid_cpu_masks(&self) -> (u64, u64, bool) {
        wa_win::cpu_hybrid_masks()
    }

    /// Bitmask of primary physical-core threads (disabling SMT / Hyper-Threading).
    pub fn smt_keep_mask(&self) -> u64 {
        wa_win::smt_keep_mask()
    }

    /// Choose which process gets its extended attributes refreshed (or none)
    /// and hydrate its extended fields immediately so the detail panel never
    /// waits for the next 1.2 s tick.
    pub fn set_detail_target(&mut self, key: Option<ProcessKey>) {
        if self.detail_key != key {
            self.detail_key = key;
            self.detail_cmdline = None;
        }
        if let Some(k) = key
            && let Some(row) = self.rows.iter_mut().find(|r| r.key == k)
            && let Some(d) = wa_win::query_detail(k.pid)
        {
            row.io_priority = d.io_priority;
            row.memory_priority = d.memory_priority;
            row.efficiency_mode = d.efficiency_mode;
            row.gpu_priority = d.gpu_priority;
            row.thread_boost_disabled = d.thread_boost_disabled;
            row.cpu_sets = d.cpu_sets;
            row.session_id = d.session_id;
            self.detail_cmdline = d.cmdline;
        }
    }

    /// Command line of the current detail target (when readable).
    pub fn detail_cmdline(&self) -> Option<&str> {
        self.detail_cmdline.as_deref()
    }

    pub fn row(&self, key: &ProcessKey) -> Option<&ProcessRow> {
        self.rows.iter().find(|r| r.key == *key)
    }

    /// Take a new snapshot of all processes and update CPU%.
    pub fn refresh(&mut self) -> usize {
        self.apply_snapshot(wa_win::snapshot_processes())
    }

    /// Apply a pre-collected process snapshot (allows UI to collect Win32
    /// snapshots off the UI thread with zero main-thread stalls).
    pub fn apply_snapshot(&mut self, snapshot: Vec<wa_win::WinProcess>) -> usize {
        let times: Vec<(ProcessKey, u64)> = snapshot
            .iter()
            .map(|p| (p.key(), p.cpu_time_100ns))
            .collect();
        let cpu = self.sampler.sample(&times);

        let now = std::time::Instant::now();
        let dt_secs = self
            .prev_io_at
            .map(|t| now.saturating_duration_since(t).as_secs_f64())
            .filter(|&dt| dt >= 0.05);
        let mut next_io = std::collections::HashMap::with_capacity(snapshot.len());
        let mut io_rates = std::collections::HashMap::with_capacity(snapshot.len());
        for p in &snapshot {
            let key = p.key();
            next_io.insert(key, p.io_bytes);
            if let (Some(dt), Some(&prev)) = (dt_secs, self.prev_io.get(&key)) {
                let delta = p.io_bytes.saturating_sub(prev);
                io_rates.insert(key, ((delta as f64) / dt).round() as u64);
            }
        }
        self.prev_io = next_io;
        self.prev_io_at = Some(now);

        let mut rows: Vec<ProcessRow> = snapshot
            .into_iter()
            .map(|p| {
                let key = p.key();
                ProcessRow {
                    key,
                    name: p.name,
                    path: p.path,
                    priority: p.priority_raw.and_then(PriorityClass::from_win32_value),
                    affinity_mask: p.affinity_mask,
                    threads: p.threads,
                    cpu_percent: cpu.get(&key).copied().unwrap_or(0.0),
                    disk_bytes_per_sec: io_rates.get(&key).copied().unwrap_or(0),
                    working_set_bytes: p.working_set_bytes,
                    private_bytes: p.private_bytes,
                    io_priority: None,
                    memory_priority: None,
                    efficiency_mode: p.efficiency_mode,
                    gpu_priority: None,
                    thread_boost_disabled: None,
                    cpu_sets: None,
                    session_id: None,
                }
            })
            .collect();
        rows.sort_by_cached_key(|r| (r.name.to_lowercase(), r.key.pid));

        if let Some(key) = self.detail_key
            && let Some(row) = rows.iter_mut().find(|r| r.key == key)
        {
            if let Some(d) = wa_win::query_detail(key.pid) {
                row.io_priority = d.io_priority;
                row.memory_priority = d.memory_priority;
                row.efficiency_mode = d.efficiency_mode;
                row.gpu_priority = d.gpu_priority;
                row.thread_boost_disabled = d.thread_boost_disabled;
                row.cpu_sets = d.cpu_sets;
                row.session_id = d.session_id;
                self.detail_cmdline = d.cmdline;
            } else {
                self.detail_cmdline = None;
            }
        } else {
            self.detail_cmdline = None;
        }

        self.rows = rows;
        self.rows.len()
    }

    fn fresh_process(&mut self, key: &ProcessKey) -> Result<wa_win::WinProcess, String> {
        let fresh = wa_win::query_process(key.pid)
            .ok_or_else(|| format!("找不到进程 PID {}（它可能已经退出）", key.pid))?;
        if key.created == 0 || fresh.created != key.created {
            return Err("进程身份已变化（PID 被复用或创建时间读不到），请先刷新再选它".into());
        }
        Ok(fresh)
    }

    fn record_change(
        &mut self,
        key: &ProcessKey,
        name: &str,
        field: ChangeField,
        old_value: u64,
        new_value: u64,
    ) -> Result<u64, String> {
        let rec = self
            .journal
            .record(*key, name.to_string(), field, old_value, new_value)
            .map_err(|e| format!("写入回滚日志失败：{e}"))?;
        Ok(rec.id)
    }

    /// Change one process's priority class. Verifies identity (PID reuse guard),
    /// writes the change and its old value to the rollback journal, then reads
    /// the value back from Windows to prove the change took effect.
    pub fn apply_priority(
        &mut self,
        key: &ProcessKey,
        class: PriorityClass,
    ) -> Result<String, String> {
        let fresh = self.fresh_process(key)?;
        let old_raw = fresh
            .priority_raw
            .ok_or_else(|| "无法读取该进程的优先级（权限不足）".to_string())?;
        let old = PriorityClass::from_win32_value(old_raw)
            .ok_or_else(|| format!("当前优先级是未知值 {old_raw:#x}"))?;
        let name = self.display_name(key, &fresh.name);
        if old == class {
            return Ok(format!(
                "「{name}」的优先级已经是「{}」，没有改动",
                class.label_zh()
            ));
        }

        wa_win::set_priority_class(key.pid, class).map_err(|e| format!("设置优先级失败：{e}"))?;
        let readback =
            wa_win::get_priority_class(key.pid).map_err(|e| format!("设置后读回失败：{e}"))?;
        if readback != class.win32_value() {
            return Err(format!(
                "设置后读回不一致：期望 {:#x}，实际 {readback:#x}",
                class.win32_value()
            ));
        }

        let rec_id = self.record_change(
            key,
            &name,
            ChangeField::PriorityClass,
            old_raw as u64,
            class.win32_value() as u64,
        )?;
        Ok(format!(
            "已把 {name} (PID {}) 的优先级：{} → {}，已读回确认（回滚记录 #{rec_id}）",
            key.pid,
            old.label_zh(),
            class.label_zh()
        ))
    }

    /// Change one process's processor affinity mask. `mask` is a raw CPU mask.
    pub fn apply_affinity(&mut self, key: &ProcessKey, mask: u64) -> Result<String, String> {
        if mask == 0 {
            return Err("亲和性掩码不能是 0（那样该进程没有 CPU 可用）".into());
        }
        let allowed = if self.cpu_count >= 64 {
            u64::MAX
        } else {
            (1u64 << self.cpu_count) - 1
        };
        if mask & !allowed != 0 {
            return Err(format!(
                "掩码 {mask:#x} 超出本机可用的 CPU（{0} 个逻辑处理器，允许最大 {allowed:#x}）",
                self.cpu_count
            ));
        }

        let fresh = self.fresh_process(key)?;
        let old_mask = fresh
            .affinity_mask
            .ok_or_else(|| "无法读取该进程的亲和性（权限不足）".to_string())?;
        let name = self.display_name(key, &fresh.name);
        if old_mask == mask {
            return Ok(format!("「{name}」的亲和性已经是 {mask:#x}，没有改动"));
        }

        wa_win::set_process_affinity(key.pid, mask).map_err(|e| format!("设置亲和性失败：{e}"))?;
        let readback =
            wa_win::get_process_affinity(key.pid).map_err(|e| format!("设置后读回失败：{e}"))?;
        if readback != mask {
            return Err(format!(
                "设置后读回不一致：期望 {mask:#x}，实际 {readback:#x}"
            ));
        }

        let rec_id = self.record_change(key, &name, ChangeField::AffinityMask, old_mask, mask)?;
        Ok(format!(
            "已把 {name} (PID {}) 的亲和性：{old_mask:#x} → {mask:#x}，已读回确认（回滚记录 #{rec_id}）",
            key.pid
        ))
    }

    /// Apply one extended attribute with identity check, read-back and journal.
    #[allow(clippy::too_many_arguments)]
    fn apply_ext<T: PartialEq>(
        &mut self,
        key: &ProcessKey,
        field: ChangeField,
        label: &str,
        target: T,
        to_raw: impl Fn(&T) -> u64,
        describe: impl Fn(&T) -> String,
        setter: impl FnOnce(u32, &T) -> Result<(), wa_win::WinError>,
        reader: impl Fn(&wa_win::ProcessDetail) -> Option<T>,
    ) -> Result<String, String> {
        let fresh = self.fresh_process(key)?;
        let name = self.display_name(key, &fresh.name);
        let detail = wa_win::query_detail(key.pid)
            .ok_or_else(|| "无法读取该进程的扩展属性（权限不足）".to_string())?;
        let old = reader(&detail);
        if old.as_ref() == Some(&target) {
            return Ok(format!(
                "「{name}」的{label}已经是「{}」，没有改动",
                describe(&target)
            ));
        }
        setter(key.pid, &target).map_err(|e| format!("设置{label}失败：{e}"))?;
        let back = wa_win::query_detail(key.pid).and_then(|d| reader(&d));
        if let Some(ref actual) = back
            && actual != &target
        {
            return Err(format!(
                "设置{label}后读回不一致：期望 {}，实际 {}",
                describe(&target),
                describe(actual)
            ));
        }
        if let Some(old_val) = old {
            let rec_id =
                self.record_change(key, &name, field, to_raw(&old_val), to_raw(&target))?;
            Ok(format!(
                "已把 {name} (PID {}) 的{label}：{} → {}，已读回确认（回滚记录 #{rec_id}）",
                key.pid,
                describe(&old_val),
                describe(&target)
            ))
        } else {
            Ok(format!(
                "已把 {name} (PID {}) 的{label}设为「{}」",
                key.pid,
                describe(&target)
            ))
        }
    }

    pub fn apply_io_priority(
        &mut self,
        key: &ProcessKey,
        priority: IoPriority,
    ) -> Result<String, String> {
        self.apply_ext(
            key,
            ChangeField::IoPriority,
            "I/O 优先级",
            priority,
            |p| p.win32_value() as u64,
            |p| p.label_zh().to_string(),
            |pid, p| wa_win::set_io_priority(pid, *p),
            |d| d.io_priority,
        )
    }

    pub fn apply_memory_priority(
        &mut self,
        key: &ProcessKey,
        priority: MemoryPriority,
    ) -> Result<String, String> {
        self.apply_ext(
            key,
            ChangeField::MemoryPriority,
            "内存优先级",
            priority,
            |p| p.win32_value() as u64,
            |p| p.label_zh().to_string(),
            |pid, p| wa_win::set_memory_priority(pid, *p),
            |d| d.memory_priority,
        )
    }

    pub fn apply_efficiency_mode(
        &mut self,
        key: &ProcessKey,
        enabled: bool,
    ) -> Result<String, String> {
        let mut msg = self.apply_ext(
            key,
            ChangeField::EfficiencyMode,
            "能效模式",
            enabled,
            |b| u64::from(*b),
            |b| if *b { "开启".into() } else { "关闭".into() },
            |pid, b| wa_win::set_efficiency_mode(pid, *b),
            |d| d.efficiency_mode,
        )?;
        if !wa_win::efficiency_mode_supported() {
            msg.push_str("（本机开不了 EcoQoS，已降为低优先级）");
        }
        Ok(msg)
    }

    pub fn apply_thread_boost_disabled(
        &mut self,
        key: &ProcessKey,
        disabled: bool,
    ) -> Result<String, String> {
        self.apply_ext(
            key,
            ChangeField::ThreadBoost,
            "线程动态提升",
            disabled,
            |b| u64::from(*b),
            |b| if *b { "禁用".into() } else { "启用".into() },
            |pid, b| wa_win::set_thread_boost_disabled(pid, *b),
            |d| d.thread_boost_disabled,
        )
    }

    pub fn apply_gpu_priority(
        &mut self,
        key: &ProcessKey,
        priority: GpuPriority,
    ) -> Result<String, String> {
        self.apply_ext(
            key,
            ChangeField::GpuPriority,
            "GPU 优先级",
            priority,
            |p| p.win32_value() as u64,
            |p| p.label_zh().to_string(),
            |pid, p| wa_win::set_gpu_priority(pid, *p),
            |d| d.gpu_priority,
        )
    }

    pub fn apply_cpu_sets(&mut self, key: &ProcessKey, mask: u64) -> Result<String, String> {
        let allowed = if self.cpu_count >= 64 {
            u64::MAX
        } else {
            (1u64 << self.cpu_count) - 1
        };
        if mask & !allowed != 0 {
            return Err(format!("CPU Sets 掩码 {mask:#x} 超出本机逻辑处理器范围"));
        }
        self.apply_ext(
            key,
            ChangeField::CpuSets,
            "CPU Sets",
            mask,
            |m| *m,
            |m| format!("{m:#x}"),
            |pid, m| wa_win::set_cpu_sets(pid, *m),
            |d| d.cpu_sets,
        )
    }

    /// Undo the most recent change that is still active (in reverse order).
    pub fn undo_last(&mut self) -> Result<String, String> {
        let rec = self
            .journal
            .last_active()
            .cloned()
            .ok_or_else(|| "没有可撤销的改动".to_string())?;
        self.revert_record(&rec)
    }

    /// Undo a single change record by ID.
    pub fn undo_record(&mut self, id: u64) -> Result<String, String> {
        let rec = self
            .journal
            .entries()
            .iter()
            .find(|e| e.id == id)
            .cloned()
            .ok_or_else(|| format!("找不到编号 #{id} 的改动记录"))?;
        if rec.undone {
            return Err(format!("记录 #{id} 已经被撤销"));
        }
        self.revert_record(&rec)
    }

    /// Revert every active change from the newest down to `target_id` (inclusive).
    pub fn undo_to(&mut self, target_id: u64) -> Result<String, String> {
        let targets: Vec<ChangeRecord> = self
            .journal
            .entries()
            .iter()
            .rev()
            .filter(|e| !e.undone && e.id >= target_id)
            .cloned()
            .collect();
        if targets.is_empty() {
            return Err("没有可回滚的改动记录".into());
        }
        let mut reverted = 0usize;
        let mut skipped: Vec<String> = Vec::new();
        for rec in &targets {
            match self.revert_record(rec) {
                Ok(_) => reverted += 1,
                Err(e) => skipped.push(format!("#{} {}：{e}", rec.id, rec.name)),
            }
        }
        if reverted == 0 {
            return Err(format!(
                "未能回滚任何记录：{}",
                skipped.first().map(String::as_str).unwrap_or("未知错误")
            ));
        }
        if skipped.is_empty() {
            Ok(format!(
                "已回滚至 #{}（共恢复 {} 项改动）",
                target_id, reverted
            ))
        } else {
            Ok(format!(
                "已恢复 {} 项改动，跳过 {} 项（例如：{}）",
                reverted,
                skipped.len(),
                skipped[0]
            ))
        }
    }

    /// Remove already-undone entries from the rollback journal.
    pub fn clear_undone_records(&mut self) -> Result<String, String> {
        let n = self
            .journal
            .clear_undone()
            .map_err(|e| format!("清理历史记录失败：{e}"))?;
        Ok(format!("已清理 {n} 条已撤销记录"))
    }

    fn revert_record(&mut self, rec: &ChangeRecord) -> Result<String, String> {
        let fresh = wa_win::query_process(rec.key.pid)
            .ok_or_else(|| format!("找不到进程 PID {}，无法回滚", rec.key.pid))?;
        if rec.key.created == 0 || fresh.created != rec.key.created {
            return Err("原进程已退出或 PID 已被复用，不能按原身份回滚".into());
        }

        let pid = rec.key.pid;
        match rec.field {
            ChangeField::PriorityClass => {
                let old = PriorityClass::from_win32_value(rec.old_value as u32)
                    .ok_or_else(|| format!("回滚记录里的旧优先级无效：{:#x}", rec.old_value))?;
                wa_win::set_priority_class(pid, old).map_err(|e| format!("回滚优先级失败：{e}"))?;
                let back =
                    wa_win::get_priority_class(pid).map_err(|e| format!("回滚后读回失败：{e}"))?;
                if back != rec.old_value as u32 {
                    return Err(format!(
                        "回滚后读回不一致：期望 {:#x}，实际 {back:#x}",
                        rec.old_value
                    ));
                }
            }
            ChangeField::AffinityMask => {
                wa_win::set_process_affinity(pid, rec.old_value)
                    .map_err(|e| format!("回滚亲和性失败：{e}"))?;
                let back = wa_win::get_process_affinity(pid)
                    .map_err(|e| format!("回滚后读回失败：{e}"))?;
                if back != rec.old_value {
                    return Err(format!(
                        "回滚后读回不一致：期望 {:#x}，实际 {back:#x}",
                        rec.old_value
                    ));
                }
            }
            ChangeField::IoPriority => {
                let old = IoPriority::from_win32_value(rec.old_value as u32)
                    .ok_or_else(|| "回滚记录里的旧 I/O 优先级无效".to_string())?;
                wa_win::set_io_priority(pid, old)
                    .map_err(|e| format!("回滚 I/O 优先级失败：{e}"))?;
                let back = wa_win::query_detail(pid).and_then(|d| d.io_priority);
                if back != Some(old) {
                    return Err("回滚 I/O 优先级后读回不一致".into());
                }
            }
            ChangeField::MemoryPriority => {
                let old = MemoryPriority::from_win32_value(rec.old_value as u32)
                    .ok_or_else(|| "回滚记录里的旧内存优先级无效".to_string())?;
                wa_win::set_memory_priority(pid, old)
                    .map_err(|e| format!("回滚内存优先级失败：{e}"))?;
                let back = wa_win::query_detail(pid).and_then(|d| d.memory_priority);
                if back != Some(old) {
                    return Err("回滚内存优先级后读回不一致".into());
                }
            }
            ChangeField::EfficiencyMode => {
                let old = rec.old_value != 0;
                wa_win::set_efficiency_mode(pid, old)
                    .map_err(|e| format!("回滚能效模式失败：{e}"))?;
                let back = wa_win::query_detail(pid).and_then(|d| d.efficiency_mode);
                if back != Some(old) {
                    return Err("回滚能效模式后读回不一致".into());
                }
            }
            ChangeField::ThreadBoost => {
                let old = rec.old_value != 0;
                wa_win::set_thread_boost_disabled(pid, old)
                    .map_err(|e| format!("回滚线程动态提升失败：{e}"))?;
                let back = wa_win::query_detail(pid).and_then(|d| d.thread_boost_disabled);
                if back != Some(old) {
                    return Err("回滚线程动态提升后读回不一致".into());
                }
            }
            ChangeField::CpuSets => {
                wa_win::set_cpu_sets(pid, rec.old_value)
                    .map_err(|e| format!("回滚 CPU Sets 失败：{e}"))?;
                let back = wa_win::query_detail(pid).and_then(|d| d.cpu_sets);
                if back != Some(rec.old_value) {
                    return Err("回滚 CPU Sets 后读回不一致".into());
                }
            }
            ChangeField::GpuPriority => {
                let old = GpuPriority::from_win32_value(rec.old_value as i32)
                    .ok_or_else(|| "回滚记录里的旧 GPU 优先级无效".to_string())?;
                wa_win::set_gpu_priority(pid, old)
                    .map_err(|e| format!("回滚 GPU 优先级失败：{e}"))?;
                let back = wa_win::query_detail(pid).and_then(|d| d.gpu_priority);
                if back != Some(old) {
                    return Err("回滚 GPU 优先级后读回不一致".into());
                }
            }
        }

        self.journal
            .mark_undone(rec.id)
            .map_err(|e| format!("更新回滚日志失败：{e}"))?;
        Ok(format!(
            "已回滚 #{}：{} 的{}恢复为 {}",
            rec.id,
            rec.name,
            rec.field.label_zh(),
            ChangeRecord::describe_value(rec.field, rec.old_value)
        ))
    }

    // --- one-shot actions ----------------------------------------------------

    /// Forcibly terminate a process (identity checked first).
    pub fn terminate(&mut self, key: &ProcessKey) -> Result<String, String> {
        let fresh = self.fresh_process(key)?;
        let name = self.display_name(key, &fresh.name);
        wa_win::terminate_process(key.pid).map_err(|e| format!("结束进程失败：{e}"))?;
        Ok(format!("已结束 {name} (PID {})", key.pid))
    }

    /// Graceful close (WM_CLOSE) with fallback termination after 5 s.
    pub fn close_gracefully(&mut self, key: &ProcessKey) -> Result<String, String> {
        let fresh = self.fresh_process(key)?;
        let name = self.display_name(key, &fresh.name);
        wa_win::graceful_close(key.pid, 5000).map_err(|e| format!("关闭进程失败：{e}"))?;
        Ok(format!("已请求 {name} (PID {}) 优雅退出", key.pid))
    }

    pub fn suspend(&mut self, key: &ProcessKey) -> Result<String, String> {
        let fresh = self.fresh_process(key)?;
        let name = self.display_name(key, &fresh.name);
        wa_win::suspend_process(key.pid).map_err(|e| format!("挂起进程失败：{e}"))?;
        Ok(format!("已挂起 {name} (PID {})", key.pid))
    }

    pub fn resume(&mut self, key: &ProcessKey) -> Result<String, String> {
        let fresh = self.fresh_process(key)?;
        let name = self.display_name(key, &fresh.name);
        wa_win::resume_process(key.pid).map_err(|e| format!("恢复进程失败：{e}"))?;
        Ok(format!("已恢复 {name} (PID {})", key.pid))
    }

    pub fn trim(&mut self, key: &ProcessKey) -> Result<String, String> {
        let fresh = self.fresh_process(key)?;
        let name = self.display_name(key, &fresh.name);
        wa_win::trim_process(key.pid).map_err(|e| format!("整理内存失败：{e}"))?;
        Ok(format!("已整理 {name} (PID {}) 的工作集", key.pid))
    }

    fn display_name(&self, key: &ProcessKey, fallback: &str) -> String {
        self.rows
            .iter()
            .find(|r| r.key == *key)
            .map(|r| r.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| fallback.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    fn wait_for_row(service: &mut ProcessService, pid: u32) -> ProcessKey {
        for _ in 0..50 {
            service.refresh();
            if let Some(row) = service.rows().iter().find(|r| r.key.pid == pid) {
                return row.key;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("child pid {pid} never appeared in snapshot");
    }

    #[test]
    fn m1_acceptance_priority_affinity_roundtrip_and_rollback() {
        let mut child = Command::new("cmd.exe")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn test child");
        let pid = child.id();

        let dir =
            std::env::temp_dir().join(format!("wa-feature-process-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut service = ProcessService::new(dir.join("rollback.json"));
        let key = wait_for_row(&mut service, pid);

        let original_priority = wa_win::get_priority_class(pid).unwrap();
        let original_affinity = wa_win::get_process_affinity(pid).unwrap();

        // 1) PriorityClass -> pick a value distinct from original_priority
        //    (CI runners may launch child processes at BelowNormal).
        let target_priority = if original_priority == PriorityClass::BelowNormal.win32_value() {
            PriorityClass::Normal
        } else {
            PriorityClass::BelowNormal
        };
        let msg = service.apply_priority(&key, target_priority).unwrap();
        assert!(msg.contains(target_priority.label_zh()), "{msg}");
        assert_eq!(
            wa_win::get_priority_class(pid).unwrap(),
            target_priority.win32_value()
        );

        // 2) Affinity -> pick a single-core mask distinct from original_affinity
        //    (e.g. 0x1 works on 2-vCPU CI runners where original_affinity is 0x3).
        let target_affinity = if original_affinity != 0x1 {
            0x1
        } else {
            original_affinity
        };
        let expected_undos = if target_affinity != original_affinity {
            service.apply_affinity(&key, target_affinity).unwrap();
            assert_eq!(wa_win::get_process_affinity(pid).unwrap(), target_affinity);
            2
        } else {
            1
        };

        assert_eq!(service.active_undo_count(), expected_undos);

        // 3) Undo affinity (if changed) then undo priority.
        if expected_undos == 2 {
            service.undo_last().unwrap();
            assert_eq!(
                wa_win::get_process_affinity(pid).unwrap(),
                original_affinity
            );
        }
        service.undo_last().unwrap();
        assert_eq!(wa_win::get_priority_class(pid).unwrap(), original_priority);
        assert_eq!(service.active_undo_count(), 0);

        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extended_attributes_roundtrip_and_undo() {
        let mut child = Command::new("cmd.exe")
            .args(["/C", "ping -n 30 127.0.0.1 > nul"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn test child");
        let pid = child.id();
        let dir = std::env::temp_dir().join(format!("wa-feature-ext-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut service = ProcessService::new(dir.join("rollback.json"));
        let key = wait_for_row(&mut service, pid);
        std::thread::sleep(Duration::from_millis(150));
        // Sandboxes / CI runners may launch children at IDLE or Low I/O priority;
        // normalise and record the baseline so roundtrip + undo is deterministic.
        wa_win::set_priority_class(pid, PriorityClass::Normal).unwrap();
        let _ = wa_win::set_io_priority(pid, IoPriority::Normal);

        let before = wa_win::query_detail(pid).unwrap();
        let orig_io = before.io_priority.unwrap_or(IoPriority::Normal);
        let target_io = if orig_io == IoPriority::Low {
            IoPriority::VeryLow
        } else {
            IoPriority::Low
        };
        let orig_mem = before.memory_priority.unwrap_or(MemoryPriority::Normal);
        let target_mem = if orig_mem == MemoryPriority::BelowNormal {
            MemoryPriority::Low
        } else {
            MemoryPriority::BelowNormal
        };
        let orig_gpu = before.gpu_priority;
        let has_gpu = orig_gpu.is_some();
        let target_gpu = if orig_gpu == Some(GpuPriority::BelowNormal) {
            GpuPriority::Normal
        } else {
            GpuPriority::BelowNormal
        };

        service.apply_io_priority(&key, target_io).unwrap();
        service.apply_memory_priority(&key, target_mem).unwrap();
        if has_gpu {
            service.apply_gpu_priority(&key, target_gpu).unwrap();
        }
        service.apply_efficiency_mode(&key, true).unwrap();
        service.apply_thread_boost_disabled(&key, true).unwrap();
        let after = wa_win::query_detail(pid).unwrap();
        assert_eq!(after.io_priority, Some(target_io));
        assert_eq!(after.memory_priority, Some(target_mem));
        if has_gpu {
            assert_eq!(after.gpu_priority, Some(target_gpu));
        }
        assert_eq!(after.efficiency_mode, Some(true));
        assert_eq!(after.thread_boost_disabled, Some(true));
        let recorded = service.active_undo_count();

        // Undo everything that was actually recorded.
        for _ in 0..recorded {
            service.undo_last().unwrap();
        }
        let restored = wa_win::query_detail(pid).unwrap();
        assert_eq!(restored.io_priority, Some(orig_io));
        assert_eq!(restored.memory_priority, Some(orig_mem));
        if has_gpu {
            assert_eq!(restored.gpu_priority, orig_gpu);
        }
        assert_eq!(restored.efficiency_mode, Some(false));
        assert_eq!(restored.thread_boost_disabled, Some(false));

        // Suspend / resume / trim actions.
        service.suspend(&key).unwrap();
        service.resume(&key).unwrap();
        service.trim(&key).unwrap();
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
